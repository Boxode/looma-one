//! Abrir una app de la suite ya instalada.
//!
//! La interfaz solo manda el id (lista cerrada). La ruta del ejecutable se busca en el sistema donde la dejó el
//! instalador de la app, nunca se recibe de fuera. La localización es de mejor esfuerzo: si no se encuentra, se dice.

use super::deep_link::SUITE_APP_IDS;
use super::installed::SUITE_PRODUCTS;
use std::path::{Path, PathBuf};

fn is_uninstaller(file_name: &str) -> bool {
    let n = file_name.to_ascii_lowercase();
    n.starts_with("unins") || n.starts_with("uninstall")
}

fn is_exe(name: &str) -> bool {
    name.to_ascii_lowercase().ends_with(".exe")
}

/// `DisplayIcon` del registro: `"C:\ruta\App.exe"`, `C:\ruta\App.exe,0`… → ruta del .exe.
pub fn exe_from_display_icon(value: &str) -> Option<PathBuf> {
    let mut v = value.trim();
    if let Some(rest) = v.strip_prefix('"') {
        v = rest.split('"').next()?;
    } else if let Some((path, idx)) = v.rsplit_once(',') {
        if !idx.is_empty() && idx.trim_start_matches('-').chars().all(|c| c.is_ascii_digit()) {
            v = path;
        }
    }
    let v = v.trim();
    // El valor viene del registro de Windows: se separa por \ y por /, también al ejecutar los tests en Linux o macOS,
    // donde `Path::file_name` no trata la barra invertida como separador.
    let name = v.rsplit(['\\', '/']).next().filter(|n| !n.is_empty())?;
    (is_exe(name) && !is_uninstaller(name)).then(|| PathBuf::from(v))
}

/// De los archivos de una carpeta de instalación, el ejecutable principal: `<Producto>.exe`, `<producto-con-guiones>.exe`
/// o, si solo hay uno que no sea el desinstalador, ese.
pub fn pick_main_exe(names: &[String], product: &str) -> Option<String> {
    let candidates: Vec<&String> = names.iter().filter(|n| is_exe(n) && !is_uninstaller(n)).collect();
    let exact = format!("{product}.exe").to_ascii_lowercase();
    let kebab = format!("{}.exe", product.to_ascii_lowercase().replace(' ', "-"));
    candidates
        .iter()
        .find(|n| n.to_ascii_lowercase() == exact)
        .or_else(|| candidates.iter().find(|n| n.to_ascii_lowercase() == kebab))
        .or_else(|| (candidates.len() == 1).then(|| &candidates[0]))
        .map(|n| (*n).clone())
}

#[cfg(target_os = "windows")]
fn find_exe_in_dir(dir: &Path, product: &str) -> Option<PathBuf> {
    let names: Vec<String> = std::fs::read_dir(dir).ok()?.flatten().filter(|e| e.path().is_file()).filter_map(|e| e.file_name().into_string().ok()).collect();
    pick_main_exe(&names, product).map(|n| dir.join(n))
}

#[cfg(target_os = "windows")]
fn locate(product: &str) -> Option<PathBuf> {
    use super::installed::{parse_reg_value, reg};
    const UNINSTALL: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall";
    for key in [
        format!(r"HKCU\{UNINSTALL}\{product}"),
        format!(r"HKLM\{UNINSTALL}\{product}"),
        format!(r"HKLM\Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\{product}"),
    ] {
        if let Some(icon) = reg(&["query", &key, "/v", "DisplayIcon"]).and_then(|o| parse_reg_value(&o, "DisplayIcon")).and_then(|v| exe_from_display_icon(&v)) {
            if icon.is_file() {
                return Some(icon);
            }
        }
        if let Some(dir) = reg(&["query", &key, "/v", "InstallLocation"]).and_then(|o| parse_reg_value(&o, "InstallLocation")) {
            if let Some(exe) = find_exe_in_dir(Path::new(dir.trim().trim_matches('"')), product) {
                return Some(exe);
            }
        }
    }
    None
}

#[cfg(target_os = "windows")]
fn spawn(exe: &Path, _product: &str, file: Option<&Path>) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    // DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP: la app sigue abierta aunque se cierre Looma One.
    let mut cmd = std::process::Command::new(exe);
    if let Some(dir) = exe.parent() {
        cmd.current_dir(dir);
    }
    if let Some(f) = file {
        cmd.arg(f);
    }
    cmd.creation_flags(0x0000_0208).spawn().map(|_| ()).map_err(|e| format!("No se pudo abrir la app: {e}"))
}

