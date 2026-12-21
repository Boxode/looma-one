//! Información básica de la aplicación y del sistema (solo lectura).

use serde::Serialize;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    pub version: String,
    /// «windows», «macos» o «linux».
    pub os: String,
    /// «x86_64», «aarch64», etc.
    pub arch: String,
}

pub fn build_app_info(version: &str) -> AppInfo {
    AppInfo { version: version.to_string(), os: std::env::consts::OS.to_string(), arch: std::env::consts::ARCH.to_string() }
}

#[tauri::command]
pub fn app_info(app: tauri::AppHandle) -> AppInfo {
    build_app_info(&app.package_info().version.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app_info_reports_version_and_platform() {
        let info = build_app_info("1.2.3");
        assert_eq!(info.version, "1.2.3");
        assert!(["windows", "macos", "linux"].contains(&info.os.as_str()));
        assert!(!info.arch.is_empty());
    }
}
