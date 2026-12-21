//! Gateway local de IA para las apps de la suite (compatible con la API de OpenAI).
//!
//! Las apps NO hablan con el motor ni conocen su clave: hablan con este gateway usando un token propio, que se puede
//! revocar desde Looma One. El gateway enciende el motor bajo demanda (solo con modelos ya instalados; nunca descarga) y
//! lo apaga tras un rato sin uso.
//!
//! Defensas: solo 127.0.0.1; se comprueba `Host` (contra DNS rebinding); se rechaza cualquier petición con `Origin`
//! (una página web no puede usarlo); lista cerrada de rutas; token obligatorio (comparación en tiempo constante); límites
//! de tamaño, de peticiones simultáneas y de `max_tokens`; el cuerpo se reconstruye antes de reenviarlo.

use serde::Serialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU16, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock, RwLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::commands::cloud::{self, parse_target, upstream_agent, Cloud, Target};
use crate::commands::deep_link::SUITE_APP_IDS;
use crate::commands::mcp_registry::{self, McpRegistry};
use crate::commands::local_ai::{chat_key, ensure_running, new_api_key, LocalAiState};
use crate::commands::paths::{models_dir, suite_dir};

const PORT_START: u16 = 11430;
const PORT_TRIES: u16 = 7;
const MAX_HEADER_BYTES: usize = 16 * 1024;
const MAX_BODY_BYTES: usize = 2 * 1024 * 1024;
const MAX_CONCURRENT: usize = 4;
const MAX_TOKENS_CAP: u64 = 4096;
pub const IDLE_LIMIT: Duration = Duration::from_secs(15 * 60);
pub const IDLE_MINUTES: u64 = 15;

static GATEWAY: OnceLock<Arc<Gateway>> = OnceLock::new();
static PORT: AtomicU16 = AtomicU16::new(0);

/// Puerto del gateway si está activo.
pub fn port() -> Option<u16> {
    match PORT.load(Ordering::SeqCst) {
        0 => None,
        p => Some(p),
    }
}

// ───────────────────────── HTTP mínimo ─────────────────────────

#[derive(Debug, PartialEq)]
pub struct Request {
    pub method: String,
    pub path: String,
    pub headers: HashMap<String, String>,
    pub body: Vec<u8>,
}

#[derive(Debug, PartialEq)]
pub enum ParseError {
    Bad,
    TooLarge,
}

fn find_header_end(buf: &[u8]) -> Option<usize> {
    buf.windows(4).position(|w| w == b"\r\n\r\n")
}

/// Lee una petición HTTP/1.1 con límites estrictos. Rechaza lo ambiguo (cabeceras repetidas, `Transfer-Encoding`).
pub fn read_request(r: &mut impl Read) -> Result<Request, ParseError> {
    let mut buf: Vec<u8> = Vec::with_capacity(2048);
    let mut chunk = [0u8; 4096];
    let end = loop {
        if let Some(i) = find_header_end(&buf) {
            break i;
        }
        if buf.len() > MAX_HEADER_BYTES {
            return Err(ParseError::TooLarge);
        }
        let n = r.read(&mut chunk).map_err(|_| ParseError::Bad)?;
        if n == 0 {
            return Err(ParseError::Bad);
        }
        buf.extend_from_slice(&chunk[..n]);
    };
    if end > MAX_HEADER_BYTES {
        return Err(ParseError::TooLarge);
    }
    let head = std::str::from_utf8(&buf[..end]).map_err(|_| ParseError::Bad)?;
    let mut lines = head.split("\r\n");
    let mut first = lines.next().ok_or(ParseError::Bad)?.split(' ');
    let (method, target, version) = (first.next().ok_or(ParseError::Bad)?, first.next().ok_or(ParseError::Bad)?, first.next().ok_or(ParseError::Bad)?);
    if first.next().is_some() || !version.starts_with("HTTP/1.") || !target.starts_with('/') || target.starts_with("//") {
        return Err(ParseError::Bad);
    }
    let path = target.split(['?', '#']).next().unwrap_or("").to_string();
    let mut headers = HashMap::new();
    for line in lines {
        let (k, v) = line.split_once(':').ok_or(ParseError::Bad)?;
        let k = k.trim().to_ascii_lowercase();
        if k.is_empty() || k.contains(char::is_whitespace) {
            return Err(ParseError::Bad);
        }
        if headers.insert(k, v.trim().to_string()).is_some() {
            return Err(ParseError::Bad); // cabecera repetida: ambigua (p. ej. dos Content-Length)
        }
    }
    if headers.contains_key("transfer-encoding") {
        return Err(ParseError::Bad);
    }
    let len: usize = match headers.get("content-length") {
        Some(v) => v.parse().map_err(|_| ParseError::Bad)?,
        None => 0,
    };
    if len > MAX_BODY_BYTES {
        return Err(ParseError::TooLarge);
    }
    let mut body = buf[end + 4..].to_vec();
    if body.len() > len {
        body.truncate(len);
    }
    while body.len() < len {
        let n = r.read(&mut chunk).map_err(|_| ParseError::Bad)?;
        if n == 0 {
            return Err(ParseError::Bad);
        }
        let take = n.min(len - body.len());
        body.extend_from_slice(&chunk[..take]);
    }
    Ok(Request { method: method.to_string(), path, headers, body })
}

fn reply(w: &mut impl Write, status: u16, body: &Value) {
    let reason = match status {
        200 => "OK",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        413 => "Payload Too Large",
        503 => "Service Unavailable",
        _ => "Error",
    };
    let b = body.to_string();
    let _ = write!(w, "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n{b}", b.len());
}

fn error_body(msg: &str, kind: &str) -> Value {
    json!({ "error": { "message": msg, "type": kind } })
}

// ───────────────────────── Reglas (puras, comprobables) ─────────────────────────

/// `Host` válido: solo el propio gateway en loopback.
pub fn host_ok(host: Option<&String>, port: u16) -> bool {
    host.is_some_and(|h| {
        let h = h.to_ascii_lowercase();
        h == format!("127.0.0.1:{port}") || h == format!("localhost:{port}") || h == format!("[::1]:{port}")
    })
}

