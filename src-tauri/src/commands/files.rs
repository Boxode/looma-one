//! Documentos recientes de toda la suite.
//!
//! Cada app escribe SU lista en `LoomaSuite/recent/<app-id>.json` (un único escritor por archivo, sin carreras) y Looma
//! One las junta. Esos archivos no son de confianza: se limita su tamaño, solo se aceptan rutas absolutas con una
//! extensión propia de esa app y NUNCA se actúa sobre una ruta que no esté en la lista leída (abrir/mostrar reciben
//! la ruta solo para identificar la entrada).
//!
//! Formato: `{ "version": 1, "items": [{ "path": "C:\\…\\a.docx", "title": "a", "updatedMs": 1700000000000 }] }`

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

use crate::commands::deep_link::SUITE_APP_IDS;
use crate::commands::paths::suite_dir;

const MAX_FILE_BYTES: u64 = 256 * 1024;
const MAX_ITEMS_PER_APP: usize = 50;
const MAX_TOTAL: usize = 100;

/// Extensiones de documento que reconoce cada app.
pub fn extensions_for(app_id: &str) -> &'static [&'static str] {
    match app_id {
        "looma-docs" => &["docx", "looma", "txt"],
        "looma-sheets" => &["xlsx", "csv", "looma"],
        "looma-slides" => &["pptx", "ppsx", "potx", "pptm", "ppsm", "potm", "ppt", "pps", "looma"],
        "looma-pdf" => &["pdf"],
        _ => &[],
    }
}

#[derive(Deserialize)]
struct FileIn {
    #[serde(default)]
    items: Vec<ItemIn>,
}
#[derive(Deserialize)]
struct ItemIn {
    path: String,
    #[serde(default)]
    title: String,
    #[serde(default, rename = "updatedMs")]
    updated_ms: u64,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RecentFile {
    pub app_id: String,
    pub path: String,
    pub title: String,
    pub updated_ms: u64,
    /// El archivo sigue en su sitio (puede haberse movido o borrado).
    pub exists: bool,
    pub size_bytes: Option<u64>,
}

/// Ruta aceptable: absoluta, sin `..`, sin caracteres de control y con extensión de la app.
pub fn path_ok(app_id: &str, raw: &str) -> bool {
    if raw.is_empty() || raw.len() > 1024 || raw.chars().any(|c| c.is_control()) || raw.starts_with('-') {
        return false;
    }
    let p = Path::new(raw);
    if !p.is_absolute() || p.components().any(|c| matches!(c, std::path::Component::ParentDir)) {
        return false;
    }
    p.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase()).is_some_and(|e| extensions_for(app_id).contains(&e.as_str()))
}

fn clean_title(title: &str, path: &str) -> String {
    let t: String = title.chars().filter(|c| !c.is_control()).take(120).collect();
    let t = t.trim();
    if !t.is_empty() {
        return t.to_string();
    }
    Path::new(path).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()
}

/// Lee la lista de una app. Sin comprobar el disco (eso lo hace `read_all`).
pub fn parse_app_file(app_id: &str, raw: &str) -> Vec<RecentFile> {
    let Ok(f) = serde_json::from_str::<FileIn>(raw) else { return Vec::new() };
    f.items
        .into_iter()
        .filter(|i| path_ok(app_id, &i.path))
        .take(MAX_ITEMS_PER_APP)
        .map(|i| RecentFile { app_id: app_id.to_string(), title: clean_title(&i.title, &i.path), path: i.path, updated_ms: i.updated_ms, exists: true, size_bytes: None })
        .collect()
}

