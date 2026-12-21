//! Carpeta de datos compartida de la suite (motor de IA, modelos, estado del motor).
//!
//! Es independiente de la carpeta de cada app: así los modelos (varios GB) se descargan una sola vez.

use std::path::{Path, PathBuf};

pub const SUITE_DIR_NAME: &str = "LoomaSuite";

/// Función pura (comprobable): `base` es APPDATA / Application Support / .local/share.
pub fn resolve_suite_dir(base: Option<PathBuf>) -> PathBuf {
    base.unwrap_or_else(|| PathBuf::from(".")).join(SUITE_DIR_NAME)
}

fn platform_base() -> Option<PathBuf> {
    if cfg!(target_os = "windows") {
        return std::env::var_os("APPDATA").map(PathBuf::from);
    }
    let home = std::env::var_os("HOME").map(PathBuf::from)?;
    Some(if cfg!(target_os = "macos") { home.join("Library").join("Application Support") } else { home.join(".local").join("share") })
}

pub fn suite_dir() -> PathBuf {
    let dir = resolve_suite_dir(platform_base());
    let _ = std::fs::create_dir_all(&dir);
    dir
}

fn sub(name: &str) -> PathBuf {
    let dir = suite_dir().join(name);
    let _ = std::fs::create_dir_all(&dir);
    dir
}

/// Carpeta de modelos de Looma Docs (solo lectura desde aquí).
pub fn docs_models_dir() -> PathBuf {
    platform_base().unwrap_or_else(|| PathBuf::from(".")).join("LoomaDocs").join("models")
}

pub fn models_dir() -> PathBuf {
    sub("models")
}
pub fn runtime_dir() -> PathBuf {
    sub("runtime")
}

/// Une un nombre de archivo ya validado a una carpeta, garantizando que no se sale de ella.
pub fn join_inside(dir: &Path, file_name: &str) -> Option<PathBuf> {
    let ok = !file_name.is_empty() && !file_name.contains(['/', '\\', ':']) && file_name != "." && file_name != ".." && !file_name.contains("..");
    ok.then(|| dir.join(file_name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suite_dir_is_separate_from_any_app_dir() {
        let d = resolve_suite_dir(Some(PathBuf::from("C:/Users/a/AppData/Roaming")));
        assert_eq!(d, PathBuf::from("C:/Users/a/AppData/Roaming").join("LoomaSuite"));
        assert!(!d.to_string_lossy().contains("LoomaDocs"));
    }

    #[test]
    fn join_inside_refuses_traversal() {
        let base = Path::new("/x/models");
        assert!(join_inside(base, "a.gguf").is_some());
        for bad in ["", "..", "../a.gguf", "a/b.gguf", "a\\b.gguf", "C:evil.gguf", "a..b"] {
            assert!(join_inside(base, bad).is_none(), "{bad:?}");
        }
    }
}
