use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager};

use crate::clipboard::ClipboardManager;
use crate::vault::VaultManager;

const TRAY_ID: &str = "main-tray";

pub fn show_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

pub fn update_tray_tooltip(app: &AppHandle, unlocked: bool) {
    if let Some(tray) = app.tray_by_id(TRAY_ID) {
        let tip = if unlocked {
            "桌面账号管理器（已解锁）"
        } else {
            "桌面账号管理器（已锁定）"
        };
        let _ = tray.set_tooltip(Some(tip));
    }
}

pub fn setup_tray(app: &AppHandle) -> tauri::Result<()> {
    let show_item = MenuItem::with_id(app, "show", "显示主窗口", true, None::<&str>)?;
    let lock_item = MenuItem::with_id(app, "lock", "立即锁定", true, None::<&str>)?;
    let quit_item = MenuItem::with_id(app, "quit", "退出应用", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&show_item, &lock_item, &quit_item])?;

    let mut builder = TrayIconBuilder::with_id(TRAY_ID)
        .menu(&menu)
        .tooltip("桌面账号管理器（已锁定）")
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "show" => {
                show_main_window(app);
            }
            "lock" => {
                let vault = app.state::<VaultManager>();
                let clipboard = app.state::<ClipboardManager>();
                let _ = clipboard.clear_if_matches();
                let _ = vault.lock_vault();
                update_tray_tooltip(app, false);
                let _ = app.emit("vault-locked", ());
            }
            "quit" => {
                let clipboard = app.state::<ClipboardManager>();
                let _ = clipboard.clear_if_matches();
                app.exit(0);
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_main_window(tray.app_handle());
            }
        });

    if let Some(icon) = app.default_window_icon().cloned() {
        builder = builder.icon(icon);
    }

    builder.build(app)?;
    Ok(())
}