/// Junta las listas de todas las apps (más recientes primero) y comprueba qué archivos siguen existiendo.
pub fn read_all(dir: &Path) -> Vec<RecentFile> {
    let mut all: Vec<RecentFile> = Vec::new();
    for app in SUITE_APP_IDS {
        let p = dir.join(format!("{app}.json"));
        let Ok(md) = std::fs::metadata(&p) else { continue };
        if !md.is_file() || md.len() > MAX_FILE_BYTES {
            continue;
        }
        if let Ok(raw) = std::fs::read_to_string(&p) {
            all.extend(parse_app_file(app, &raw));
        }
    }
    all.sort_by_key(|f| std::cmp::Reverse(f.updated_ms));
    all.truncate(MAX_TOTAL);
    for f in &mut all {
        match std::fs::metadata(&f.path) {
            Ok(m) if m.is_file() => f.size_bytes = Some(m.len()),
            _ => f.exists = false,
        }
    }
    all
}

fn recent_dir() -> PathBuf {
    suite_dir().join("recent")
}

/// Busca la entrada en lo que hay AHORA en las listas: lo que llega de la interfaz solo la identifica.
fn find_entry(dir: &Path, app_id: &str, path: &str) -> Result<RecentFile, String> {
    read_all(dir).into_iter().find(|f| f.app_id == app_id && f.path == path).ok_or_else(|| "Ese documento ya no está en la lista de recientes.".to_string())
}

pub fn recent_len() -> usize {
    read_all(&recent_dir()).len()
}

#[tauri::command]
pub async fn files_recent() -> Result<Vec<RecentFile>, String> {
    tauri::async_runtime::spawn_blocking(|| read_all(&recent_dir())).await.map_err(|e| e.to_string())
}

/// Abre el documento con la app que lo creó (la lanza con la ruta como argumento).
#[tauri::command]
pub async fn files_open(app_id: String, path: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let f = find_entry(&recent_dir(), &app_id, &path)?;
        if !f.exists {
            return Err("El archivo ya no está en su ubicación.".to_string());
        }
        let product = crate::commands::installed::SUITE_PRODUCTS.iter().find(|(id, _)| *id == app_id).map(|(_, p)| *p).ok_or("App desconocida")?;
        crate::commands::launch::launch_with_file(product, Path::new(&f.path))
    })
    .await
    .map_err(|_| "No se pudo abrir el documento".to_string())?
}

/// Muestra el archivo en el explorador del sistema.
#[tauri::command]
pub async fn files_reveal(app_id: String, path: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let f = find_entry(&recent_dir(), &app_id, &path)?;
        if !f.exists {
            return Err("El archivo ya no está en su ubicación.".to_string());
        }
        reveal(Path::new(&f.path))
    })
    .await
    .map_err(|_| "No se pudo mostrar el archivo".to_string())?
}

#[cfg(target_os = "windows")]
fn reveal(p: &Path) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    // `explorer /select,<ruta>` como UN solo argumento (sin pasar por cmd).
    std::process::Command::new("explorer.exe").raw_arg(format!("/select,\"{}\"", p.display())).spawn().map(|_| ()).map_err(|e| format!("No se pudo abrir el explorador: {e}"))
}

#[cfg(target_os = "macos")]
fn reveal(p: &Path) -> Result<(), String> {
    std::process::Command::new("open").arg("-R").arg(p).spawn().map(|_| ()).map_err(|e| format!("No se pudo abrir Finder: {e}"))
}