#[derive(Debug, PartialEq, Clone)]
pub enum Route {
    Health,
    Models,
    Chat,
    /// `GET /mcp`: servidores MCP que esta app puede usar.
    McpIndex,
    /// `GET /account`: identidad (nombre, correo, foto) de quien inició sesión en Looma One. Nunca tokens de sesión.
    Account,
    /// `POST|DELETE /mcp/<id>`: proxy hacia un servidor MCP compartido.
    Mcp(String),
}

pub fn route(method: &str, path: &str) -> Result<Route, u16> {
    match (method, path) {
        ("GET", "/health") => Ok(Route::Health),
        ("GET", "/v1/models") => Ok(Route::Models),
        ("POST", "/v1/chat/completions") => Ok(Route::Chat),
        ("GET", "/mcp") => Ok(Route::McpIndex),
        ("GET", "/account") => Ok(Route::Account),
        (_, "/health" | "/v1/models" | "/v1/chat/completions" | "/mcp" | "/account") => Err(405),
        (m, p) if p.starts_with("/mcp/") => {
            let id = &p[5..];
            if !mcp_registry::is_valid_id(id) {
                Err(404)
            } else if m == "POST" || m == "DELETE" {
                Ok(Route::Mcp(id.to_string()))
            } else {
                Err(405)
            }
        }
        _ => Err(404),
    }
}

/// Comparación en tiempo constante.
fn ct_eq(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    let mut diff = (a.len() ^ b.len()) as u8;
    for i in 0..a.len().max(b.len()) {
        diff |= a.get(i).copied().unwrap_or(0) ^ b.get(i).copied().unwrap_or(0);
    }
    diff == 0
}

pub fn bearer(headers: &HashMap<String, String>) -> Option<&str> {
    let v = headers.get("authorization")?;
    let t = v.strip_prefix("Bearer ").or_else(|| v.strip_prefix("bearer "))?.trim();
    (!t.is_empty() && t.len() <= 200).then_some(t)
}

/// Valida el JSON de entrada y lo reconstruye con límites (nunca se reenvía el cuerpo tal cual).
pub fn sanitize_chat_body(raw: &[u8]) -> Result<Vec<u8>, &'static str> {
    let mut v: Value = serde_json::from_slice(raw).map_err(|_| "El cuerpo no es JSON válido")?;
    let obj = v.as_object_mut().ok_or("El cuerpo debe ser un objeto JSON")?;
    if !obj.get("messages").is_some_and(|m| m.as_array().is_some_and(|a| !a.is_empty())) {
        return Err("Falta «messages»");
    }
    for key in ["max_tokens", "max_completion_tokens"] {
        if let Some(n) = obj.get(key).and_then(|n| n.as_u64()) {
            obj.insert(key.to_string(), json!(n.min(MAX_TOKENS_CAP)));
        }
    }
    if !obj.contains_key("max_tokens") && !obj.contains_key("max_completion_tokens") {
        obj.insert("max_tokens".to_string(), json!(1024));
    }
    obj.insert("n".to_string(), json!(1));
    serde_json::to_vec(&v).map_err(|_| "No se pudo preparar la petición")
}

// ───────────────────────── Tokens por app ─────────────────────────

pub struct Tokens {
    dir: PathBuf,
    map: RwLock<HashMap<String, String>>,
}

impl Tokens {
    fn path(&self, app_id: &str) -> Option<PathBuf> {
        SUITE_APP_IDS.contains(&app_id).then(|| self.dir.join(format!("{app_id}.token")))
    }

    /// Carga los tokens existentes y crea los que falten (uno por app de la suite).
    pub fn load(dir: &Path) -> Result<Self, String> {
        std::fs::create_dir_all(dir).map_err(|_| "No se pudo crear la carpeta de tokens".to_string())?;
        let t = Tokens { dir: dir.to_path_buf(), map: RwLock::new(HashMap::new()) };
        for id in SUITE_APP_IDS {
            let existing = std::fs::read_to_string(t.path(id).ok_or("app desconocida")?).ok().map(|s| s.trim().to_string()).filter(|s| s.len() == 64);
            match existing {
                Some(tok) => {
                    t.map.write().map_err(|_| "bloqueado")?.insert(id.to_string(), tok);
                }
                None => t.regenerate(id)?,
            }
        }
        Ok(t)
    }

    /// Crea un token nuevo (invalida el anterior).
    pub fn regenerate(&self, app_id: &str) -> Result<(), String> {
        let path = self.path(app_id).ok_or("App desconocida")?;
        let tok = new_api_key()?;
        std::fs::write(&path, &tok).map_err(|_| "No se pudo guardar el token".to_string())?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
        }
        self.map.write().map_err(|_| "bloqueado".to_string())?.insert(app_id.to_string(), tok);
        Ok(())
    }

    /// App a la que pertenece el token (se recorren todos para no filtrar cuál coincidió por el tiempo).
    pub fn identify(&self, token: &str) -> Option<String> {
        let map = self.map.read().ok()?;
        let mut found = None;
        for (id, t) in map.iter() {
            if ct_eq(t, token) {
                found = Some(id.clone());
            }
        }
        found
    }
}

// ───────────────────────── Gateway ─────────────────────────

pub struct Gateway {
    pub port: u16,
    state: LocalAiState,
    tokens: Tokens,
    active: AtomicUsize,
    last_seen: Mutex<HashMap<String, u64>>,
    start_lock: Mutex<()>,
    cloud: Arc<Cloud>,
    mcp: Arc<McpRegistry>,
}

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

/// Modelos ya instalados (lo que el gateway puede ofrecer sin descargar nada).
fn installed_models_json() -> Value {
    let data: Vec<Value> = crate::commands::local_models::embedded_catalog()
        .models
        .iter()
        .filter(|m| crate::commands::paths::join_inside(&models_dir(), &m.filename).and_then(|p| std::fs::metadata(p).ok()).is_some_and(|md| md.len() >= m.size_mb * 1_000_000 / 10 * 9))
        .map(|m| json!({ "id": m.id, "object": "model", "owned_by": "looma-one" }))
        .collect();
    json!({ "object": "list", "data": data })
}

