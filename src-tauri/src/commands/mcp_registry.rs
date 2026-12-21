//! Servidores MCP (por HTTP) compartidos por la suite.
//!
//! - La configuración no secreta (nombre, URL, qué apps pueden usarlo) vive en `LoomaSuite/mcp-servers.json`.
//! - La cabecera de autenticación (p. ej. `Authorization: Bearer …`) vive SOLO en el llavero del sistema.
//! - Las apps nunca ven ese secreto: hablan con el gateway (`/mcp/<id>`) con el token de la app y el gateway añade la
//!   cabecera al reenviar. Cada servidor tiene una lista de apps autorizadas; por defecto, ninguna.
//! - Los servidores por stdio NO se centralizan: son programas que se ejecutan en el equipo y cada app los valida y
//!   lanza por su cuenta.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use crate::commands::cloud::upstream_agent;
use crate::commands::deep_link::SUITE_APP_IDS;
use crate::commands::vault::SecretStore;

static REGISTRY: OnceLock<Arc<McpRegistry>> = OnceLock::new();
const MAX_SERVERS: usize = 32;

fn secret_name(id: &str) -> String {
    format!("mcp:{id}")
}

// ───────────────────────── Validaciones ─────────────────────────

pub fn validate_name(n: &str) -> Result<String, String> {
    let n = n.trim();
    if n.is_empty() || n.chars().count() > 60 || n.chars().any(|c| c.is_control()) {
        return Err("El nombre debe tener entre 1 y 60 caracteres.".to_string());
    }
    Ok(n.to_string())
}

fn is_loopback_host(h: &str) -> bool {
    matches!(h, "127.0.0.1" | "localhost" | "[::1]" | "::1")
}

/// https en cualquier sitio, o http solo hacia este equipo. Sin credenciales, consulta ni fragmento
/// (los secretos van en la cabecera, no en la URL).
pub fn validate_url(raw: &str) -> Result<String, String> {
    let bad = || "La URL no es válida: usa https://… (o http://127.0.0.1:puerto/… para un servidor local), sin usuario, sin «?» ni «#». Pon la clave en la cabecera de autenticación.".to_string();
    let raw = raw.trim();
    if raw.is_empty() || raw.len() > 300 {
        return Err(bad());
    }
    let u = url::Url::parse(raw).map_err(|_| bad())?;
    let host = u.host_str().ok_or_else(bad)?;
    let scheme_ok = u.scheme() == "https" || (u.scheme() == "http" && is_loopback_host(host));
    if !scheme_ok || !u.username().is_empty() || u.password().is_some() || u.query().is_some() || u.fragment().is_some() {
        return Err(bad());
    }
    Ok(raw.to_string())
}

const FORBIDDEN_HEADERS: [&str; 14] = [
    "host", "content-length", "content-type", "transfer-encoding", "connection", "accept", "upgrade", "te", "trailer", "origin", "cookie", "mcp-session-id", "mcp-protocol-version", "proxy-authorization",
];

pub fn validate_header_name(n: &str) -> Result<String, String> {
    let n = n.trim();
    let ok = !n.is_empty() && n.len() <= 40 && n.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') && !FORBIDDEN_HEADERS.contains(&n.to_ascii_lowercase().as_str());
    ok.then(|| n.to_string()).ok_or_else(|| "El nombre de la cabecera no es válido (letras, números y guiones; no puede ser una cabecera reservada).".to_string())
}

pub fn validate_secret(v: &str) -> Result<String, String> {
    let v = v.trim();
    if v.len() < 4 || v.len() > 2000 || v.chars().any(|c| c.is_control()) {
        return Err("El valor de la cabecera no es válido (de 4 a 2000 caracteres, sin saltos de línea).".to_string());
    }
    Ok(v.to_string())
}

fn slugify(name: &str) -> String {
    let mut s: String = name.to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    while s.contains("--") {
        s = s.replace("--", "-");
    }
    let s = s.trim_matches('-');
    let s: String = s.chars().take(24).collect();
    let s = s.trim_matches('-').to_string();
    if s.is_empty() {
        "servidor".to_string()
    } else {
        s
    }
}

