pub mod commands;

use commands::*;
use tauri::Manager;
use tauri_plugin_deep_link::DeepLinkExt;

pub fn run() {
    // Modo portable: el perfil del WebView va junto al programa (debe fijarse antes de crear la ventana).
    settings::configure_portable_webview();
    tauri::Builder::default()
        // Debe ir primero: si ya hay una instancia, el enlace `looma://` (que llega en argv) se reenvía a ella.
        .plugin(tauri_plugin_single_instance::init(|app, _argv, _cwd| {
            deep_link::focus_main_window(app);
        }))
        .plugin(tauri_plugin_deep_link::init())
        .plugin(tauri_plugin_notification::init())
        .on_window_event(background::on_window_event)
        .plugin(tauri_plugin_log::Builder::new().build())
        .manage(PendingDeepLink::default())
        .manage(InstallState::default())
        .manage(LocalAiState::default())
        .setup(|app| {
            // Gateway local de IA para las apps de la suite (tokens por app; enciende el motor bajo demanda).
            gateway::start(app.state::<LocalAiState>().inner().clone());
            // Si la ventana se cierra con un modelo activo, la app queda en segundo plano y esto la cierra cuando el modelo se apaga.
            background::start_watcher(app.handle().clone());
            // En desarrollo no hay instalador que registre `looma://`: se registra para el ejecutable de depuración.
            // En producción lo registra el instalador (tauri.conf.json → plugins.deep-link).
            #[cfg(all(debug_assertions, any(windows, target_os = "linux")))]
            if let Err(e) = app.deep_link().register_all() {
                log::warn!("No se pudo registrar looma:// en desarrollo: {e}");
            }

            let handle = app.handle().clone();
            app.deep_link().on_open_url(move |event| {
                for url in event.urls() {
                    handle_raw_link(&handle, url.as_str());
                }
            });

            // Arranque en frío: la app se abrió con un enlace en la línea de comandos.
            if let Ok(Some(urls)) = app.deep_link().get_current() {
                for url in urls {
                    handle_raw_link(app.handle(), url.as_str());
                }
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![app_info, take_pending_deep_link, fetch_catalog, detect_installed, install_app, rollback_app, cancel_install, cached_versions, open_looma_web, launch_app, open_external_url, account_oauth_listen, account_oauth_cancel, local_ai_get_status, local_ai_install_and_start, local_ai_stop, local_ai_cancel, local_ai_delete_model, local_ai_test, local_ai_adopt_docs_models, gateway_info, gateway_revoke, gateway_set_cloud, providers_list, provider_save_key, provider_remove_key, provider_update, provider_test, mcp_list, mcp_add, mcp_update, mcp_set_secret, mcp_clear_secret, mcp_remove, mcp_set_app, mcp_test, files_recent, files_open, files_reveal, queue_list, queue_add, queue_remove, queue_fail, queue_retry, self_update, account_publish, deep_link_status, deep_link_register, deep_link_unregister, clear_installer_cache, open_folder, diagnostics])
        .build(tauri::generate_context!())
        .expect("error while building Looma One application")
        .run(|app, event| {
            // El motor de IA es un proceso hijo: se apaga con la app.
            if let tauri::RunEvent::Exit = event {
                local_ai::shutdown(app);
                gateway::shutdown();
            }
        });
}