impl Gateway {
    fn handle(&self, mut stream: TcpStream) {
        let _ = stream.set_read_timeout(Some(Duration::from_secs(15)));
        let _ = stream.set_nodelay(true);
        let req = match read_request(&mut stream) {
            Ok(r) => r,
            Err(ParseError::TooLarge) => return reply(&mut stream, 413, &error_body("Petición demasiado grande", "invalid_request")),
            Err(ParseError::Bad) => return reply(&mut stream, 400, &error_body("Petición no válida", "invalid_request")),
        };
        if !host_ok(req.headers.get("host"), self.port) || req.headers.contains_key("origin") {
            return reply(&mut stream, 403, &error_body("Acceso no permitido", "forbidden"));
        }
        let route = match route(&req.method, &req.path) {
            Ok(r) => r,
            Err(code) => return reply(&mut stream, code, &error_body("Ruta no disponible", "invalid_request")),
        };
        if route == Route::Health {
            return reply(&mut stream, 200, &json!({ "status": "ok", "service": "looma-one-gateway" }));
        }
        let Some(app_id) = bearer(&req.headers).and_then(|t| self.tokens.identify(t)) else {
            return reply(&mut stream, 401, &error_body("Token no válido. Looma One lo entrega a cada app de la suite.", "invalid_api_key"));
        };
        if let Ok(mut m) = self.last_seen.lock() {
            m.insert(app_id.clone(), now_ms());
        }
        match route {
            Route::Models => {
                let mut list = installed_models_json();
                if self.cloud.cloud_allowed(&app_id) {
                    if let Some(data) = list.get_mut("data").and_then(|d| d.as_array_mut()) {
                        data.extend(self.cloud.ready_models().into_iter().map(|id| json!({ "id": id, "object": "model", "owned_by": "cloud" })));
                    }
                }
                reply(&mut stream, 200, &list)
            }
            Route::Chat => self.chat(stream, &req, &app_id),
            Route::McpIndex => {
                let list: Vec<Value> = self.mcp.for_app(&app_id).into_iter().map(|(id, name)| json!({ "id": id, "name": name, "path": format!("/mcp/{id}") })).collect();
                reply(&mut stream, 200, &json!({ "servers": list }))
            }
            Route::Account => reply(&mut stream, 200, &crate::commands::shared_account::current_json()),
            Route::Mcp(id) => self.mcp_proxy(stream, &req, &app_id, &id),
            Route::Health => {}
        }
    }

    fn chat(&self, mut stream: TcpStream, req: &Request, app_id: &str) {
        let mut body = match sanitize_chat_body(&req.body) {
            Ok(b) => b,
            Err(m) => return reply(&mut stream, 400, &error_body(m, "invalid_request")),
        };
        // ¿Motor local o proveedor en la nube? (`proveedor/modelo`). La nube exige permiso explícito de la persona.
        let model = serde_json::from_slice::<Value>(&body).ok().and_then(|v| v.get("model").and_then(|m| m.as_str().map(String::from))).unwrap_or_default();
        let target = parse_target(&model);
        let mut upstream = None;
        if let Target::Cloud { provider, model } = &target {
            if !self.cloud.cloud_allowed(app_id) {
                return reply(&mut stream, 403, &error_body("Esta app no tiene permiso para usar proveedores en la nube. Actívalo en Looma One → IA y MCP → Apps conectadas.", "cloud_not_allowed"));
            }
            match self.cloud.upstream(provider, Some(model)) {
                Ok(u) => {
                    if let Ok(mut v) = serde_json::from_slice::<Value>(&body) {
                        v["model"] = json!(u.model);
                        body = serde_json::to_vec(&v).unwrap_or(body);
                    }
                    upstream = Some(u);
                }
                Err(m) => return reply(&mut stream, 503, &error_body(&m, "provider_unavailable")),
            }
        }
        if self.active.fetch_add(1, Ordering::SeqCst) >= MAX_CONCURRENT {
            self.active.fetch_sub(1, Ordering::SeqCst);
            return reply(&mut stream, 503, &error_body("Hay demasiadas peticiones de IA a la vez; reintenta en un momento.", "overloaded"));
        }
        self.state.begin_request();
        match upstream {
            Some(u) => self.forward_cloud(&mut stream, &u, &body),
            None => self.forward(&mut stream, &body),
        }
        self.state.end_request();
        self.active.fetch_sub(1, Ordering::SeqCst);
    }

    /// Proxy hacia un servidor MCP compartido: la app se identifica con su token y el gateway añade la
    /// cabecera de autenticación guardada en el llavero (la app nunca la ve).
    fn mcp_proxy(&self, mut stream: TcpStream, req: &Request, app_id: &str, id: &str) {
        use mcp_registry::Denied;
        let up = match self.mcp.upstream_for(id, app_id) {
            Ok(u) => u,
            Err(Denied::NotFound) => return reply(&mut stream, 404, &error_body("Ese servidor MCP no existe en Looma One.", "not_found")),
            Err(Denied::Disabled) => return reply(&mut stream, 503, &error_body("Ese servidor MCP está desactivado en Looma One.", "mcp_unavailable")),
            Err(Denied::NotAllowed) => return reply(&mut stream, 403, &error_body("Esta app no tiene permiso para usar ese servidor MCP. Actívalo en Looma One → IA y MCP.", "mcp_not_allowed")),
        };
        if self.active.fetch_add(1, Ordering::SeqCst) >= MAX_CONCURRENT * 2 {
            self.active.fetch_sub(1, Ordering::SeqCst);
            return reply(&mut stream, 503, &error_body("Hay demasiadas peticiones a la vez; reintenta en un momento.", "overloaded"));
        }
        let agent = upstream_agent(up.loopback, 300);
        let mut r = agent.request(&req.method, &up.url).set("Accept", "application/json, text/event-stream");
        if req.method == "POST" {
            r = r.set("Content-Type", "application/json");
        }
        // Solo se reenvían las cabeceras del protocolo MCP, con valores acotados.
        for h in ["mcp-session-id", "mcp-protocol-version"] {
            if let Some(v) = req.headers.get(h).filter(|v| v.len() <= 200 && v.bytes().all(|b| (0x21..0x7f).contains(&b))) {
                r = r.set(h, v);
            }
        }
        if let Some((n, v)) = &up.header {
            r = r.set(n, v);
        }
        let resp = if req.method == "POST" { r.send_bytes(&req.body) } else { r.call() };
        let resp = match resp {
            Ok(x) => Some(x),
            Err(ureq::Error::Status(_, x)) => Some(x),
            Err(_) => None,
        };
        match resp {
            Some(x) => relay_with(&mut stream, x, &self.state, &["mcp-session-id"]),
            None => reply(&mut stream, 503, &error_body("No se pudo conectar con el servidor MCP.", "mcp_unavailable")),
        }
        self.active.fetch_sub(1, Ordering::SeqCst);
    }

