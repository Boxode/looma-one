//! Modo portable, enlaces `looma://` y diagnóstico.
//!
//! El diagnóstico NUNCA incluye claves, tokens ni contenido de documentos: solo versiones, estados y recuentos, con la
//! carpeta personal sustituida por `~`.

use serde::Serialize;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Manager};

use crate::commands::paths::{models_dir, runtime_dir, suite_dir};

pub const PORTABLE_MARKER: &str = "portable.txt";
pub const PORTABLE_DIR: &str = "LoomaData";

fn exe_dir() -> Option<PathBuf> {
    std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.to_path_buf()))
}

/// Portable: un `portable.txt` junto al ejecutable. No instala nada, no registra `looma://` por sí solo y guarda el
/// perfil del WebView (cuenta, ajustes) junto al programa.
pub fn is_portable() -> bool {
    exe_dir().is_some_and(|d| d.join(PORTABLE_MARKER).exists())
}

/// Debe llamarse antes de crear la ventana.
pub fn configure_portable_webview() {
    if is_portable() {
        if let Some(d) = exe_dir() {
            let dir = d.join(PORTABLE_DIR).join("webview");
            let _ = std::fs::create_dir_all(&dir);
            std::env::set_var("WEBVIEW2_USER_DATA_FOLDER", dir);
        }
    }
}

// ───────────────────────── Enlaces looma:// ─────────────────────────

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DeepLinkStatus {
    /// «registered» · «not-registered» · «managed» (el sistema lo gestiona al instalar) · «unknown»
    pub state: String,
    pub can_change: bool,
}

#[tauri::command]
#[allow(clippy::needless_return)]
pub fn deep_link_status(app: AppHandle) -> DeepLinkStatus {
    #[cfg(any(windows, target_os = "linux"))]
    {
        use tauri_plugin_deep_link::DeepLinkExt;
        return match app.deep_link().is_registered("looma") {
            Ok(true) => DeepLinkStatus { state: "registered".into(), can_change: true },
            Ok(false) => DeepLinkStatus { state: "not-registered".into(), can_change: true },
            Err(_) => DeepLinkStatus { state: "unknown".into(), can_change: true },
        };
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        let _ = app;
        DeepLinkStatus { state: "managed".into(), can_change: false }
    }
}

/// Registra `looma://` para ESTE ejecutable (solo a petición de la persona: escribe en el registro de Windows).
#[tauri::command]
pub fn deep_link_register(app: AppHandle) -> Result<DeepLinkStatus, String> {
    #[cfg(any(windows, target_os = "linux"))]
    {
        use tauri_plugin_deep_link::DeepLinkExt;
        app.deep_link().register("looma").map_err(|e| format!("No se pudo registrar looma://: {e}"))?;
    }
    Ok(deep_link_status(app))
}

#[tauri::command]
pub fn deep_link_unregister(app: AppHandle) -> Result<DeepLinkStatus, String> {
    #[cfg(any(windows, target_os = "linux"))]
    {
        use tauri_plugin_deep_link::DeepLinkExt;
        app.deep_link().unregister("looma").map_err(|e| format!("No se pudo quitar looma://: {e}"))?;
    }
    Ok(deep_link_status(app))
}

// ───────────────────────── Carpetas y caché ─────────────────────────

fn dir_size(p: &Path) -> u64 {
    std::fs::read_dir(p).map(|rd| rd.flatten().map(|e| match e.metadata() {
        Ok(m) if m.is_dir() => dir_size(&e.path()),
        Ok(m) => m.len(),
        Err(_) => 0,
    }).sum()).unwrap_or(0)
}

fn installers_cache(app: &AppHandle) -> Option<PathBuf> {
    app.path().app_cache_dir().ok().map(|d| d.join("installers"))
}