/// Un id válido para la ruta `/mcp/<id>`.
pub fn is_valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 32 && id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-') && !id.starts_with('-')
}

// ───────────────────────── Registro ─────────────────────────

#[derive(Serialize, Deserialize, Clone, Debug)]
struct Stored {
    id: String,
    name: String,
    url: String,
    #[serde(default = "default_header")]
    header_name: String,
    #[serde(default = "yes")]
    enabled: bool,
    #[serde(default)]
    apps: Vec<String>,
    #[serde(default)]
    secret_hint: Option<String>,
}
fn default_header() -> String {
    "Authorization".to_string()
}
fn yes() -> bool {
    true
}

#[derive(Serialize, Deserialize, Default)]
struct File {
    #[serde(default)]
    servers: Vec<Stored>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct McpInfo {
    pub id: String,
    pub name: String,
    pub url: String,
    pub header_name: String,
    pub enabled: bool,
    pub has_auth: bool,
    /// Últimos 4 caracteres del secreto guardado.
    pub auth_hint: Option<String>,
    pub apps: Vec<String>,
}

pub struct McpUpstream {
    pub url: String,
    pub header: Option<(String, String)>,
    pub loopback: bool,
}

impl std::fmt::Debug for McpUpstream {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("McpUpstream").field("url", &self.url).field("header", &self.header.as_ref().map(|(n, _)| (n, "***"))).finish()
    }
}

#[derive(Debug, PartialEq)]
pub enum Denied {
    NotFound,
    Disabled,
    NotAllowed,
}

pub struct McpRegistry {
    path: PathBuf,
    store: Box<dyn SecretStore>,
    io: Mutex<()>,
}

impl McpRegistry {
    pub fn new(path: PathBuf, store: Box<dyn SecretStore>) -> Self {
        McpRegistry { path, store, io: Mutex::new(()) }
    }

    fn load(&self) -> File {
        let mut f: File = std::fs::read_to_string(&self.path).ok().and_then(|r| serde_json::from_str(&r).ok()).unwrap_or_default();
        f.servers.retain(|s| is_valid_id(&s.id));
        for s in &mut f.servers {
            s.apps.retain(|a| SUITE_APP_IDS.contains(&a.as_str()));
        }
        f
    }

    fn save(&self, f: &File) -> Result<(), String> {
        let json = serde_json::to_string_pretty(f).map_err(|_| "No se pudo preparar la configuración".to_string())?;
        let tmp = self.path.with_extension("tmp");
        std::fs::write(&tmp, json).map_err(|_| "No se pudo guardar la configuración".to_string())?;
        std::fs::rename(&tmp, &self.path).map_err(|_| "No se pudo guardar la configuración".to_string())
    }

    fn locked<T>(&self, f: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
        let _g = self.io.lock().map_err(|_| "bloqueado".to_string())?;
        f()
    }

    fn info(&self, s: &Stored) -> McpInfo {
        let has_auth = self.store.get(&secret_name(&s.id)).is_some();
        McpInfo { id: s.id.clone(), name: s.name.clone(), url: s.url.clone(), header_name: s.header_name.clone(), enabled: s.enabled, has_auth, auth_hint: if has_auth { s.secret_hint.clone() } else { None }, apps: s.apps.clone() }
    }

    pub fn list(&self) -> Vec<McpInfo> {
        self.load().servers.iter().map(|s| self.info(s)).collect()
    }