    /// Reenvía a un proveedor en la nube añadiendo SU clave (la de la app nunca sale de aquí).
    fn forward_cloud(&self, stream: &mut TcpStream, up: &cloud::Upstream, body: &[u8]) {
        let resp = upstream_agent(up.loopback, 300).post(&up.url).set("Authorization", &format!("Bearer {}", up.key)).set("Content-Type", "application/json").send_bytes(body);
        let resp = match resp {
            Ok(r) => r,
            Err(ureq::Error::Status(_, r)) => r,
            Err(_) => return reply(stream, 503, &error_body("No se pudo conectar con el proveedor en la nube.", "provider_unavailable")),
        };
        relay(stream, resp, &self.state);
    }

    fn forward(&self, stream: &mut TcpStream, body: &[u8]) {
        // Un solo arranque a la vez: las demás peticiones esperan y reutilizan el motor ya encendido.
        let port = {
            let _g = self.start_lock.lock();
            match ensure_running(&self.state) {
                Ok(p) => p,
                Err(m) => return reply(stream, 503, &error_body(&m, "engine_unavailable")),
            }
        };
        let Ok(key) = chat_key() else { return reply(stream, 503, &error_body("Falta la clave del motor; reinícialo desde Looma One.", "engine_unavailable")) };
        let agent = ureq::AgentBuilder::new().timeout_connect(Duration::from_secs(5)).timeout_read(Duration::from_secs(300)).build();
        let resp = agent
            .post(&format!("http://127.0.0.1:{port}/v1/chat/completions"))
            .set("Authorization", &format!("Bearer {key}"))
            .set("Content-Type", "application/json")
            .send_bytes(body);
        let resp = match resp {
            Ok(r) => r,
            Err(ureq::Error::Status(_, r)) => r,
            Err(_) => return reply(stream, 503, &error_body("El motor de IA no respondió.", "engine_unavailable")),
        };
        relay(stream, resp, &self.state);
    }
}

/// Devuelve la respuesta del motor o del proveedor a la app, por trozos (sirve para «stream: true»).
fn relay(stream: &mut TcpStream, resp: ureq::Response, state: &LocalAiState) {
    relay_with(stream, resp, state, &[]);
}