#[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
fn reveal(p: &Path) -> Result<(), String> {
    let dir = p.parent().ok_or("Ruta no válida")?;
    std::process::Command::new("xdg-open").arg(dir).spawn().map(|_| ()).map_err(|e| format!("No se pudo abrir el explorador: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("looma-files-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn abs(name: &str) -> String {
        std::env::temp_dir().join(name).to_string_lossy().replace('\\', "\\\\")
    }

    #[test]
    fn only_absolute_paths_with_the_apps_extensions_are_accepted() {
        let ok = std::env::temp_dir().join("a.docx");
        assert!(path_ok("looma-docs", &ok.to_string_lossy()));
        assert!(path_ok("looma-pdf", &std::env::temp_dir().join("A.PDF").to_string_lossy()));
        assert!(!path_ok("looma-pdf", &ok.to_string_lossy()), "extensión de otra app");
        for bad in ["", "relativo/a.docx", "a.docx", "-flag.docx", "..\\a.docx", "x\u{7}y.docx"] {
            assert!(!path_ok("looma-docs", bad), "{bad:?}");
        }
        assert!(path_ok("looma-slides", &std::env::temp_dir().join("a.ppsx").to_string_lossy()));
        let escape = std::env::temp_dir().join("..").join("a.docx");
        assert!(!path_ok("looma-docs", &escape.to_string_lossy()));
        assert!(!path_ok("looma-docs", &std::env::temp_dir().join("a.exe").to_string_lossy()));
        assert!(!path_ok("../x", &ok.to_string_lossy()));
    }

    #[test]
    fn parses_defensively() {
        let raw = format!(r#"{{"version":1,"items":[{{"path":"{p}","title":"  Informe\u0007  ","updatedMs":5}},{{"path":"relativa.docx"}},{{"path":"{q}"}}]}}"#, p = abs("i.docx"), q = abs("virus.exe"));
        let v = parse_app_file("looma-docs", &raw);
        assert_eq!(v.len(), 1);
        assert_eq!((v[0].title.as_str(), v[0].updated_ms), ("Informe", 5));
        assert!(parse_app_file("looma-docs", "no json").is_empty() && parse_app_file("looma-docs", "{}").is_empty());
        let untitled = format!(r#"{{"items":[{{"path":"{}"}}]}}"#, abs("sin-titulo.docx"));
        assert_eq!(parse_app_file("looma-docs", &untitled)[0].title, "sin-titulo.docx");
    }

    #[test]
    fn merges_apps_sorted_and_marks_missing_files() {
        let d = tmp("merge");
        let real = d.join("real.docx");
        std::fs::write(&real, b"hola").unwrap();
        let slide = d.join("deck.pptx");
        std::fs::write(&slide, b"x").unwrap();
        let esc = |p: &Path| p.to_string_lossy().replace('\\', "\\\\");
        std::fs::write(d.join("looma-docs.json"), format!(r#"{{"items":[{{"path":"{}","title":"Real","updatedMs":10}},{{"path":"{}","title":"Borrado","updatedMs":30}}]}}"#, esc(&real), esc(&d.join("borrado.docx")))).unwrap();
        std::fs::write(d.join("looma-slides.json"), format!(r#"{{"items":[{{"path":"{}","title":"Deck","updatedMs":20}}]}}"#, esc(&slide))).unwrap();
        // Archivos que no deben leerse: app desconocida, demasiado grande.
        std::fs::write(d.join("evil.json"), "{}").unwrap();
        std::fs::write(d.join("looma-pdf.json"), "x".repeat(300 * 1024)).unwrap();
        let all = read_all(&d);
        assert_eq!(all.iter().map(|f| f.title.as_str()).collect::<Vec<_>>(), ["Borrado", "Deck", "Real"]);
        assert!(!all[0].exists && all[0].size_bytes.is_none());
        assert!(all[1].exists && all[2].size_bytes == Some(4));
        assert_eq!(all[1].app_id, "looma-slides");
        // Solo se actúa sobre entradas que están en la lista.
        assert!(find_entry(&d, "looma-docs", &real.to_string_lossy()).is_ok());
        assert!(find_entry(&d, "looma-docs", &slide.to_string_lossy()).is_err(), "otra app");
        assert!(find_entry(&d, "looma-docs", "C:\\Windows\\System32\\cmd.exe").is_err());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn lists_are_capped() {
        let items: Vec<String> = (0..80).map(|i| format!(r#"{{"path":"{}","updatedMs":{i}}}"#, abs(&format!("f{i}.docx")))).collect();
        let raw = format!(r#"{{"items":[{}]}}"#, items.join(","));
        assert_eq!(parse_app_file("looma-docs", &raw).len(), MAX_ITEMS_PER_APP);
    }
}