/// Vacía los instaladores descargados (se vuelven a descargar y verificar si hacen falta). Devuelve los bytes liberados.
#[tauri::command]
pub async fn clear_installer_cache(app: AppHandle) -> Result<u64, String> {
    let dir = installers_cache(&app).ok_or("No se pudo ubicar la carpeta de caché")?;
    tauri::async_runtime::spawn_blocking(move || {
        let before = dir_size(&dir);
        if dir.exists() {
            std::fs::remove_dir_all(&dir).map_err(|_| "No se pudo vaciar la caché (¿hay una instalación en curso?)".to_string())?;
        }
        Ok(before)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(target_os = "windows")]
fn open_dir(p: &Path) -> Result<(), String> {
    std::process::Command::new("explorer.exe").arg(p).spawn().map(|_| ()).map_err(|e| format!("No se pudo abrir la carpeta: {e}"))
}
#[cfg(target_os = "macos")]
fn open_dir(p: &Path) -> Result<(), String> {
    std::process::Command::new("open").arg(p).spawn().map(|_| ()).map_err(|e| format!("No se pudo abrir la carpeta: {e}"))
}
#[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
fn open_dir(p: &Path) -> Result<(), String> {
    std::process::Command::new("xdg-open").arg(p).spawn().map(|_| ()).map_err(|e| format!("No se pudo abrir la carpeta: {e}"))
}

/// Abre una carpeta de una lista cerrada («suite» o «logs»): la interfaz nunca manda una ruta.
#[tauri::command]
pub fn open_folder(app: AppHandle, which: String) -> Result<(), String> {
    let dir = match which.as_str() {
        "suite" => suite_dir(),
        "logs" => app.path().app_log_dir().map_err(|_| "No se pudo ubicar la carpeta de registros".to_string())?,
        _ => return Err("Carpeta desconocida".to_string()),
    };
    let _ = std::fs::create_dir_all(&dir);
    open_dir(&dir)
}

// ───────────────────────── Diagnóstico ─────────────────────────

/// Sustituye la carpeta personal por `~` para poder compartir el informe sin exponer el nombre de usuario.
pub fn redact(path: &str, home: Option<&str>) -> String {
    match home.filter(|h| !h.is_empty()) {
        Some(h) if path.to_ascii_lowercase().starts_with(&h.to_ascii_lowercase()) => format!("~{}", &path[h.len()..]),
        _ => path.to_string(),
    }
}

fn home() -> Option<String> {
    std::env::var("USERPROFILE").or_else(|_| std::env::var("HOME")).ok()
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Diagnostics {
    pub version: String,
    pub os: String,
    pub arch: String,
    pub portable: bool,
    pub exe_path: String,
    pub suite_dir: String,
    pub deep_link: String,
    pub gateway_port: Option<u16>,
    pub engine_installed: bool,
    pub models_installed: usize,
    pub providers_with_key: usize,
    pub mcp_servers: usize,
    pub queue_pending: usize,
    pub recent_files: usize,
    pub installer_cache_bytes: u64,
    pub report: String,
}

pub fn render_report(d: &Diagnostics) -> String {
    let yn = |b: bool| if b { "sí" } else { "no" };
    format!(
        "Looma One {} · {} {}\nPortable: {}\nEjecutable: {}\nDatos de la suite: {}\nEnlaces looma://: {}\nGateway de IA: {}\nMotor local instalado: {} · modelos: {}\nProveedores con clave: {} · servidores MCP: {}\nCola sin conexión: {} · documentos recientes: {}\nCaché de instaladores: {} bytes\n",
        d.version,
        d.os,
        d.arch,
        yn(d.portable),
        d.exe_path,
        d.suite_dir,
        d.deep_link,
        d.gateway_port.map(|p| format!("activo en el puerto {p}")).unwrap_or_else(|| "no disponible".into()),
        yn(d.engine_installed),
        d.models_installed,
        d.providers_with_key,
        d.mcp_servers,
        d.queue_pending,
        d.recent_files,
        d.installer_cache_bytes,
    )
}

#[tauri::command]
pub async fn diagnostics(app: AppHandle) -> Result<Diagnostics, String> {
    let state = deep_link_status(app.clone()).state;
    let version = app.package_info().version.to_string();
    let cache = installers_cache(&app);
    tauri::async_runtime::spawn_blocking(move || {
        let h = home();
        let model_count = std::fs::read_dir(models_dir()).map(|rd| rd.flatten().filter(|e| e.path().extension().is_some_and(|x| x == "gguf")).count()).unwrap_or(0);
        let mut d = Diagnostics {
            version,
            os: std::env::consts::OS.to_string(),
            arch: std::env::consts::ARCH.to_string(),
            portable: is_portable(),
            exe_path: redact(&std::env::current_exe().map(|p| p.to_string_lossy().to_string()).unwrap_or_default(), h.as_deref()),
            suite_dir: redact(&suite_dir().to_string_lossy(), h.as_deref()),
            deep_link: state,
            gateway_port: crate::commands::gateway::port(),
            engine_installed: runtime_dir().join(if cfg!(windows) { "llama-server.exe" } else { "llama-server" }).exists(),
            models_installed: model_count,
            providers_with_key: crate::commands::cloud::get().map(|c| c.list().iter().filter(|p| p.has_key).count()).unwrap_or(0),
            mcp_servers: crate::commands::mcp_registry::get().map(|r| r.list().len()).unwrap_or(0),
            queue_pending: crate::commands::queue::list_len(),
            recent_files: crate::commands::files::recent_len(),
            installer_cache_bytes: cache.map(|c| dir_size(&c)).unwrap_or(0),
            report: String::new(),
        };
        d.report = render_report(&d);
        Ok(d)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redacts_the_home_folder() {
        assert_eq!(redact(r"C:\Users\ana\AppData\Roaming\LoomaSuite", Some(r"C:\Users\ana")), r"~\AppData\Roaming\LoomaSuite");
        assert_eq!(redact(r"c:\users\ANA\x", Some(r"C:\Users\ana")), r"~\x");
        assert_eq!(redact("/opt/looma", Some("/home/ana")), "/opt/looma");
        assert_eq!(redact("/home/ana/x", None), "/home/ana/x");
        assert_eq!(redact("/home/ana/x", Some("")), "/home/ana/x");
    }

    #[test]
    fn the_report_has_no_secrets_and_is_readable() {
        let d = Diagnostics {
            version: "0.1.0".into(), os: "windows".into(), arch: "x86_64".into(), portable: true, exe_path: "~\\looma-one.exe".into(), suite_dir: "~\\LoomaSuite".into(),
            deep_link: "registered".into(), gateway_port: Some(11430), engine_installed: true, models_installed: 2, providers_with_key: 1, mcp_servers: 3, queue_pending: 0, recent_files: 4, installer_cache_bytes: 10, report: String::new(),
        };
        let r = render_report(&d);
        assert!(r.contains("Looma One 0.1.0") && r.contains("puerto 11430") && r.contains("Proveedores con clave: 1"));
        assert!(!r.to_lowercase().contains("token") && !r.contains("sk-"));
    }
}
