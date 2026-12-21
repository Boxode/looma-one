//! Segundo plano: si hay un modelo de IA encendido, cerrar la ventana NO cierra Looma One.
//!
//! - Con modelo activo: la ventana se oculta, aparece un icono en la bandeja del sistema y se muestra una
//!   notificación del sistema (Windows, macOS y Linux) que lo explica.
//! - Sin modelo activo: la app se cierra del todo, como siempre.
//! - En segundo plano, cuando el motor se apaga solo por inactividad (o desde la bandeja), Looma One se cierra.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, Window, WindowEvent};
use tauri_plugin_notification::NotificationExt;

use super::gateway::IDLE_LIMIT;
use super::local_ai::LocalAiState;

const TRAY_ID: &str = "looma-one-background";
static IN_BACKGROUND: AtomicBool = AtomicBool::new(false);

#[derive(Debug, PartialEq, Eq)]
pub enum CloseAction {
    Exit,
    KeepRunning,
}

/// Cerrar la ventana: sólo se queda en segundo plano si hay un modelo activo.
pub fn close_action(engine_active: bool) -> CloseAction {
    if engine_active {
        CloseAction::KeepRunning
    } else {
        CloseAction::Exit
    }
}

/// En segundo plano, la app sobra en cuanto ya no hay modelo activo.
pub fn should_quit(in_background: bool, engine_active: bool) -> bool {
    in_background && !engine_active
}

pub fn idle_minutes() -> u64 {
    IDLE_LIMIT.as_secs() / 60
}

pub fn background_notice(minutes: u64) -> (String, String) {
    (
        "Looma One sigue activo en segundo plano".to_string(),
        format!(
            "Hay un modelo de IA encendido para tus apps de Looma. Seguirá disponible mientras las uses y se apagará solo tras {minutes} min sin uso; entonces Looma One se cerrará. Para abrirlo o detenerlo ahora, usa su icono en la bandeja del sistema."
        ),
    )
}

pub fn closed_notice(minutes: u64) -> (String, String) {
    ("Looma One se cerró".to_string(), format!("El modelo de IA se apagó tras {minutes} min sin uso."))
}

fn engine_active(app: &AppHandle) -> bool {
    app.try_state::<LocalAiState>().is_some_and(|s| s.running_port().is_some())
}

fn notify(app: &AppHandle, (title, body): (String, String)) {
    let n = app.notification();
    // macOS pide permiso la primera vez; si se rechaza, el icono de la bandeja sigue avisando.
    if !matches!(n.permission_state(), Ok(tauri_plugin_notification::PermissionState::Granted)) {
        let _ = n.request_permission();
    }
    if let Err(e) = n.builder().title(title).body(body).show() {
        log::warn!("No se pudo mostrar la notificación: {e}");
    }
}

/// Se engancha a `Builder::on_window_event`.
pub fn on_window_event(window: &Window, event: &WindowEvent) {
    if window.label() != "main" {
        return;
    }
    if let WindowEvent::CloseRequested { api, .. } = event {
        let app = window.app_handle();
        if close_action(engine_active(app)) == CloseAction::KeepRunning {
            api.prevent_close();
            enter(app);
        }
    }
}

fn ensure_tray(app: &AppHandle) -> Result<(), String> {
    if let Some(t) = app.tray_by_id(TRAY_ID) {
        return t.set_visible(true).map_err(|e| e.to_string());
    }
    let open = MenuItem::with_id(app, "open", "Abrir Looma One", true, None::<&str>).map_err(|e| e.to_string())?;
    let quit = MenuItem::with_id(app, "quit", "Detener la IA y salir", true, None::<&str>).map_err(|e| e.to_string())?;
    let menu = Menu::with_items(app, &[&open, &quit]).map_err(|e| e.to_string())?;
    let mut b = TrayIconBuilder::with_id(TRAY_ID)
        .tooltip("Looma One · IA activa en segundo plano")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "open" => leave(app),
            // `RunEvent::Exit` apaga el motor y el gateway.
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                leave(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        b = b.icon(icon.clone());
    }
    b.build(app).map(|_| ()).map_err(|e| e.to_string())
}

fn enter(app: &AppHandle) {
    if let Err(e) = ensure_tray(app) {
        // Sin icono el usuario no podría volver: mejor no ocultar nada y dejar la ventana visible.
        log::warn!("No se pudo crear el icono de la bandeja ({e}); la ventana sigue visible.");
        return;
    }
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.hide();
    }
    IN_BACKGROUND.store(true, Ordering::SeqCst);
    notify(app, background_notice(idle_minutes()));
}

/// Vuelve a mostrar la ventana y quita el icono de la bandeja.
pub fn leave(app: &AppHandle) {
    IN_BACKGROUND.store(false, Ordering::SeqCst);
    if let Some(t) = app.tray_by_id(TRAY_ID) {
        let _ = t.set_visible(false);
    }
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
}

/// Vigila en segundo plano: cuando el motor se apaga (inactividad), Looma One se cierra y lo avisa.
pub fn start_watcher(app: AppHandle) {
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_secs(10));
        if should_quit(IN_BACKGROUND.load(Ordering::SeqCst), engine_active(&app)) {
            notify(&app, closed_notice(idle_minutes()));
            app.exit(0);
            return;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn closing_keeps_running_only_with_an_active_model() {
        assert_eq!(close_action(true), CloseAction::KeepRunning);
        assert_eq!(close_action(false), CloseAction::Exit);
    }

    #[test]
    fn background_ends_when_the_model_stops() {
        assert!(should_quit(true, false));
        assert!(!should_quit(true, true), "con modelo activo sigue");
        assert!(!should_quit(false, false), "con la ventana visible no se cierra sola");
    }

    #[test]
    fn the_notice_explains_what_is_running_and_when_it_ends() {
        let (t, b) = background_notice(idle_minutes());
        assert!(t.contains("segundo plano"));
        assert!(b.contains("15 min") && b.contains("bandeja"));
        assert!(closed_notice(15).1.contains("15 min"));
    }
}