/// Como `relay`, copiando además las cabeceras de respuesta indicadas (valores acotados).
fn relay_with(stream: &mut TcpStream, resp: ureq::Response, state: &LocalAiState, extra: &[&str]) {
    let extra_lines: String = extra.iter().filter_map(|h| resp.header(h).filter(|v| v.len() <= 200 && v.bytes().all(|b| (0x21..0x7f).contains(&b))).map(|v| format!("{h}: {v}\r\n"))).collect();
    let ct = resp.header("Content-Type").filter(|c| c.len() < 100 && !c.contains(['\r', '\n'])).unwrap_or("application/json").to_string();
    let status = resp.status();
    if write!(stream, "HTTP/1.1 {status} OK\r\nContent-Type: {ct}\r\n{extra_lines}Cache-Control: no-store\r\nConnection: close\r\n\r\n").is_err() {
        return;
    }
    let mut reader = resp.into_reader();
    let mut buf = [0u8; 8192];
    loop {
        match reader.read(&mut buf) {
            Ok(0) | Err(_) => break,
            Ok(n) => {
                if stream.write_all(&buf[..n]).is_err() || stream.flush().is_err() {
                    break;
                }
                state.touch();
            }
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GatewayApp {
    pub app_id: String,
    /// Última vez que esta app usó el gateway (ms desde 1970), si lo hizo en esta sesión.
    pub last_seen_ms: Option<u64>,
    /// La persona permitió a esta app usar proveedores en la nube con sus claves.
    pub cloud_allowed: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GatewayInfo {
    pub port: u16,
    pub endpoint_url: String,
    pub idle_minutes: u64,
    pub apps: Vec<GatewayApp>,
}

/// Arranca el gateway (un puerto libre del rango) y el vigilante de inactividad.
pub fn spawn(state: LocalAiState, tokens_dir: &Path, info_path: Option<PathBuf>, cloud: Arc<Cloud>, mcp: Arc<McpRegistry>) -> Result<Arc<Gateway>, String> {
    let tokens = Tokens::load(tokens_dir)?;
    let (listener, port) = (PORT_START..PORT_START + PORT_TRIES)
        .find_map(|p| TcpListener::bind(("127.0.0.1", p)).ok().map(|l| (l, p)))
        .ok_or("No hay un puerto local libre para el gateway de IA")?;
    let gw = Arc::new(Gateway { port, state, tokens, active: AtomicUsize::new(0), last_seen: Mutex::new(HashMap::new()), start_lock: Mutex::new(()), cloud, mcp });
    if let Some(p) = info_path {
        let _ = std::fs::write(p, json!({ "version": 1, "port": port, "endpoint": format!("http://127.0.0.1:{port}/v1"), "tokenDir": tokens_dir.to_string_lossy() }).to_string());
    }
    let accept = gw.clone();
    std::thread::spawn(move || {
        for conn in listener.incoming().flatten() {
            let g = accept.clone();
            std::thread::spawn(move || g.handle(conn));
        }
    });
    let idle = gw.clone();
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_secs(30));
        if idle.state.stop_if_idle(IDLE_LIMIT) {
            log::info!("Motor de IA apagado por inactividad");
        }
    });
    Ok(gw)
}

impl Gateway {
    pub fn info(&self) -> GatewayInfo {
        let seen = self.last_seen.lock().map(|m| m.clone()).unwrap_or_default();
        GatewayInfo {
            port: self.port,
            endpoint_url: format!("http://127.0.0.1:{}/v1", self.port),
            idle_minutes: IDLE_MINUTES,
            apps: SUITE_APP_IDS.iter().map(|id| GatewayApp { app_id: id.to_string(), last_seen_ms: seen.get(*id).copied(), cloud_allowed: self.cloud.cloud_allowed(id) }).collect(),
        }
    }
    pub fn revoke(&self, app_id: &str) -> Result<(), String> {
        self.tokens.regenerate(app_id)?;
        if let Ok(mut m) = self.last_seen.lock() {
            m.remove(app_id);
        }
        Ok(())
    }
}

fn info_file() -> PathBuf {
    suite_dir().join("gateway.json")
}

/// Se llama al iniciar la app.
pub fn start(state: LocalAiState) {
    let cloud = Arc::new(Cloud::new(suite_dir().join("ai-cloud.json"), Box::new(crate::commands::vault::KeyringStore)));
    cloud::init(cloud.clone());
    let mcp = Arc::new(McpRegistry::new(suite_dir().join("mcp-servers.json"), Box::new(crate::commands::vault::KeyringStore)));
    mcp_registry::init(mcp.clone());
    match spawn(state, &suite_dir().join("tokens"), Some(info_file()), cloud, mcp) {
        Ok(gw) => {
            PORT.store(gw.port, Ordering::SeqCst);
            let _ = GATEWAY.set(gw);
        }
        Err(e) => log::warn!("Gateway de IA no disponible: {e}"),
    }
}

pub fn shutdown() {
    let _ = std::fs::remove_file(info_file());
}

#[tauri::command]
pub fn gateway_info() -> Result<GatewayInfo, String> {
    GATEWAY.get().map(|g| g.info()).ok_or_else(|| "El gateway de IA no está disponible".to_string())
}

#[tauri::command]
pub fn gateway_set_cloud(app_id: String, allowed: bool) -> Result<GatewayInfo, String> {
    let g = GATEWAY.get().ok_or("El gateway de IA no está disponible")?;
    g.cloud.set_cloud_allowed(&app_id, allowed)?;
    Ok(g.info())
}

#[tauri::command]
pub fn gateway_revoke(app_id: String) -> Result<GatewayInfo, String> {
    let g = GATEWAY.get().ok_or("El gateway de IA no está disponible")?;
    g.revoke(&app_id)?;
    Ok(g.info())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn parse(raw: &str) -> Result<Request, ParseError> {
        read_request(&mut Cursor::new(raw.as_bytes().to_vec()))
    }

    #[test]
    fn parses_a_normal_request_with_body() {
        let r = parse("POST /v1/chat/completions?x=1 HTTP/1.1\r\nHost: 127.0.0.1:11430\r\nContent-Length: 7\r\nAuthorization: Bearer abc\r\n\r\n{\"a\":1}").unwrap();
        assert_eq!((r.method.as_str(), r.path.as_str()), ("POST", "/v1/chat/completions"));
        assert_eq!(r.body, b"{\"a\":1}");
        assert_eq!(bearer(&r.headers), Some("abc"));
    }

    #[test]
    fn rejects_ambiguous_or_oversized_requests() {
        for raw in [
            "GET /health HTTP/1.1\r\nHost: a\r\nHost: b\r\n\r\n",
            "POST /v1/chat/completions HTTP/1.1\r\nContent-Length: 3\r\nContent-Length: 4\r\n\r\nabc",
            "POST /v1/chat/completions HTTP/1.1\r\nTransfer-Encoding: chunked\r\n\r\n",
            "GET //evil HTTP/1.1\r\n\r\n",
            "GET http://evil/ HTTP/1.1\r\n\r\n",
            "GET /health HTTP/2\r\n\r\n",
            "GET /health\r\n\r\n",
            "GET /health HTTP/1.1 extra\r\n\r\n",
            "GET /health HTTP/1.1\r\nmalformed\r\n\r\n",
            "POST /x HTTP/1.1\r\nContent-Length: abc\r\n\r\n",
            "POST /x HTTP/1.1\r\nContent-Length: 10\r\n\r\nshort",
            "",
        ] {
            assert_eq!(parse(raw), Err(ParseError::Bad), "{raw:?}");
        }
        assert_eq!(parse(&format!("POST /x HTTP/1.1\r\nContent-Length: {}\r\n\r\n", MAX_BODY_BYTES + 1)), Err(ParseError::TooLarge));
        assert_eq!(parse(&format!("GET /health HTTP/1.1\r\nX: {}\r\n\r\n", "a".repeat(MAX_HEADER_BYTES + 10))), Err(ParseError::TooLarge));
    }

    #[test]
    fn extra_bytes_after_the_declared_body_are_dropped() {
        let r = parse("POST /x HTTP/1.1\r\nContent-Length: 2\r\n\r\nabEXTRA").unwrap();
        assert_eq!(r.body, b"ab");
    }

    #[test]
    fn only_the_gateways_own_loopback_host_is_accepted() {
        let h = |s: &str| Some(s.to_string());
        for ok in ["127.0.0.1:11430", "localhost:11430", "LOCALHOST:11430"] {
            assert!(host_ok(h(ok).as_ref(), 11430), "{ok}");
        }
        for bad in ["evil.com:11430", "127.0.0.1:9999", "127.0.0.1", "localhost.evil.com:11430", "127.0.0.1:11430.evil.com", ""] {
            assert!(!host_ok(h(bad).as_ref(), 11430), "{bad}");
        }
        assert!(!host_ok(None, 11430));
    }

    #[test]
    fn closed_route_list() {
        assert_eq!(route("GET", "/health"), Ok(Route::Health));
        assert_eq!(route("GET", "/account"), Ok(Route::Account));
        assert_eq!(route("POST", "/account"), Err(405));
        assert_eq!(route("GET", "/v1/models"), Ok(Route::Models));
        assert_eq!(route("POST", "/v1/chat/completions"), Ok(Route::Chat));
        assert_eq!(route("GET", "/v1/chat/completions"), Err(405));
        for p in ["/", "/v1/embeddings", "/props", "/slots", "/v1/chat/completions/", "/../health", "/completion"] {
            assert_eq!(route("POST", p), Err(404), "{p}");
        }
    }

    #[test]
    fn bearer_parsing() {
        let h = |v: &str| HashMap::from([("authorization".to_string(), v.to_string())]);
        assert_eq!(bearer(&h("Bearer tok")), Some("tok"));
        for bad in ["tok", "Basic abc", "Bearer ", "Bearer", &format!("Bearer {}", "a".repeat(300))] {
            assert_eq!(bearer(&h(bad)), None, "{bad}");
        }
        assert_eq!(bearer(&HashMap::new()), None);
    }

    #[test]
    fn constant_time_compare_is_correct() {
        assert!(ct_eq("abc", "abc"));
        assert!(!ct_eq("abc", "abd") && !ct_eq("abc", "ab") && !ct_eq("", "a"));
    }

    #[test]
    fn chat_body_is_rebuilt_with_limits() {
        let out = sanitize_chat_body(br#"{"messages":[{"role":"user","content":"hi"}],"max_tokens":999999,"n":8,"stream":true,"evil":{"x":1}}"#).unwrap();
        let v: Value = serde_json::from_slice(&out).unwrap();
        assert_eq!(v["max_tokens"], 4096);
        assert_eq!(v["n"], 1);
        assert_eq!(v["stream"], true);
        let d: Value = serde_json::from_slice(&sanitize_chat_body(br#"{"messages":[{"role":"user","content":"x"}]}"#).unwrap()).unwrap();
        assert_eq!(d["max_tokens"], 1024);
        for bad in [&b"no json"[..], b"[]", b"{}", br#"{"messages":[]}"#, br#"{"messages":"x"}"#] {
            assert!(sanitize_chat_body(bad).is_err());
        }
    }

    fn test_cloud(tag: &str) -> Arc<Cloud> {
        let p = std::env::temp_dir().join(format!("looma-gw-cloud-{tag}-{}.json", std::process::id()));
        let _ = std::fs::remove_file(&p);
        Arc::new(Cloud::new(p, Box::new(crate::commands::vault::MemoryStore::default())))
    }

    fn test_mcp(tag: &str) -> Arc<McpRegistry> {
        let p = std::env::temp_dir().join(format!("looma-gw-mcp-{tag}-{}.json", std::process::id()));
        let _ = std::fs::remove_file(&p);
        Arc::new(McpRegistry::new(p, Box::new(crate::commands::vault::MemoryStore::default())))
    }

    fn temp_dir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("looma-gw-{tag}-{}-{}", std::process::id(), now_ms()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn each_app_gets_its_own_revocable_token() {
        let dir = temp_dir("tok");
        let t = Tokens::load(&dir).unwrap();
        let docs = std::fs::read_to_string(dir.join("looma-docs.token")).unwrap();
        let sheets = std::fs::read_to_string(dir.join("looma-sheets.token")).unwrap();
        assert_eq!((docs.len(), sheets.len()), (64, 64));
        assert_ne!(docs, sheets);
        assert_eq!(t.identify(&docs).as_deref(), Some("looma-docs"));
        assert_eq!(t.identify(&sheets).as_deref(), Some("looma-sheets"));
        assert_eq!(t.identify("nope"), None);
        // Persisten entre arranques…
        assert_eq!(Tokens::load(&dir).unwrap().identify(&docs).as_deref(), Some("looma-docs"));
        // …y al revocar, el anterior deja de valer.
        t.regenerate("looma-docs").unwrap();
        assert_eq!(t.identify(&docs), None);
        assert!(t.regenerate("../evil").is_err());
        assert!(t.regenerate("otra-app").is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Cliente HTTP crudo para probar el servidor real (sin motor).
    fn raw(port: u16, req: &str) -> String {
        let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
        s.write_all(req.as_bytes()).unwrap();
        let mut out = String::new();
        let _ = s.read_to_string(&mut out);
        out
    }

    #[test]
    fn server_enforces_host_origin_route_and_token() {
        let dir = temp_dir("srv");
        let gw = spawn(LocalAiState::default(), &dir, None, test_cloud("srv"), test_mcp("srv")).unwrap();
        let p = gw.port;
        let tok = std::fs::read_to_string(dir.join("looma-docs.token")).unwrap();
        let body = r#"{"messages":[{"role":"user","content":"hi"}]}"#;
        let post = |extra: &str, host: &str| format!("POST /v1/chat/completions HTTP/1.1\r\nHost: {host}\r\n{extra}Content-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}", body.len());
        let h = format!("127.0.0.1:{p}");

        assert!(raw(p, &format!("GET /health HTTP/1.1\r\nHost: {h}\r\n\r\n")).starts_with("HTTP/1.1 200"));
        // Host ajeno (DNS rebinding) y Origin de una web: prohibido, aunque el token sea válido.
        assert!(raw(p, &post(&format!("Authorization: Bearer {tok}\r\n"), "evil.com")).starts_with("HTTP/1.1 403"));
        assert!(raw(p, &post(&format!("Authorization: Bearer {tok}\r\nOrigin: https://evil.com\r\n"), &h)).starts_with("HTTP/1.1 403"));
        // Sin token o con token falso: 401.
        assert!(raw(p, &post("", &h)).starts_with("HTTP/1.1 401"));
        assert!(raw(p, &post("Authorization: Bearer falso\r\n", &h)).starts_with("HTTP/1.1 401"));
        // Rutas fuera de la lista.
        assert!(raw(p, &format!("GET /props HTTP/1.1\r\nHost: {h}\r\n\r\n")).starts_with("HTTP/1.1 404"));
        // Con token válido y JSON roto: 400 (llega hasta la validación).
        let bad = format!("POST /v1/chat/completions HTTP/1.1\r\nHost: {h}\r\nAuthorization: Bearer {tok}\r\nContent-Length: 3\r\n\r\nabc");
        assert!(raw(p, &bad).starts_with("HTTP/1.1 400"));
        // /v1/models con token responde lista (aunque esté vacía).
        let m = raw(p, &format!("GET /v1/models HTTP/1.1\r\nHost: {h}\r\nAuthorization: Bearer {tok}\r\n\r\n"));
        assert!(m.starts_with("HTTP/1.1 200") && m.contains("\"object\":\"list\""), "{m}");
        // Se registra qué app lo usó.
        assert!(gw.info().apps.iter().find(|a| a.app_id == "looma-docs").unwrap().last_seen_ms.is_some());
        gw.revoke("looma-docs").unwrap();
        assert!(raw(p, &format!("GET /v1/models HTTP/1.1\r\nHost: {h}\r\nAuthorization: Bearer {tok}\r\n\r\n")).starts_with("HTTP/1.1 401"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn cloud_requests_need_permission_and_carry_only_the_providers_key() {
        // «Proveedor» falso en bucle local que registra lo que recibe.
        let fake = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let fport = fake.local_addr().unwrap().port();
        let (tx, rx) = std::sync::mpsc::channel::<Request>();
        std::thread::spawn(move || {
            for conn in fake.incoming().flatten().take(1) {
                let mut conn = conn;
                if let Ok(req) = read_request(&mut conn) {
                    let _ = tx.send(req);
                }
                let body = r#"{"choices":[{"message":{"content":"hola desde la nube"}}]}"#;
                let _ = write!(conn, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
            }
        });

        let dir = temp_dir("cloud");
        let cloud = test_cloud("cloudtest");
        cloud.save_key("custom", "proveedor-clave-secreta-9999").unwrap();
        cloud.update("custom", Some("m1".into()), Some(format!("http://127.0.0.1:{fport}/v1")), None).unwrap();
        let gw = spawn(LocalAiState::default(), &dir, None, cloud.clone(), test_mcp("cloudtest")).unwrap();
        let (p, h) = (gw.port, format!("127.0.0.1:{}", gw.port));
        let tok = std::fs::read_to_string(dir.join("looma-docs.token")).unwrap();
        let ask = |model: &str| {
            let body = format!(r#"{{"model":"{model}","messages":[{{"role":"user","content":"hi"}}]}}"#);
            raw(p, &format!("POST /v1/chat/completions HTTP/1.1\r\nHost: {h}\r\nAuthorization: Bearer {tok}\r\nContent-Length: {}\r\n\r\n{body}", body.len()))
        };

        // 1. Sin permiso de la persona: prohibido, y nada sale del equipo.
        let r = ask("custom/m1");
        assert!(r.starts_with("HTTP/1.1 403") && r.contains("cloud_not_allowed"), "{r}");
        assert!(rx.try_recv().is_err());

        // 2. Con permiso pero proveedor sin clave: error claro.
        gw.cloud.set_cloud_allowed("looma-docs", true).unwrap();
        let r = ask("openai/gpt-4o-mini");
        assert!(r.starts_with("HTTP/1.1 503") && r.contains("Falta la clave"), "{r}");

        // 3. Con permiso y clave: llega al proveedor con SU clave, no con el token de la app.
        let r = ask("custom/m1");
        assert!(r.starts_with("HTTP/1.1 200") && r.contains("hola desde la nube"), "{r}");
        let got = rx.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!(got.headers.get("authorization").map(String::as_str), Some("Bearer proveedor-clave-secreta-9999"));
        assert!(!got.headers.values().any(|v| v.contains(&tok)), "el token de la app no debe salir");
        assert!(!got.headers.contains_key("origin"));
        assert_eq!(got.path, "/v1/chat/completions");
        let sent: Value = serde_json::from_slice(&got.body).unwrap();
        assert_eq!(sent["model"], "m1");
        assert_eq!(sent["n"], 1);

        // 4. /v1/models solo ofrece la nube a apps autorizadas.
        let models = |tok: &str| raw(p, &format!("GET /v1/models HTTP/1.1\r\nHost: {h}\r\nAuthorization: Bearer {tok}\r\n\r\n"));
        assert!(models(&tok).contains("custom/m1"));
        gw.cloud.set_cloud_allowed("looma-docs", false).unwrap();
        assert!(!models(&tok).contains("custom/m1"));
        assert!(gw.info().apps.iter().all(|a| !a.cloud_allowed));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn apps_receive_the_shared_account_identity_but_never_session_tokens() {
        use crate::commands::shared_account::{account_publish, ProfileInput};
        let dir = temp_dir("account");
        let gw = spawn(LocalAiState::default(), &dir, None, test_cloud("acct"), test_mcp("acct")).unwrap();
        let (p, h) = (gw.port, format!("127.0.0.1:{}", gw.port));
        let tok = std::fs::read_to_string(dir.join("looma-docs.token")).unwrap();
        let get = |auth: bool| raw(p, &format!("GET /account HTTP/1.1\r\nHost: {h}\r\n{}\r\n", if auth { format!("Authorization: Bearer {tok}\r\n") } else { String::new() }));

        assert!(get(false).starts_with("HTTP/1.1 401"), "sin token no hay identidad");
        account_publish(None).unwrap();
        assert!(get(true).contains(r#""signedIn":false"#));

        account_publish(Some(ProfileInput { id: "u1".into(), email: "ana@example.com".into(), name: "Ana Pérez".into(), provider: "google".into(), avatar_url: None })).unwrap();
        let r = get(true);
        assert!(r.starts_with("HTTP/1.1 200"), "{r}");
        assert!(r.contains(r#""signedIn":true"#) && r.contains("Ana Pérez") && r.contains("ana@example.com"), "{r}");
        assert!(!r.to_lowercase().contains("token") && !r.contains("refresh"), "{r}");
        assert!(raw(p, &format!("POST /account HTTP/1.1\r\nHost: {h}\r\nAuthorization: Bearer {tok}\r\nContent-Length: 0\r\n\r\n")).starts_with("HTTP/1.1 405"));

        account_publish(None).unwrap();
        assert!(get(true).contains(r#""signedIn":false"#), "al cerrar sesión las apps dejan de ver la identidad");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn mcp_proxy_needs_permission_and_injects_the_servers_secret() {
        let fake = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let fport = fake.local_addr().unwrap().port();
        let (tx, rx) = std::sync::mpsc::channel::<Request>();
        std::thread::spawn(move || {
            for conn in fake.incoming().flatten().take(2) {
                let mut conn = conn;
                if let Ok(req) = read_request(&mut conn) {
                    let _ = tx.send(req);
                }
                let body = "event: message\ndata: {\"jsonrpc\":\"2.0\",\"id\":1,\"result\":{}}\n\n";
                let _ = write!(conn, "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nMcp-Session-Id: sesion-42\r\nSet-Cookie: x=1\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
            }
        });

        let dir = temp_dir("mcp");
        let mcp = test_mcp("mcptest");
        let id = mcp.add("Herramientas", &format!("http://127.0.0.1:{fport}/mcp"), Some("X-Api-Key"), Some("secreto-del-servidor-5555")).unwrap();
        let gw = spawn(LocalAiState::default(), &dir, None, test_cloud("mcptest"), mcp.clone()).unwrap();
        let (p, h) = (gw.port, format!("127.0.0.1:{}", gw.port));
        let tok = std::fs::read_to_string(dir.join("looma-docs.token")).unwrap();
        let call = |method: &str, path: &str, extra: &str| {
            let body = r#"{"jsonrpc":"2.0","id":1,"method":"ping"}"#;
            raw(p, &format!("{method} {path} HTTP/1.1\r\nHost: {h}\r\nAuthorization: Bearer {tok}\r\n{extra}Content-Length: {}\r\n\r\n{body}", body.len()))
        };

        // Sin token: 401. Sin permiso de la persona: 403 y nada sale.
        assert!(raw(p, &format!("POST /mcp/{id} HTTP/1.1\r\nHost: {h}\r\nContent-Length: 0\r\n\r\n")).starts_with("HTTP/1.1 401"));
        let r = call("POST", &format!("/mcp/{id}"), "");
        assert!(r.starts_with("HTTP/1.1 403") && r.contains("mcp_not_allowed"), "{r}");
        assert!(rx.try_recv().is_err());
        assert!(call("GET", "/mcp", "").contains(r#""servers":[]"#));

        // Con permiso: llega con SU cabecera, sin el token de la app ni cabeceras ajenas.
        mcp.set_app(&id, "looma-docs", true).unwrap();
        assert!(call("GET", "/mcp", "").contains("Herramientas"));
        let r = call("POST", &format!("/mcp/{id}"), "Mcp-Session-Id: abc\r\nCookie: robada=1\r\n");
        assert!(r.starts_with("HTTP/1.1 200") && r.contains("jsonrpc"), "{r}");
        assert!(r.to_lowercase().contains("mcp-session-id: sesion-42"), "{r}");
        assert!(!r.to_lowercase().contains("set-cookie"), "{r}");
        let got = rx.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!(got.method, "POST");
        assert_eq!(got.path, "/mcp");
        assert_eq!(got.headers.get("x-api-key").map(String::as_str), Some("secreto-del-servidor-5555"));
        assert_eq!(got.headers.get("mcp-session-id").map(String::as_str), Some("abc"));
        assert!(!got.headers.contains_key("cookie") && !got.headers.contains_key("authorization"));
        assert!(!got.headers.values().any(|v| v.contains(&tok)));

        // Rutas raras y servidor inexistente.
        assert!(call("POST", "/mcp/no-existe", "").starts_with("HTTP/1.1 404"));
        assert!(call("POST", "/mcp/..%2Fx", "").starts_with("HTTP/1.1 404"));
        assert!(call("GET", &format!("/mcp/{id}"), "").starts_with("HTTP/1.1 405"));
        // Desactivado.
        mcp.update(&id, None, None, None, Some(false)).unwrap();
        assert!(call("POST", &format!("/mcp/{id}"), "").starts_with("HTTP/1.1 503"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// PRUEBA REAL (usa el modelo ya instalado): una app pide IA por el gateway con su token, el motor se enciende solo,
    /// responde (normal y en streaming), se apaga por inactividad y vuelve a encenderse bajo demanda.
    /// `cargo test --lib live_gateway -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn live_gateway_on_demand_stream_and_idle() {
        let state = LocalAiState::default();
        let gw = spawn(state.clone(), &suite_dir().join("tokens"), None, test_cloud("live"), test_mcp("live")).unwrap();
        let (p, h) = (gw.port, format!("127.0.0.1:{}", gw.port));
        let tok = std::fs::read_to_string(suite_dir().join("tokens").join("looma-docs.token")).unwrap();
        let ask = |extra: &str| {
            let body = format!(r#"{{"messages":[{{"role":"user","content":"Responde solo: hola"}}],"max_tokens":20{extra}}}"#);
            raw(p, &format!("POST /v1/chat/completions HTTP/1.1\r\nHost: {h}\r\nAuthorization: Bearer {tok}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}", body.len()))
        };
        assert!(state.running_port().is_none());
        let t = std::time::Instant::now();
        let r = ask("");
        println!("[gateway] 1.ª petición (enciende el motor) en {:?}: {}", t.elapsed(), r.lines().next().unwrap_or(""));
        assert!(r.starts_with("HTTP/1.1 200") && r.contains("\"content\""), "{r}");
        assert!(state.running_port().is_some(), "el motor debía quedar encendido");

        let s = ask(",\"stream\":true");
        println!("[gateway] streaming: {} · {} eventos data:", s.lines().next().unwrap_or(""), s.matches("data: ").count());
        assert!(s.starts_with("HTTP/1.1 200") && s.contains("text/event-stream") && s.matches("data: ").count() > 2, "{s}");

        assert!(!state.stop_if_idle(Duration::from_secs(3600)), "no debe apagarse si hubo uso reciente");
        assert!(state.stop_if_idle(Duration::ZERO), "debía apagarse por inactividad");
        assert!(state.running_port().is_none());
        println!("[gateway] apagado por inactividad");

        let again = ask("");
        assert!(again.starts_with("HTTP/1.1 200"), "{again}");
        println!("[gateway] volvió a encenderse bajo demanda");
        state.stop();
        assert!(state.running_port().is_none());
        println!("[gateway] motor apagado al terminar");
    }

    /// Sirve el gateway real 90 s (con `gateway.json`) para probar a mano otra app desde fuera. Apaga todo al terminar.
    #[test]
    #[ignore]
    fn live_serve_gateway_90s() {
        let state = LocalAiState::default();
        let _gw = spawn(state.clone(), &suite_dir().join("tokens"), Some(info_file()), test_cloud("serve"), test_mcp("serve")).unwrap();
        println!("[gateway] sirviendo en el puerto {}", _gw.port);
        std::thread::sleep(Duration::from_secs(90));
        state.stop();
        shutdown();
        println!("[gateway] cerrado");
    }
}