    pub fn add(&self, name: &str, url: &str, header_name: Option<&str>, secret: Option<&str>) -> Result<String, String> {
        let name = validate_name(name)?;
        let url = validate_url(url)?;
        let header_name = match header_name.map(str::trim).filter(|h| !h.is_empty()) {
            Some(h) => validate_header_name(h)?,
            None => default_header(),
        };
        let secret = match secret.map(str::trim).filter(|s| !s.is_empty()) {
            Some(s) => Some(validate_secret(s)?),
            None => None,
        };
        self.locked(|| {
            let mut f = self.load();
            if f.servers.len() >= MAX_SERVERS {
                return Err("Hay demasiados servidores MCP configurados.".to_string());
            }
            let base = slugify(&name);
            let mut id = base.clone();
            let mut n = 2;
            while f.servers.iter().any(|s| s.id == id) {
                id = format!("{base}-{n}");
                n += 1;
            }
            let hint = secret.as_ref().map(|s| s.chars().rev().take(4).collect::<Vec<_>>().into_iter().rev().collect::<String>());
            if let Some(s) = &secret {
                self.store.set(&secret_name(&id), s)?;
            }
            f.servers.push(Stored { id: id.clone(), name, url, header_name, enabled: true, apps: vec![], secret_hint: hint });
            self.save(&f)?;
            Ok(id)
        })
    }

    pub fn update(&self, id: &str, name: Option<String>, url: Option<String>, header_name: Option<String>, enabled: Option<bool>) -> Result<(), String> {
        self.locked(|| {
            let mut f = self.load();
            let s = f.servers.iter_mut().find(|s| s.id == id).ok_or("Servidor desconocido")?;
            if let Some(n) = name {
                s.name = validate_name(&n)?;
            }
            if let Some(u) = url {
                s.url = validate_url(&u)?;
            }
            if let Some(h) = header_name {
                s.header_name = validate_header_name(&h)?;
            }
            if let Some(e) = enabled {
                s.enabled = e;
            }
            self.save(&f)
        })
    }

    pub fn set_secret(&self, id: &str, value: &str) -> Result<(), String> {
        let v = validate_secret(value)?;
        self.locked(|| {
            let mut f = self.load();
            let s = f.servers.iter_mut().find(|s| s.id == id).ok_or("Servidor desconocido")?;
            self.store.set(&secret_name(id), &v)?;
            s.secret_hint = Some(v.chars().rev().take(4).collect::<Vec<_>>().into_iter().rev().collect());
            self.save(&f)
        })
    }

    pub fn clear_secret(&self, id: &str) -> Result<(), String> {
        self.locked(|| {
            let mut f = self.load();
            let s = f.servers.iter_mut().find(|s| s.id == id).ok_or("Servidor desconocido")?;
            self.store.delete(&secret_name(id))?;
            s.secret_hint = None;
            self.save(&f)
        })
    }

    pub fn remove(&self, id: &str) -> Result<(), String> {
        self.locked(|| {
            let mut f = self.load();
            if !f.servers.iter().any(|s| s.id == id) {
                return Err("Servidor desconocido".to_string());
            }
            self.store.delete(&secret_name(id))?;
            f.servers.retain(|s| s.id != id);
            self.save(&f)
        })
    }

    pub fn set_app(&self, id: &str, app_id: &str, allowed: bool) -> Result<(), String> {
        if !SUITE_APP_IDS.contains(&app_id) {
            return Err("App desconocida".to_string());
        }
        self.locked(|| {
            let mut f = self.load();
            let s = f.servers.iter_mut().find(|s| s.id == id).ok_or("Servidor desconocido")?;
            s.apps.retain(|a| a != app_id);
            if allowed {
                s.apps.push(app_id.to_string());
            }
            self.save(&f)
        })
    }

    /// Destino al que una app puede reenviar: el servidor debe existir, estar activado y tenerla autorizada.
    pub fn upstream_for(&self, id: &str, app_id: &str) -> Result<McpUpstream, Denied> {
        let f = self.load();
        let s = f.servers.iter().find(|s| s.id == id).ok_or(Denied::NotFound)?;
        if !s.enabled {
            return Err(Denied::Disabled);
        }
        if !s.apps.iter().any(|a| a == app_id) {
            return Err(Denied::NotAllowed);
        }
        let header = self.store.get(&secret_name(id)).map(|v| (s.header_name.clone(), v));
        let loopback = url::Url::parse(&s.url).ok().and_then(|u| u.host_str().map(is_loopback_host)).unwrap_or(false);
        Ok(McpUpstream { url: s.url.clone(), header, loopback })
    }

