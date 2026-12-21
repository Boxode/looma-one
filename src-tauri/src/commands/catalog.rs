//! Descarga del catálogo público de la suite (`apps.json`) con caché en disco para trabajar sin conexión.
//!
//! La interfaz NO elige la URL: solo existe esta dirección fija, por HTTPS. Rust solo transporta el JSON (validado en
//! forma y tamaño); la interfaz lo interpreta y vuelve a validar cada campo antes de usarlo.

use serde::{Deserialize, Serialize};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tauri::Manager;

pub const CATALOG_URL: &str = "https://getlooma.one/cdn/catalog/apps.json";
const MAX_CATALOG_BYTES: u64 = 2_000_000;
const CACHE_FILE: &str = "catalog-cache.json";
const NETWORK_TIMEOUT: Duration = Duration::from_secs(8);

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
struct CacheEntry {
    fetched_at: u64,
    body: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CatalogResponse {
    /// «network» (recién descargado) o «cache» (copia guardada: sin conexión o la web no respondió).
    pub source: &'static str,
    /// Segundos Unix en que se descargó el contenido.
    pub fetched_at: u64,
    pub body: String,
    /// Motivo por el que no se pudo usar la red (solo con `source == "cache"`).
    pub network_error: Option<String>,
}

fn now_secs() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// El catálogo debe ser un objeto JSON con `schemaVersion` numérico y una lista `apps`.
pub fn validate_catalog_body(body: &str) -> Result<(), String> {
    if body.len() as u64 > MAX_CATALOG_BYTES {
        return Err("El catálogo es demasiado grande".into());
    }
    let v: serde_json::Value = serde_json::from_str(body).map_err(|_| "El catálogo no es JSON válido".to_string())?;
    let ok = v.get("schemaVersion").map(|s| s.is_number()).unwrap_or(false) && v.get("apps").map(|a| a.is_array()).unwrap_or(false);
    if ok {
        Ok(())
    } else {
        Err("El catálogo no tiene el formato esperado".into())
    }
}

fn fetch_from_network() -> Result<String, String> {
    let agent = ureq::AgentBuilder::new().timeout(NETWORK_TIMEOUT).https_only(true).redirects(3).build();
    let resp = agent
        .get(CATALOG_URL)
        .set("Accept", "application/json")
        .call()
        .map_err(|e| match e {
            ureq::Error::Status(code, _) => format!("La web respondió con el estado {code}"),
            ureq::Error::Transport(_) => "Sin conexión con getlooma.one".to_string(),
        })?;
    let mut buf = Vec::new();
    resp.into_reader().take(MAX_CATALOG_BYTES + 1).read_to_end(&mut buf).map_err(|_| "Se cortó la descarga del catálogo".to_string())?;
    if buf.len() as u64 > MAX_CATALOG_BYTES {
        return Err("El catálogo es demasiado grande".into());
    }
    String::from_utf8(buf).map_err(|_| "El catálogo no es texto UTF-8".to_string())
}

/// El catálogo guardado (ya validado en forma), para que el instalador decida desde datos propios y no desde la interfaz.
pub fn cached_catalog_value(path: &Path) -> Option<serde_json::Value> {
    read_cache(path).and_then(|c| serde_json::from_str(&c.body).ok())
}

fn read_cache(path: &Path) -> Option<CacheEntry> {
    let meta = std::fs::metadata(path).ok()?;
    if meta.len() > MAX_CATALOG_BYTES + 1024 {
        return None;
    }
    let entry: CacheEntry = serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok()?;
    validate_catalog_body(&entry.body).ok()?;
    Some(entry)
}

/// Escritura atómica (archivo temporal + renombrar) para no dejar una caché a medias si se corta la luz.
fn write_cache(path: &Path, entry: &CacheEntry) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, serde_json::to_vec(entry).map_err(std::io::Error::other)?)?;
    std::fs::rename(&tmp, path)
}

