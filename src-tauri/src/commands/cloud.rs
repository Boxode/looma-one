//! Proveedores de IA en la nube con tus propias claves (BYOK) y permisos por app.
//!
//! - Las claves viven SOLO en el llavero del sistema (`vault.rs`). Aquí se guarda únicamente la configuración no secreta
//!   (modelo, URL del proveedor «personalizado», activado) y los últimos 4 caracteres de cada clave para reconocerla.
//! - Las apps nunca ven una clave: piden al gateway un modelo `proveedor/modelo` (p. ej. `openai/gpt-4o-mini`) y el
//!   gateway añade la clave al reenviar. Usar la nube exige DOS permisos: proveedor activado con clave, y la app
//!   autorizada («Permitir nube») por la persona. Por defecto ninguna app puede enviar nada fuera del equipo.
//! - Los destinos son fijos por proveedor; solo «personalizado» admite una URL elegida (https, o http en loopback).

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use crate::commands::deep_link::SUITE_APP_IDS;
use crate::commands::vault::SecretStore;

pub const PROVIDER_IDS: [&str; 5] = ["openai", "anthropic", "google", "grok", "custom"];
static CLOUD: OnceLock<Arc<Cloud>> = OnceLock::new();

pub fn display_name(id: &str) -> &'static str {
    match id {
        "openai" => "OpenAI",
        "anthropic" => "Anthropic Claude",
        "google" => "Google Gemini",
        "grok" => "xAI Grok",
        _ => "Personalizado (compatible con OpenAI)",
    }
}

/// Base de la API compatible con OpenAI de cada proveedor.
pub fn fixed_base(id: &str) -> Option<&'static str> {
    match id {
        "openai" => Some("https://api.openai.com/v1"),
        "anthropic" => Some("https://api.anthropic.com/v1"),
        "google" => Some("https://generativelanguage.googleapis.com/v1beta/openai"),
        "grok" => Some("https://api.x.ai/v1"),
        _ => None,
    }
}

pub fn default_model(id: &str) -> &'static str {
    match id {
        "openai" => "gpt-4o-mini",
        "anthropic" => "claude-sonnet-5-5",
        "google" => "gemini-2.5-flash",
        "grok" => "grok-3-mini",
        _ => "",
    }
}

fn secret_name(id: &str) -> String {
    format!("provider:{id}")
}

// ───────────────────────── Validaciones ─────────────────────────

pub fn validate_key(k: &str) -> Result<String, String> {
    let k = k.trim();
    if k.len() < 8 || k.len() > 512 || k.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err("La clave no parece válida (de 8 a 512 caracteres, sin espacios).".to_string());
    }
    Ok(k.to_string())
}

pub fn validate_model(m: &str) -> Result<String, String> {
    let m = m.trim();
    let ok = !m.is_empty() && m.len() <= 100 && m.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | ':' | '/')) && !m.contains("..") && !m.starts_with('/');
    ok.then(|| m.to_string()).ok_or_else(|| "El nombre del modelo no es válido.".to_string())
}

fn is_loopback_host(host: &str) -> bool {
    matches!(host, "127.0.0.1" | "localhost" | "[::1]" | "::1")
}

/// URL del proveedor «personalizado»: https en cualquier sitio, o http solo hacia este mismo equipo.
pub fn validate_custom_base(raw: &str) -> Result<String, String> {
    let bad = || "La URL no es válida: usa https://… (o http://127.0.0.1:puerto/v1 para un servidor local).".to_string();
    let raw = raw.trim();
    if raw.is_empty() || raw.len() > 200 {
        return Err(bad());
    }
    let u = url::Url::parse(raw).map_err(|_| bad())?;
    let host = u.host_str().ok_or_else(bad)?;
    let scheme_ok = u.scheme() == "https" || (u.scheme() == "http" && is_loopback_host(host));
    if !scheme_ok || !u.username().is_empty() || u.password().is_some() || u.query().is_some() || u.fragment().is_some() {
        return Err(bad());
    }
    Ok(raw.trim_end_matches('/').to_string())
}

// ───────────────────────── Destino de un modelo ─────────────────────────

#[derive(Debug, PartialEq)]
pub enum Target {
    Local,
    Cloud { provider: String, model: String },
}

/// `openai/gpt-4o-mini` → nube; cualquier otro nombre → motor local.
pub fn parse_target(model: &str) -> Target {
    if let Some((p, m)) = model.split_once('/') {
        if PROVIDER_IDS.contains(&p) && !m.is_empty() {
            return Target::Cloud { provider: p.to_string(), model: m.to_string() };
        }
    }
    Target::Local
}