    /// Servidores que esta app puede usar (activados y autorizados): `(id, nombre)`.
    pub fn for_app(&self, app_id: &str) -> Vec<(String, String)> {
        self.load().servers.into_iter().filter(|s| s.enabled && s.apps.iter().any(|a| a == app_id)).map(|s| (s.id, s.name)).collect()
    }

    /// Para pruebas desde Looma One (sin pasar por permisos de apps).
    pub fn upstream_for_test(&self, id: &str) -> Result<McpUpstream, String> {
        let f = self.load();
        let s = f.servers.iter().find(|s| s.id == id).ok_or("Servidor desconocido")?;
        let header = self.store.get(&secret_name(id)).map(|v| (s.header_name.clone(), v));
        let loopback = url::Url::parse(&s.url).ok().and_then(|u| u.host_str().map(is_loopback_host)).unwrap_or(false);
        Ok(McpUpstream { url: s.url.clone(), header, loopback })
    }
}

// ───────────────────────── Prueba de conexión ─────────────────────────

/// Extrae el primer mensaje JSON-RPC de un cuerpo JSON o de un flujo SSE (`data: {...}`).
pub fn parse_rpc_body(body: &str) -> Option<Value> {
    let t = body.trim();
    if t.starts_with('{') {
        return serde_json::from_str(t).ok();
    }
    t.lines().filter_map(|l| l.strip_prefix("data:")).filter_map(|d| serde_json::from_str::<Value>(d.trim()).ok()).find(|v| v.get("jsonrpc").is_some())
}

/// `initialize` contra el servidor: confirma que la URL y la cabecera funcionan. Devuelve «nombre versión».
pub fn test_connection(up: &McpUpstream) -> Result<String, String> {
    let body = json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": { "protocolVersion": "2025-03-26", "capabilities": {}, "clientInfo": { "name": "looma-one", "version": env!("CARGO_PKG_VERSION") } } });
    let mut req = upstream_agent(up.loopback, 30).post(&up.url).set("Content-Type", "application/json").set("Accept", "application/json, text/event-stream");
    if let Some((n, v)) = &up.header {
        req = req.set(n, v);
    }
    let resp = req.timeout(Duration::from_secs(30)).send_json(body).map_err(|e| match e {
        ureq::Error::Status(401 | 403, _) => "El servidor rechazó la autenticación. Revisa la cabecera.".to_string(),
        ureq::Error::Status(404, _) => "El servidor no encontró esa dirección.".to_string(),
        ureq::Error::Status(c, _) => format!("El servidor respondió con el estado HTTP {c}."),
        ureq::Error::Transport(_) => "No se pudo conectar con el servidor MCP.".to_string(),
    })?;
    if (300..400).contains(&resp.status()) {
        return Err("El servidor respondió con una redirección; usa la URL final.".to_string());
    }
    let mut text = String::new();
    std::io::Read::read_to_string(&mut std::io::Read::take(resp.into_reader(), 256 * 1024), &mut text).map_err(|_| "Respuesta ilegible.".to_string())?;
    let v = parse_rpc_body(&text).ok_or("El servidor no respondió como un servidor MCP.")?;
    if v.get("error").is_some() {
        return Err("El servidor devolvió un error al iniciar la sesión MCP.".to_string());
    }
    let name = v.pointer("/result/serverInfo/name").and_then(|n| n.as_str()).unwrap_or("servidor MCP");
    let ver = v.pointer("/result/serverInfo/version").and_then(|n| n.as_str()).unwrap_or("");
    Ok(format!("{} {}", name.chars().take(60).collect::<String>(), ver.chars().take(20).collect::<String>()).trim().to_string())
}

// ───────────────────────── Comandos ─────────────────────────

pub fn init(r: Arc<McpRegistry>) {
    let _ = REGISTRY.set(r);
}

