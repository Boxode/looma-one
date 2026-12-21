//! Detección (solo lectura) de qué apps de la suite están instaladas y en qué versión.
//!
//! Los nombres que se buscan salen de una tabla fija: la interfaz no puede pedir otros ni pasar texto al sistema.
//! La detección es de mejor esfuerzo: si no se puede saber la versión se devuelve `version: null`.

use serde::Serialize;
use std::collections::BTreeMap;

/// (id del catálogo, nombre de producto con el que Tauri instala la app).
pub const SUITE_PRODUCTS: [(&str, &str); 4] = [
    ("looma-docs", "Looma Docs"),
    ("looma-sheets", "Looma Sheets"),
    ("looma-slides", "Looma Slides"),
    ("looma-pdf", "Looma PDF"),
];

#[derive(Debug, Clone, Serialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub struct InstalledInfo {
    pub installed: bool,
    pub version: Option<String>,
}

/// Extrae el valor de `name` de la salida de `reg query` (líneas «    Nombre    REG_SZ    Valor»).
pub fn parse_reg_value(output: &str, name: &str) -> Option<String> {
    output.lines().find_map(|line| {
        let mut parts = line.split_whitespace();
        (parts.next()? == name).then_some(())?;
        parts.next()?; // tipo (REG_SZ…)
        let value = parts.collect::<Vec<_>>().join(" ");
        (!value.is_empty()).then_some(value)
    })
}

/// Versión (`CFBundleShortVersionString`) de un `Info.plist` en XML.
pub fn parse_plist_version(plist: &str) -> Option<String> {
    let after = plist.split("<key>CFBundleShortVersionString</key>").nth(1)?;
    let start = after.find("<string>")? + "<string>".len();
    let end = after[start..].find("</string>")?;
    let v = after[start..start + end].trim();
    (!v.is_empty() && v.len() <= 40).then(|| v.to_string())
}

/// Nombre del paquete de Linux que genera Tauri (`Looma Docs` → `looma-docs`).
pub fn linux_package_name(product: &str) -> String {
    product.to_lowercase().replace(' ', "-")
}

/// Consulta el registro con `reg query` (sin ventana). Devuelve la salida si la clave existe.
#[cfg(target_os = "windows")]
pub(crate) fn reg(args: &[&str]) -> Option<String> {
    use std::os::windows::process::CommandExt;
    let out = std::process::Command::new("reg").args(args).creation_flags(0x0800_0000).output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

#[cfg(target_os = "windows")]
fn detect(product: &str) -> InstalledInfo {
    const UNINSTALL: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall";
    // El instalador NSIS usa el nombre del producto como clave; cuenta por usuario (HKCU) o por equipo (HKLM).
    for root in ["HKCU", "HKLM"] {
        let key = format!(r"{root}\{UNINSTALL}\{product}");
        if let Some(out) = reg(&["query", &key, "/v", "DisplayVersion"]) {
            return InstalledInfo { installed: true, version: parse_reg_value(&out, "DisplayVersion") };
        }
        let key32 = format!(r"{root}\Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\{product}");
        if let Some(out) = reg(&["query", &key32, "/v", "DisplayVersion"]) {
            return InstalledInfo { installed: true, version: parse_reg_value(&out, "DisplayVersion") };
        }
    }
    InstalledInfo::default()
}

#[cfg(target_os = "macos")]
fn detect(product: &str) -> InstalledInfo {
    let home = std::env::var("HOME").unwrap_or_default();
    for dir in ["/Applications".to_string(), format!("{home}/Applications")] {
        let app = std::path::Path::new(&dir).join(format!("{product}.app"));
        if app.exists() {
            let version = std::fs::read_to_string(app.join("Contents/Info.plist")).ok().and_then(|p| parse_plist_version(&p));
            return InstalledInfo { installed: true, version };
        }
    }
    InstalledInfo::default()
}

#[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
fn detect(product: &str) -> InstalledInfo {
    use std::process::Command;
    let pkg = linux_package_name(product);
    let query = |cmd: &str, args: &[&str]| {
        Command::new(cmd).args(args).output().ok().filter(|o| o.status.success()).map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).filter(|s| !s.is_empty())
    };
    if let Some(v) = query("dpkg-query", &["-W", "-f=${Version}", &pkg]).or_else(|| query("rpm", &["-q", "--qf", "%{VERSION}", &pkg])) {
        let v = v.split(['-', '+', '~']).next().unwrap_or(&v).to_string();
        return InstalledInfo { installed: true, version: Some(v) };
    }
    let home = std::env::var("HOME").unwrap_or_default();
    let desktop = format!("{pkg}.desktop");
    let found = ["/usr/share/applications".to_string(), format!("{home}/.local/share/applications")].iter().any(|d| std::path::Path::new(d).join(&desktop).exists());
    InstalledInfo { installed: found, version: None }
}

#[tauri::command]
pub async fn detect_installed() -> BTreeMap<String, InstalledInfo> {
    tauri::async_runtime::spawn_blocking(|| SUITE_PRODUCTS.iter().map(|(id, product)| ((*id).to_string(), detect(product))).collect())
        .await
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_reg_query_output() {
        let out = "\r\nHKEY_CURRENT_USER\\Software\\...\\Looma Docs\r\n    DisplayVersion    REG_SZ    0.1.0\r\n\r\n";
        assert_eq!(parse_reg_value(out, "DisplayVersion"), Some("0.1.0".into()));
        assert_eq!(parse_reg_value(out, "Publisher"), None);
        assert_eq!(parse_reg_value("    DisplayVersion    REG_SZ    ", "DisplayVersion"), None);
    }

    #[test]
    fn parses_plist_version() {
        let plist = "<dict><key>CFBundleName</key><string>Looma Docs</string>\n<key>CFBundleShortVersionString</key>\n\t<string>0.2.1</string></dict>";
        assert_eq!(parse_plist_version(plist), Some("0.2.1".into()));
        assert_eq!(parse_plist_version("<dict></dict>"), None);
        assert_eq!(parse_plist_version("<key>CFBundleShortVersionString</key><string></string>"), None);
    }

    #[test]
    fn linux_names_follow_tauri() {
        assert_eq!(linux_package_name("Looma Docs"), "looma-docs");
        assert_eq!(linux_package_name("Looma PDF"), "looma-pdf");
    }

    #[test]
    fn product_table_matches_the_suite_ids() {
        let ids: Vec<_> = SUITE_PRODUCTS.iter().map(|(id, _)| *id).collect();
        assert_eq!(ids, crate::commands::deep_link::SUITE_APP_IDS);
    }

    #[test]
    fn detection_never_panics_and_reports_every_app() {
        let rt = tauri::async_runtime::block_on(detect_installed());
        assert_eq!(rt.len(), 4);
    }
}