// ───────────────────────── Configuración persistida ─────────────────────────

#[derive(Serialize, Deserialize, Clone, Debug)]
struct Stored {
    id: String,
    model: String,
    #[serde(default)]
    base_url: String,
    #[serde(default = "yes")]
    enabled: bool,
    #[serde(default)]
    key_hint: Option<String>,
}
fn yes() -> bool {
    true
}

#[derive(Serialize, Deserialize, Default)]
struct ConfigFile {
    #[serde(default)]
    providers: Vec<Stored>,
    /// Apps autorizadas a usar proveedores en la nube.
    #[serde(default)]
    cloud_apps: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderInfo {
    pub id: String,
    pub name: String,
    pub model: String,
    pub base_url: String,
    /// Solo «personalizado» permite cambiar la URL.
    pub editable_base: bool,
    pub enabled: bool,
    pub has_key: bool,
    /// Últimos 4 caracteres de la clave guardada (para reconocerla).
    pub key_hint: Option<String>,
}

pub struct Upstream {
    pub url: String,
    pub key: String,
    pub model: String,
    pub loopback: bool,
}

/// La clave nunca aparece al imprimir (logs, errores de pruebas…).
impl std::fmt::Debug for Upstream {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Upstream").field("url", &self.url).field("model", &self.model).field("key", &"***").finish()
    }
}

pub struct Cloud {
    path: PathBuf,
    store: Box<dyn SecretStore>,
    io: Mutex<()>,
}

impl Cloud {
    pub fn new(path: PathBuf, store: Box<dyn SecretStore>) -> Self {
        Cloud { path, store, io: Mutex::new(()) }
    }

    fn load(&self) -> ConfigFile {
        let mut f: ConfigFile = std::fs::read_to_string(&self.path).ok().and_then(|r| serde_json::from_str(&r).ok()).unwrap_or_default();
        f.providers.retain(|p| PROVIDER_IDS.contains(&p.id.as_str()));
        f.cloud_apps.retain(|a| SUITE_APP_IDS.contains(&a.as_str()));
        for id in PROVIDER_IDS {
            if !f.providers.iter().any(|p| p.id == id) {
                f.providers.push(Stored { id: id.to_string(), model: default_model(id).to_string(), base_url: String::new(), enabled: true, key_hint: None });
            }
        }
        f.providers.sort_by_key(|p| PROVIDER_IDS.iter().position(|i| *i == p.id));
        f
    }

    fn save(&self, f: &ConfigFile) -> Result<(), String> {
        let json = serde_json::to_string_pretty(f).map_err(|_| "No se pudo preparar la configuración".to_string())?;
        let tmp = self.path.with_extension("tmp");
        std::fs::write(&tmp, json).map_err(|_| "No se pudo guardar la configuración".to_string())?;
        std::fs::rename(&tmp, &self.path).map_err(|_| "No se pudo guardar la configuración".to_string())
    }

    fn locked<T>(&self, f: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
        let _g = self.io.lock().map_err(|_| "bloqueado".to_string())?;
        f()
    }

    pub fn list(&self) -> Vec<ProviderInfo> {
        let f = self.load();
        f.providers
            .iter()
            .map(|p| {
                let has_key = self.store.get(&secret_name(&p.id)).is_some();
                ProviderInfo {
                    id: p.id.clone(),
                    name: display_name(&p.id).to_string(),
                    model: p.model.clone(),
                    base_url: fixed_base(&p.id).map(String::from).unwrap_or_else(|| p.base_url.clone()),
                    editable_base: p.id == "custom",
                    enabled: p.enabled,
                    has_key,
                    key_hint: if has_key { p.key_hint.clone() } else { None },
                }
            })
            .collect()
    }

    pub fn save_key(&self, id: &str, key: &str) -> Result<(), String> {
        if !PROVIDER_IDS.contains(&id) {
            return Err("Proveedor desconocido".to_string());
        }
        let key = validate_key(key)?;
        self.locked(|| {
            self.store.set(&secret_name(id), &key)?;
            let mut f = self.load();
            if let Some(p) = f.providers.iter_mut().find(|p| p.id == id) {
                p.key_hint = Some(key.chars().rev().take(4).collect::<Vec<_>>().into_iter().rev().collect());
            }
            self.save(&f)
        })
    }

    pub fn remove_key(&self, id: &str) -> Result<(), String> {
        if !PROVIDER_IDS.contains(&id) {
            return Err("Proveedor desconocido".to_string());
        }
        self.locked(|| {
            self.store.delete(&secret_name(id))?;
            let mut f = self.load();
            if let Some(p) = f.providers.iter_mut().find(|p| p.id == id) {
                p.key_hint = None;
            }
            self.save(&f)
        })
    }