/// Lógica completa con la red inyectada (para poder probarla sin conexión).
pub fn load_catalog_with(fetch: impl Fn() -> Result<String, String>, cache_path: &Path, now: u64) -> Result<CatalogResponse, String> {
    let network = fetch().and_then(|body| validate_catalog_body(&body).map(|_| body));
    match network {
        Ok(body) => {
            let _ = write_cache(cache_path, &CacheEntry { fetched_at: now, body: body.clone() });
            Ok(CatalogResponse { source: "network", fetched_at: now, body, network_error: None })
        }
        Err(reason) => match read_cache(cache_path) {
            Some(c) => Ok(CatalogResponse { source: "cache", fetched_at: c.fetched_at, body: c.body, network_error: Some(reason) }),
            None => Err(reason),
        },
    }
}

pub(crate) fn cache_path(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    app.path().app_cache_dir().map(|d| d.join(CACHE_FILE)).map_err(|_| "No se pudo ubicar la carpeta de caché".to_string())
}

#[tauri::command]
pub async fn fetch_catalog(app: tauri::AppHandle) -> Result<CatalogResponse, String> {
    let path = cache_path(&app)?;
    tauri::async_runtime::spawn_blocking(move || load_catalog_with(fetch_from_network, &path, now_secs()))
        .await
        .map_err(|_| "La descarga del catálogo falló".to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    const GOOD: &str = r#"{"schemaVersion":1,"apps":[]}"#;

    fn tmp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("looma-one-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir.join(CACHE_FILE)
    }

    #[test]
    fn validates_shape_and_size() {
        assert!(validate_catalog_body(GOOD).is_ok());
        for bad in ["", "nope", "[]", r#"{"apps":[]}"#, r#"{"schemaVersion":"1","apps":[]}"#, r#"{"schemaVersion":1}"#, r#"{"schemaVersion":1,"apps":{}}"#] {
            assert!(validate_catalog_body(bad).is_err(), "debería rechazar {bad:?}");
        }
        let huge = format!(r#"{{"schemaVersion":1,"apps":[],"x":"{}"}}"#, "a".repeat(MAX_CATALOG_BYTES as usize));
        assert!(validate_catalog_body(&huge).is_err());
    }

    #[test]
    fn network_success_is_cached_and_reported() {
        let p = tmp("ok");
        let r = load_catalog_with(|| Ok(GOOD.to_string()), &p, 100).unwrap();
        assert_eq!((r.source, r.fetched_at, r.network_error), ("network", 100, None));
        assert_eq!(read_cache(&p).unwrap().body, GOOD);
    }

    #[test]
    fn offline_falls_back_to_the_saved_copy() {
        let p = tmp("offline");
        load_catalog_with(|| Ok(GOOD.to_string()), &p, 100).unwrap();
        let r = load_catalog_with(|| Err("Sin conexión".into()), &p, 999).unwrap();
        assert_eq!(r.source, "cache");
        assert_eq!(r.fetched_at, 100, "la fecha es la de la descarga original, no la de ahora");
        assert_eq!(r.network_error.as_deref(), Some("Sin conexión"));
    }

    #[test]
    fn offline_without_cache_is_an_error() {
        let p = tmp("nocache");
        assert_eq!(load_catalog_with(|| Err("Sin conexión".into()), &p, 1), Err("Sin conexión".to_string()));
    }

    #[test]
    fn a_bad_download_never_overwrites_a_good_cache() {
        let p = tmp("badbody");
        load_catalog_with(|| Ok(GOOD.to_string()), &p, 100).unwrap();
        let r = load_catalog_with(|| Ok("<html>captive portal</html>".to_string()), &p, 200).unwrap();
        assert_eq!((r.source, r.fetched_at), ("cache", 100));
        assert_eq!(read_cache(&p).unwrap().body, GOOD);
    }

    #[test]
    fn corrupt_cache_is_ignored() {
        let p = tmp("corrupt");
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(&p, "{ not json").unwrap();
        assert!(load_catalog_with(|| Err("x".into()), &p, 1).is_err());
    }

    /// Prueba manual contra la web real: cargo test --lib live_catalog -- --ignored
    #[test]
    #[ignore]
    fn live_catalog_downloads_and_validates() {
        let body = fetch_from_network().expect("descarga");
        validate_catalog_body(&body).expect("formato");
    }

    #[test]
    fn the_url_is_https_on_the_official_host() {
        assert!(CATALOG_URL.starts_with("https://getlooma.one/"));
    }
}
