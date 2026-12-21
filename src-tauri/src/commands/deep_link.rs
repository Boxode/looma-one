//! Protocolo `looma://`: Looma One es el destino de los enlaces que lanzan las apps de la suite.
//!
//! Contrato con las apps (ver `looma-docs/src-tauri/src/commands/looma_one.rs`):
//!   - `looma://open`                → abrir/mostrar Looma One.
//!   - `looma://install/<app-id>`    → ir a instalar/actualizar esa app (id de una lista CERRADA).
//!
//! Nada que no coincida EXACTAMENTE con esas formas se interpreta: ni mayúsculas, ni barras finales,
//! ni parámetros, ni rutas relativas. Un enlace es solo una *petición* a la interfaz: nunca instala nada
//! por sí mismo (la persona confirma en la ventana).

use serde::Serialize;
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager, State};

/// Apps de la suite que Looma One puede instalar (los mismos `id` del catálogo de la web).
pub const SUITE_APP_IDS: [&str; 4] = ["looma-docs", "looma-sheets", "looma-slides", "looma-pdf"];

/// Evento que recibe la interfaz cuando llega un enlace.
pub const DEEP_LINK_EVENT: &str = "looma-deep-link";

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "action", rename_all = "camelCase")]
pub enum DeepLink {
    Open,
    #[serde(rename_all = "camelCase")]
    Install { app_id: String },
}

/// Interpreta un enlace; `None` si no es una de las formas permitidas.
pub fn parse_deep_link(link: &str) -> Option<DeepLink> {
    if link == "looma://open" {
        return Some(DeepLink::Open);
    }
    let id = link.strip_prefix("looma://install/")?;
    SUITE_APP_IDS.contains(&id).then(|| DeepLink::Install { app_id: id.to_string() })
}

/// Último enlace recibido que la interfaz aún no ha tomado (arranque en frío: la ventana puede no estar escuchando todavía).
#[derive(Default)]
pub struct PendingDeepLink(Mutex<Option<DeepLink>>);

/// Procesa un enlace crudo: lo valida, lo guarda como pendiente, avisa a la interfaz y trae la ventana al frente.
pub fn handle_raw_link(app: &AppHandle, raw: &str) {
    let Some(link) = parse_deep_link(raw) else {
        log::warn!("Enlace looma:// descartado (no permitido)");
        return;
    };
    if let Ok(mut slot) = app.state::<PendingDeepLink>().0.lock() {
        *slot = Some(link.clone());
    }
    let _ = app.emit(DEEP_LINK_EVENT, &link);
    focus_main_window(app);
}

pub fn focus_main_window(app: &AppHandle) {
    // Si estaba en segundo plano (ventana oculta, icono en la bandeja), vuelve a mostrarse.
    super::background::leave(app);
}

/// La interfaz llama a esto al arrancar para recoger un enlace que llegó antes de que escuchara.
#[tauri::command]
pub fn take_pending_deep_link(state: State<'_, PendingDeepLink>) -> Option<DeepLink> {
    state.0.lock().ok().and_then(|mut s| s.take())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_open_and_known_installs() {
        assert_eq!(parse_deep_link("looma://open"), Some(DeepLink::Open));
        for id in SUITE_APP_IDS {
            assert_eq!(parse_deep_link(&format!("looma://install/{id}")), Some(DeepLink::Install { app_id: id.to_string() }));
        }
    }

    #[test]
    fn rejects_everything_else() {
        for bad in [
            "",
            "looma://",
            "looma://open/",
            "looma://open?x=1",
            "looma://open#x",
            "looma://install",
            "looma://install/",
            "looma://install/looma-docs/",
            "looma://install/looma-docs?x=1",
            "looma://install/looma-unknown",
            "looma://install/../looma-docs",
            "looma://install/LOOMA-DOCS",
            "LOOMA://open",
            "looma:open",
            "http://getlooma.one",
            "file:///C:/Windows/System32/calc.exe",
            "ms-msdt:/x",
            "looma://open & calc",
            " looma://open",
            "looma://open ",
            "looma://install/looma-docs%00",
        ] {
            assert_eq!(parse_deep_link(bad), None, "debería rechazar {bad:?}");
        }
    }

    #[test]
    fn serializes_for_the_frontend() {
        assert_eq!(serde_json::to_string(&DeepLink::Open).unwrap(), r#"{"action":"open"}"#);
        assert_eq!(
            serde_json::to_string(&DeepLink::Install { app_id: "looma-docs".into() }).unwrap(),
            r#"{"action":"install","appId":"looma-docs"}"#
        );
    }

    /// Los enlaces que publica el catálogo de la web (copia en tests/fixtures/apps.json) deben ser exactamente los que Looma One entiende.
    #[test]
    fn every_catalog_deep_link_is_understood() {
        let catalog: serde_json::Value = serde_json::from_str(include_str!("../../../tests/fixtures/apps.json")).unwrap();
        assert_eq!(parse_deep_link(catalog["launcher"]["deepLink"].as_str().unwrap()), Some(DeepLink::Open));
        let apps = catalog["apps"].as_array().unwrap();
        assert_eq!(apps.len(), SUITE_APP_IDS.len());
        for app in apps {
            let id = app["id"].as_str().unwrap();
            assert_eq!(parse_deep_link(app["deepLink"].as_str().unwrap()), Some(DeepLink::Install { app_id: id.to_string() }), "{id}");
        }
    }

    /// Looma Docs (v0.1.0) solo abre estos dos enlaces; Looma One debe entender ambos (ver looma-docs/src-tauri/src/commands/looma_one.rs).
    #[test]
    fn compatible_with_looma_docs_allowed_links() {
        assert_eq!(parse_deep_link("looma://open"), Some(DeepLink::Open));
        assert_eq!(parse_deep_link("looma://install/looma-docs"), Some(DeepLink::Install { app_id: "looma-docs".into() }));
    }

    #[test]
    fn suite_ids_match_the_catalog_naming() {
        for id in SUITE_APP_IDS {
            assert!(id.starts_with("looma-") && id.chars().all(|c| c.is_ascii_lowercase() || c == '-'));
        }
    }
}