    pub fn update(&self, id: &str, model: Option<String>, base_url: Option<String>, enabled: Option<bool>) -> Result<(), String> {
        if !PROVIDER_IDS.contains(&id) {
            return Err("Proveedor desconocido".to_string());
        }
        self.locked(|| {
            let mut f = self.load();
            let p = f.providers.iter_mut().find(|p| p.id == id).ok_or("Proveedor desconocido")?;
            if let Some(m) = model {
                p.model = validate_model(&m)?;
            }
            if let Some(b) = base_url {
                if id != "custom" {
                    return Err("Este proveedor usa una dirección fija.".to_string());
                }
                p.base_url = validate_custom_base(&b)?;
            }
            if let Some(e) = enabled {
                p.enabled = e;
            }
            self.save(&f)
        })
    }

    /// Todo lo necesario para llamar al proveedor: debe estar activado, con modelo y con clave.
    pub fn upstream(&self, id: &str, model_override: Option<&str>) -> Result<Upstream, String> {
        let f = self.load();
        let p = f.providers.iter().find(|p| p.id == id).ok_or("Proveedor desconocido")?;
        if !p.enabled {
            return Err(format!("{} está desactivado en Looma One.", display_name(id)));
        }
        let key = self.store.get(&secret_name(id)).ok_or_else(|| format!("Falta la clave de {} en Looma One (sección IA → Claves).", display_name(id)))?;
        let base = match fixed_base(id) {
            Some(b) => b.to_string(),
            None => validate_custom_base(&p.base_url).map_err(|_| "Falta la URL del proveedor personalizado en Looma One.".to_string())?,
        };
        let model = match model_override {
            Some(m) => validate_model(m)?,
            None => validate_model(&p.model).map_err(|_| format!("Falta el modelo de {} en Looma One.", display_name(id)))?,
        };
        let loopback = url::Url::parse(&base).ok().and_then(|u| u.host_str().map(is_loopback_host)).unwrap_or(false);
        Ok(Upstream { url: format!("{base}/chat/completions"), key, model, loopback })
    }

    pub fn cloud_allowed(&self, app_id: &str) -> bool {
        self.load().cloud_apps.iter().any(|a| a == app_id)
    }

    pub fn set_cloud_allowed(&self, app_id: &str, allowed: bool) -> Result<(), String> {
        if !SUITE_APP_IDS.contains(&app_id) {
            return Err("App desconocida".to_string());
        }
        self.locked(|| {
            let mut f = self.load();
            f.cloud_apps.retain(|a| a != app_id);
            if allowed {
                f.cloud_apps.push(app_id.to_string());
            }
            self.save(&f)
        })
    }

    /// `proveedor/modelo` de cada proveedor listo para usarse (activado y con clave).
    pub fn ready_models(&self) -> Vec<String> {
        self.list().into_iter().filter(|p| p.enabled && p.has_key && !p.model.is_empty()).map(|p| format!("{}/{}", p.id, p.model)).collect()
    }
}

// ───────────────────────── Llamadas al proveedor ─────────────────────────

/// Sin redirecciones (la clave no debe acompañar a un desvío) y solo https salvo bucle local.
pub fn upstream_agent(loopback: bool, read_secs: u64) -> ureq::Agent {
    ureq::AgentBuilder::new().redirects(0).https_only(!loopback).timeout_connect(Duration::from_secs(10)).timeout_read(Duration::from_secs(read_secs)).build()
}

fn explain(status: u16) -> String {
    match status {
        401 | 403 => "El proveedor rechazó la clave. Revísala en Looma One.".to_string(),
        404 => "El proveedor no encontró el modelo o la dirección. Revisa el nombre del modelo.".to_string(),
        429 => "El proveedor limitó el uso (demasiadas peticiones o sin saldo).".to_string(),
        s if s >= 500 => format!("El proveedor tuvo un fallo temporal (HTTP {s})."),
        s => format!("El proveedor respondió con el estado HTTP {s}."),
    }
}

