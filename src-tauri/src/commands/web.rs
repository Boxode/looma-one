//! Abrir páginas de la web de Looma en el navegador del sistema. Lista cerrada: la interfaz elige una clave, nunca una URL.

use std::process::Command;

pub fn page_url(page: &str) -> Option<&'static str> {
    match page {
        "desktop" => Some("https://getlooma.one/apps/desktop"),
        "docs" => Some("https://getlooma.one/apps/docs"),
        "account" => Some("https://getlooma.one/account"),
        "signup" => Some("https://getlooma.one/signup"),
        "forgot-password" => Some("https://getlooma.one/forgot-password"),
        _ => None,
    }
}

#[tauri::command]
pub fn open_looma_web(page: String) -> Result<(), String> {
    let url = page_url(&page).ok_or("Página no permitida")?;
    #[cfg(target_os = "windows")]
    let res = {
        use std::os::windows::process::CommandExt;
        Command::new("rundll32.exe").args(["url.dll,FileProtocolHandler", url]).creation_flags(0x0800_0000).spawn()
    };
    #[cfg(target_os = "macos")]
    let res = Command::new("open").arg(url).spawn();
    #[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
    let res = Command::new("xdg-open").arg(url).spawn();
    res.map(|_| ()).map_err(|e| format!("No se pudo abrir el navegador: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_known_pages_open() {
        assert_eq!(page_url("desktop"), Some("https://getlooma.one/apps/desktop"));
        for bad in ["", "https://evil.com", "../x", "DESKTOP", "desktop "] {
            assert_eq!(page_url(bad), None, "{bad}");
        }
        assert!(open_looma_web("https://evil.com".into()).is_err());
    }
}