pub fn get() -> Result<&'static Arc<McpRegistry>, String> {
    REGISTRY.get().ok_or_else(|| "Los servidores MCP no están disponibles".to_string())
}

#[tauri::command]
pub fn mcp_list() -> Result<Vec<McpInfo>, String> {
    Ok(get()?.list())
}

#[tauri::command]
pub fn mcp_add(name: String, url: String, header_name: Option<String>, secret: Option<String>) -> Result<Vec<McpInfo>, String> {
    let r = get()?;
    r.add(&name, &url, header_name.as_deref(), secret.as_deref())?;
    Ok(r.list())
}

#[tauri::command]
pub fn mcp_update(id: String, name: Option<String>, url: Option<String>, header_name: Option<String>, enabled: Option<bool>) -> Result<Vec<McpInfo>, String> {
    let r = get()?;
    r.update(&id, name, url, header_name, enabled)?;
    Ok(r.list())
}

#[tauri::command]
pub fn mcp_set_secret(id: String, value: String) -> Result<Vec<McpInfo>, String> {
    let r = get()?;
    r.set_secret(&id, &value)?;
    Ok(r.list())
}

#[tauri::command]
pub fn mcp_clear_secret(id: String) -> Result<Vec<McpInfo>, String> {
    let r = get()?;
    r.clear_secret(&id)?;
    Ok(r.list())
}

#[tauri::command]
pub fn mcp_remove(id: String) -> Result<Vec<McpInfo>, String> {
    let r = get()?;
    r.remove(&id)?;
    Ok(r.list())
}

#[tauri::command]
pub fn mcp_set_app(id: String, app_id: String, allowed: bool) -> Result<Vec<McpInfo>, String> {
    let r = get()?;
    r.set_app(&id, &app_id, allowed)?;
    Ok(r.list())
}