/// Prueba mínima de un proveedor: una pregunta corta. No devuelve ni registra la clave.
pub fn chat_once(up: &Upstream, prompt: &str) -> Result<String, String> {
    let body = json!({ "model": up.model, "messages": [{ "role": "user", "content": prompt }], "max_tokens": 20, "temperature": 0 });
    let resp = upstream_agent(up.loopback, 60)
        .post(&up.url)
        .set("Authorization", &format!("Bearer {}", up.key))
        .send_json(body)
        .map_err(|e| match e {
            ureq::Error::Status(code, _) => explain(code),
            ureq::Error::Transport(_) => "No se pudo conectar con el proveedor. Revisa tu conexión.".to_string(),
        })?;
    if (300..400).contains(&resp.status()) {
        return Err("El proveedor respondió con una redirección; revisa la URL.".to_string());
    }
    let v: Value = resp.into_json().map_err(|_| "Respuesta no válida del proveedor.".to_string())?;
    v.pointer("/choices/0/message/content").and_then(|c| c.as_str()).map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).ok_or_else(|| "El proveedor devolvió una respuesta vacía.".to_string())
}

// ───────────────────────── Comandos de la interfaz ─────────────────────────

pub fn init(cloud: Arc<Cloud>) {
    let _ = CLOUD.set(cloud);
}

pub fn get() -> Result<&'static Arc<Cloud>, String> {
    CLOUD.get().ok_or_else(|| "Las claves de IA no están disponibles".to_string())
}

#[tauri::command]
pub fn providers_list() -> Result<Vec<ProviderInfo>, String> {
    Ok(get()?.list())
}

#[tauri::command]
pub fn provider_save_key(id: String, key: String) -> Result<Vec<ProviderInfo>, String> {
    let c = get()?;
    c.save_key(&id, &key)?;
    Ok(c.list())
}

#[tauri::command]
pub fn provider_remove_key(id: String) -> Result<Vec<ProviderInfo>, String> {
    let c = get()?;
    c.remove_key(&id)?;
    Ok(c.list())
}

#[tauri::command]
pub fn provider_update(id: String, model: Option<String>, base_url: Option<String>, enabled: Option<bool>) -> Result<Vec<ProviderInfo>, String> {
    let c = get()?;
    c.update(&id, model, base_url, enabled)?;
    Ok(c.list())
}