#[cfg(target_os = "macos")]
fn locate(product: &str) -> Option<PathBuf> {
    let home = std::env::var("HOME").unwrap_or_default();
    ["/Applications".to_string(), format!("{home}/Applications")].iter().map(|d| Path::new(d).join(format!("{product}.app"))).find(|p| p.exists())
}

#[cfg(target_os = "macos")]
fn spawn(app: &Path, _product: &str, file: Option<&Path>) -> Result<(), String> {
    let mut c = std::process::Command::new("open");
    c.arg(app);
    if let Some(f) = file {
        c.arg("--args").arg(f);
    }
    c.spawn().map(|_| ()).map_err(|e| format!("No se pudo abrir la app: {e}"))
}

#[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
fn locate(product: &str) -> Option<PathBuf> {
    let home = std::env::var("HOME").ok()?;
    let p = Path::new(&home).join(".local/share/looma/apps").join(format!("{}.AppImage", product.to_lowercase().replace(' ', "-")));
    p.is_file().then_some(p)
}

#[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
fn spawn(path: &Path, _product: &str, file: Option<&Path>) -> Result<(), String> {
    let mut c = std::process::Command::new(path);
    if let Some(f) = file {
        c.arg(f);
    }
    c.spawn().map(|_| ()).map_err(|e| format!("No se pudo abrir la app: {e}"))
}

pub fn launch(product: &str) -> Result<(), String> {
    let target = locate(product).ok_or_else(|| format!("No se encontró {product} en este equipo. Vuelve a instalarla desde Aplicaciones"))?;
    spawn(&target, product, None)
}

/// Abre la app con un documento como argumento (la ruta ya debe estar validada: absoluta y de la lista de recientes).
pub fn launch_with_file(product: &str, file: &Path) -> Result<(), String> {
    if !file.is_absolute() {
        return Err("Ruta no válida".to_string());
    }
    let target = locate(product).ok_or_else(|| format!("No se encontró {product} en este equipo. Vuelve a instalarla desde Aplicaciones"))?;
    spawn(&target, product, Some(file))
}

#[tauri::command]
pub async fn launch_app(app_id: String) -> Result<(), String> {
    if !SUITE_APP_IDS.contains(&app_id.as_str()) {
        return Err("App desconocida".into());
    }
    let product = SUITE_PRODUCTS.iter().find(|(id, _)| *id == app_id).map(|(_, p)| *p).ok_or("App desconocida")?;
    tauri::async_runtime::spawn_blocking(move || launch(product)).await.map_err(|_| "No se pudo abrir la app".to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn reads_the_exe_from_display_icon() {
        let ok = [
            (r#""C:\Users\a\AppData\Local\Looma Docs\Looma Docs.exe""#, r"C:\Users\a\AppData\Local\Looma Docs\Looma Docs.exe"),
            (r#""C:\x\Looma Docs.exe",0"#, r"C:\x\Looma Docs.exe"),
            (r"C:\x\looma-docs.exe,0", r"C:\x\looma-docs.exe"),
            (r"  C:\x\app.EXE ", r"C:\x\app.EXE"),
        ];
        for (input, want) in ok {
            assert_eq!(exe_from_display_icon(input), Some(PathBuf::from(want)), "{input}");
        }
        for bad in ["", r"C:\x\uninstall.exe", r"C:\x\unins000.exe,0", r"C:\x\readme.txt", r"C:\x\icon.ico,0", "\"\""] {
            assert_eq!(exe_from_display_icon(bad), None, "{bad}");
        }
    }

    #[test]
    fn picks_the_main_executable() {
        assert_eq!(pick_main_exe(&names(&["Looma Docs.exe", "uninstall.exe", "WebView2.exe"]), "Looma Docs").as_deref(), Some("Looma Docs.exe"));
        assert_eq!(pick_main_exe(&names(&["looma-docs.exe", "uninstall.exe"]), "Looma Docs").as_deref(), Some("looma-docs.exe"));
        assert_eq!(pick_main_exe(&names(&["whatever.exe", "uninstall.exe"]), "Looma Docs").as_deref(), Some("whatever.exe"));
        assert_eq!(pick_main_exe(&names(&["a.exe", "b.exe"]), "Looma Docs"), None, "ambiguo: no se adivina");
        assert_eq!(pick_main_exe(&names(&["uninstall.exe", "readme.txt"]), "Looma Docs"), None);
    }

    #[test]
    fn only_known_apps_can_be_launched() {
        let err = tauri::async_runtime::block_on(launch_app("calc.exe".into())).unwrap_err();
        assert!(err.contains("desconocida"));
        assert!(tauri::async_runtime::block_on(launch_app("../looma-docs".into())).is_err());
    }
}
