pub mod account;
pub mod ai_sync;
pub mod backup;
pub mod category;
pub mod clipboard;
pub mod commands;
pub mod crypto;
pub mod db;
pub mod error;
pub mod launcher;
pub mod settings;
pub mod tray;
pub mod vault;

use tauri::{Manager, RunEvent, WindowEvent};
use tracing_appender::rolling;
use tracing_subscriber::{fmt, prelude::*, EnvFilter};

use crate::clipboard::ClipboardManager;
use crate::settings::SettingsManager;
use crate::tray::{setup_tray, show_main_window};
use crate::vault::VaultManager;

fn init_logging() {
    if let Ok(data_dir) = VaultManager::default_data_dir() {
        let log_dir = data_dir.join("logs");
        let _ = std::fs::create_dir_all(&log_dir);
        let file_appender = rolling::daily(log_dir, "account-manager.log");
        let (non_blocking, guard) = tracing_appender::non_blocking(file_appender);

        std::mem::forget(guard);

        let filter = EnvFilter::try_from_default_env()
            .unwrap_or_else(|_| EnvFilter::new("info"));

        tracing_subscriber::registry()
            .with(filter)
            .with(fmt::layer().with_writer(non_blocking).with_ansi(false))
            .init();
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    init_logging();

    let vault_manager = VaultManager::new().expect("Failed to initialize VaultManager");
    let clipboard_manager = ClipboardManager::new();
    let settings_manager = SettingsManager::new().expect("Failed to initialize SettingsManager");

    let app = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            show_main_window(app);
        }))
        .plugin(tauri_plugin_dialog::init())
        .manage(vault_manager)
        .manage(clipboard_manager)
        .manage(settings_manager)
        .setup(|app| {
            setup_tray(app.handle())?;
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                let settings = window.state::<SettingsManager>();
                let close_to_tray = settings.get().map(|s| s.close_to_tray).unwrap_or(true);
                if close_to_tray {
                    api.prevent_close();
                    let _ = window.hide();
                } else {
                    let clipboard = window.state::<ClipboardManager>();
                    let _ = clipboard.clear_if_matches();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::vault::vault_status,
            commands::vault::vault_create,
            commands::vault::vault_unlock,
            commands::vault::vault_lock,
            commands::vault::vault_change_password,
            commands::category::category_list,
            commands::category::category_save,
            commands::category::category_delete,
            commands::account::account_list,
            commands::account::account_get,
            commands::account::account_save,
            commands::account::account_delete,
            commands::account::account_restore,
            commands::account::account_reveal_password,
            commands::account::account_open_url,
            commands::account::account_launch_app,
            commands::account::account_copy_username,
            commands::account::account_copy_password,
            commands::system::clipboard_status,
            commands::system::clipboard_clear_now,
            commands::system::settings_get,
            commands::system::settings_save,
            commands::system::vault_info,
            commands::system::vault_open_folder,
            commands::system::vault_migrate_path,
            commands::system::backup_export_db,
            commands::system::backup_export_ambackup,
            commands::system::backup_import_ambackup,
            commands::ai::ai_config_get,
            commands::ai::ai_config_save,
            commands::ai::ai_sync_account,
            commands::ai::ai_sync_all,
            commands::ai::ai_snapshot_history,
            commands::ai::ai_overview,
        ])
        .build(tauri::generate_context!())
        .expect("error while building tauri application");

    app.run(|app_handle, event| {
        if let RunEvent::Exit = event {
            let clipboard = app_handle.state::<ClipboardManager>();
            let _ = clipboard.clear_if_matches();
        }
    });
}