/// Prueba la clave con una petición real al proveedor (envía una pregunta corta: puede consumir una fracción de tu saldo).
#[tauri::command]
pub async fn provider_test(id: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let up = get()?.upstream(&id, None)?;
        let t = Instant::now();
        let text = chat_once(&up, "Di solo: listo")?;
        Ok(format!("{} respondió en {} ms: «{}»", up.model, t.elapsed().as_millis(), text.chars().take(60).collect::<String>()))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::vault::MemoryStore;

    fn cloud(tag: &str) -> Cloud {
        let p = std::env::temp_dir().join(format!("looma-cloud-{tag}-{}.json", std::process::id()));
        let _ = std::fs::remove_file(&p);
        Cloud::new(p, Box::new(MemoryStore::default()))
    }

    #[test]
    fn model_targets() {
        assert_eq!(parse_target("openai/gpt-4o-mini"), Target::Cloud { provider: "openai".into(), model: "gpt-4o-mini".into() });
        assert_eq!(parse_target("custom/meta-llama/Llama-3"), Target::Cloud { provider: "custom".into(), model: "meta-llama/Llama-3".into() });
        for local in ["qwen2.5-0.5b", "looma-one", "", "openai", "openai/", "evil/gpt-4", "/gpt", "OPENAI/gpt"] {
            assert_eq!(parse_target(local), Target::Local, "{local:?}");
        }
    }

    #[test]
    fn key_and_model_validation() {
        assert_eq!(validate_key("  sk-abcdefgh1234  ").unwrap(), "sk-abcdefgh1234");
        for bad in ["", "corta", "con espacio dentro 12345", "tab\tkey12345", &"a".repeat(513)] {
            assert!(validate_key(bad).is_err(), "{bad:?}");
        }
        assert!(validate_model("gpt-4o-mini").is_ok() && validate_model("meta/llama-3.1:8b").is_ok());
        for bad in ["", "a b", "x;y", "m\nx", &"a".repeat(101), "../x", "/abs"] {
            assert!(validate_model(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn custom_base_only_https_or_loopback_http() {
        assert_eq!(validate_custom_base("https://api.example.com/v1/").unwrap(), "https://api.example.com/v1");
        assert!(validate_custom_base("http://127.0.0.1:11434/v1").is_ok());
        assert!(validate_custom_base("http://localhost:1234/v1").is_ok());
        for bad in ["", "http://example.com/v1", "http://127.0.0.1.evil.com/v1", "ftp://x.com", "https://user:pw@x.com/v1", "https://x.com/v1?key=1", "https://x.com/v1#a", "javascript:alert(1)", "file:///C:/x", "no es url", "https://localhost@evil.com/v1"] {
            assert!(validate_custom_base(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn keys_go_to_the_vault_never_to_the_file() {
        let c = cloud("vault");
        c.save_key("openai", "sk-secret-ABCDEFGH-1234").unwrap();
        let on_disk = std::fs::read_to_string(&c.path).unwrap();
        assert!(!on_disk.contains("sk-secret"), "la clave no debe estar en el archivo: {on_disk}");
        assert!(on_disk.contains("1234"), "solo los últimos 4");
        let info = c.list().into_iter().find(|p| p.id == "openai").unwrap();
        assert!(info.has_key && info.key_hint.as_deref() == Some("1234"));
        assert!(!serde_json::to_string(&info).unwrap().contains("sk-secret"));
        assert!(!c.list().into_iter().find(|p| p.id == "grok").unwrap().has_key);
        c.remove_key("openai").unwrap();
        let info = c.list().into_iter().find(|p| p.id == "openai").unwrap();
        assert!(!info.has_key && info.key_hint.is_none());
        assert!(c.save_key("nope", "sk-abcdefgh123").is_err());
        let _ = std::fs::remove_file(&c.path);
    }

    #[test]
    fn upstream_needs_key_enabled_and_known_destination() {
        let c = cloud("up");
        assert!(c.upstream("openai", None).unwrap_err().contains("Falta la clave"));
        c.save_key("openai", "sk-abcdefgh1234").unwrap();
        let up = c.upstream("openai", None).unwrap();
        assert_eq!((up.url.as_str(), up.model.as_str(), up.loopback), ("https://api.openai.com/v1/chat/completions", "gpt-4o-mini", false));
        assert_eq!(c.upstream("openai", Some("gpt-4o")).unwrap().model, "gpt-4o");
        assert!(c.upstream("openai", Some("x y")).is_err());
        c.update("openai", None, None, Some(false)).unwrap();
        assert!(c.upstream("openai", None).unwrap_err().contains("desactivado"));
        // Proveedores de dirección fija no aceptan otra URL.
        assert!(c.update("openai", None, Some("https://evil.com/v1".into()), None).is_err());
        // «Personalizado» necesita URL y modelo.
        c.save_key("custom", "local-key-12345").unwrap();
        assert!(c.upstream("custom", None).is_err());
        c.update("custom", Some("llama3.2".into()), Some("http://127.0.0.1:11434/v1".into()), None).unwrap();
        let up = c.upstream("custom", None).unwrap();
        assert!(up.loopback && up.url == "http://127.0.0.1:11434/v1/chat/completions");
        assert!(c.update("custom", None, Some("http://evil.com/v1".into()), None).is_err());
        let _ = std::fs::remove_file(&c.path);
    }

    #[test]
    fn apps_cannot_use_the_cloud_until_allowed() {
        let c = cloud("perm");
        assert!(!c.cloud_allowed("looma-docs"));
        c.set_cloud_allowed("looma-docs", true).unwrap();
        assert!(c.cloud_allowed("looma-docs") && !c.cloud_allowed("looma-sheets"));
        c.set_cloud_allowed("looma-docs", false).unwrap();
        assert!(!c.cloud_allowed("looma-docs"));
        assert!(c.set_cloud_allowed("../evil", true).is_err());
        let _ = std::fs::remove_file(&c.path);
    }

    #[test]
    fn ready_models_lists_only_enabled_providers_with_key() {
        let c = cloud("ready");
        assert!(c.ready_models().is_empty());
        c.save_key("grok", "xai-abcdefgh1234").unwrap();
        c.save_key("openai", "sk-abcdefgh1234").unwrap();
        assert_eq!(c.ready_models(), vec!["openai/gpt-4o-mini".to_string(), "grok/grok-3-mini".to_string()]);
        c.update("grok", None, None, Some(false)).unwrap();
        assert_eq!(c.ready_models(), vec!["openai/gpt-4o-mini".to_string()]);
        let _ = std::fs::remove_file(&c.path);
    }

    #[test]
    fn corrupt_or_foreign_config_is_ignored_safely() {
        let c = cloud("corrupt");
        std::fs::write(&c.path, r#"{"providers":[{"id":"evil","model":"x"}],"cloud_apps":["../x","looma-docs"]}"#).unwrap();
        assert_eq!(c.list().len(), 5);
        assert!(c.list().iter().all(|p| PROVIDER_IDS.contains(&p.id.as_str())));
        assert!(c.cloud_allowed("looma-docs") && !c.cloud_allowed("../x"));
        std::fs::write(&c.path, "no json").unwrap();
        assert_eq!(c.list().len(), 5);
        let _ = std::fs::remove_file(&c.path);
    }
}