/// Hace un `initialize` real contra el servidor (envía una petición de inicio de sesión MCP; no ejecuta herramientas).
#[tauri::command]
pub async fn mcp_test(id: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let up = get()?.upstream_for_test(&id)?;
        test_connection(&up)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::vault::MemoryStore;

    fn reg(tag: &str) -> McpRegistry {
        let p = std::env::temp_dir().join(format!("looma-mcp-{tag}-{}.json", std::process::id()));
        let _ = std::fs::remove_file(&p);
        McpRegistry::new(p, Box::new(MemoryStore::default()))
    }

    #[test]
    fn url_rules() {
        assert_eq!(validate_url(" https://mcp.example.com/mcp ").unwrap(), "https://mcp.example.com/mcp");
        assert!(validate_url("http://127.0.0.1:8080/mcp").is_ok() && validate_url("http://localhost:3000/").is_ok());
        for bad in ["", "http://example.com/mcp", "http://127.0.0.1.evil.com/", "https://u:p@x.com/mcp", "https://x.com/mcp?key=abc", "https://x.com/mcp#a", "file:///C:/x", "javascript:alert(1)", "ftp://x.com", "x", &format!("https://x.com/{}", "a".repeat(300))] {
            assert!(validate_url(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn header_rules() {
        assert!(validate_header_name("Authorization").is_ok() && validate_header_name("X-Api-Key").is_ok());
        for bad in ["", "Host", "content-length", "Mcp-Session-Id", "Cookie", "Origin", "a b", "x:y", "x\r\ny", "Transfer-Encoding", &"a".repeat(41)] {
            assert!(validate_header_name(bad).is_err(), "{bad:?}");
        }
        assert!(validate_secret("Bearer abc123").is_ok());
        for bad in ["", "abc", "ok\r\nX-Evil: 1", "tab\tx1234", &"a".repeat(2001)] {
            assert!(validate_secret(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn ids_are_safe_and_unique() {
        let r = reg("ids");
        let a = r.add("GitHub MCP!!", "https://x.com/mcp", None, None).unwrap();
        let b = r.add("GitHub MCP!!", "https://y.com/mcp", None, None).unwrap();
        assert_eq!((a.as_str(), b.as_str()), ("github-mcp", "github-mcp-2"));
        assert!(is_valid_id(&a) && is_valid_id(&b));
        assert_eq!(slugify("¿¿¿"), "servidor");
        for bad in ["", "-x", "A", "a/b", "../x", "a b", &"a".repeat(33)] {
            assert!(!is_valid_id(bad), "{bad:?}");
        }
        let _ = std::fs::remove_file(&r.path);
    }

    #[test]
    fn the_secret_lives_only_in_the_vault() {
        let r = reg("vault");
        let id = r.add("Mi servidor", "https://x.com/mcp", Some("X-Api-Key"), Some("clave-super-secreta-7777")).unwrap();
        let disk = std::fs::read_to_string(&r.path).unwrap();
        assert!(!disk.contains("super-secreta") && disk.contains("7777"));
        let info = &r.list()[0];
        assert!(info.has_auth && info.auth_hint.as_deref() == Some("7777") && info.header_name == "X-Api-Key");
        assert!(!serde_json::to_string(info).unwrap().contains("super-secreta"));
        r.clear_secret(&id).unwrap();
        assert!(!r.list()[0].has_auth);
        r.set_secret(&id, "Bearer nuevo-token-1111").unwrap();
        assert_eq!(r.list()[0].auth_hint.as_deref(), Some("1111"));
        r.remove(&id).unwrap();
        assert!(r.list().is_empty() && r.store.get(&secret_name(&id)).is_none());
        let _ = std::fs::remove_file(&r.path);
    }

    #[test]
    fn apps_need_explicit_permission_per_server() {
        let r = reg("perm");
        let id = r.add("S", "https://x.com/mcp", None, Some("Bearer tok-abcdef")).unwrap();
        assert_eq!(r.upstream_for(&id, "looma-docs").unwrap_err(), Denied::NotAllowed);
        r.set_app(&id, "looma-docs", true).unwrap();
        let up = r.upstream_for(&id, "looma-docs").unwrap();
        assert_eq!(up.header, Some(("Authorization".to_string(), "Bearer tok-abcdef".to_string())));
        assert_eq!(r.upstream_for(&id, "looma-sheets").unwrap_err(), Denied::NotAllowed);
        assert_eq!(r.for_app("looma-docs").len(), 1);
        assert!(r.for_app("looma-sheets").is_empty());
        r.update(&id, None, None, None, Some(false)).unwrap();
        assert_eq!(r.upstream_for(&id, "looma-docs").unwrap_err(), Denied::Disabled);
        assert!(r.for_app("looma-docs").is_empty());
        assert_eq!(r.upstream_for("nope", "looma-docs").unwrap_err(), Denied::NotFound);
        assert!(r.set_app(&id, "../x", true).is_err());
        assert!(!format!("{:?}", up).contains("tok-abcdef"), "Debug no debe mostrar el secreto");
        let _ = std::fs::remove_file(&r.path);
    }

    #[test]
    fn corrupt_config_is_ignored_safely() {
        let r = reg("corrupt");
        std::fs::write(&r.path, r#"{"servers":[{"id":"../evil","name":"x","url":"https://x.com"},{"id":"ok","name":"x","url":"https://x.com","apps":["looma-docs","../x"]}]}"#).unwrap();
        let l = r.list();
        assert_eq!(l.len(), 1);
        assert_eq!(l[0].apps, vec!["looma-docs".to_string()]);
        std::fs::write(&r.path, "no json").unwrap();
        assert!(r.list().is_empty());
        let _ = std::fs::remove_file(&r.path);
    }

    #[test]
    fn parses_json_and_sse_rpc_bodies() {
        let j = r#"{"jsonrpc":"2.0","id":1,"result":{"serverInfo":{"name":"x"}}}"#;
        assert!(parse_rpc_body(j).is_some());
        let sse = format!("event: message\ndata: {j}\n\n");
        assert_eq!(parse_rpc_body(&sse).unwrap()["id"], 1);
        assert!(parse_rpc_body("data: no json\n").is_none() && parse_rpc_body("").is_none());
    }
}
