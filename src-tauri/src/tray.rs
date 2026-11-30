//! System tray icon: Connect / Disconnect / Show / Quit.
//!
//! The icon itself is declared in `tauri.conf.json` (`app.trayIcon`, id
//! `main`). `create` attaches the menu, the click handler and the menu event
//! handler to it, and stores the two stateful items so the daemon subscription
//! can enable/disable them without rebuilding the menu.

use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager};

use crate::commands;
use crate::state::AppState;

const TRAY_ID: &str = "main";

/// Handles needed to keep the menu in sync with the tunnel state.
pub struct TrayMenu {
    connect: MenuItem<tauri::Wry>,
    disconnect: MenuItem<tauri::Wry>,
}

/// Attach menu and handlers to the tray icon declared in the config.
pub fn create(app: &AppHandle) -> Result<(), String> {
    let connect = MenuItem::with_id(app, "connect", "Connect", true, None::<&str>)
        .map_err(|err| format!("cannot create tray item: {err}"))?;
    let disconnect = MenuItem::with_id(app, "disconnect", "Disconnect", false, None::<&str>)
        .map_err(|err| format!("cannot create tray item: {err}"))?;
    let show = MenuItem::with_id(app, "show", "Show", true, None::<&str>)
        .map_err(|err| format!("cannot create tray item: {err}"))?;
    let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)
        .map_err(|err| format!("cannot create tray item: {err}"))?;
    let menu = Menu::with_items(app, &[&connect, &disconnect, &show, &quit])
        .map_err(|err| format!("cannot create tray menu: {err}"))?;

    let tray = match app.tray_by_id(TRAY_ID) {
        Some(tray) => tray,
        // The config declares the icon; this fallback keeps the tray working if
        // that fails on a platform without an app indicator.
        None => {
            let mut builder = TrayIconBuilder::with_id(TRAY_ID);
            if let Some(icon) = app.default_window_icon() {
                builder = builder.icon(icon.clone());
            }
            builder
                .build(app)
                .map_err(|err| format!("cannot create tray icon: {err}"))?
        }
    };

    tray.set_menu(Some(menu))
        .map_err(|err| format!("cannot attach tray menu: {err}"))?;
    tray.set_show_menu_on_left_click(false)
        .map_err(|err| format!("cannot configure tray icon: {err}"))?;
    tray.set_tooltip(Some("delulu VPN"))
        .map_err(|err| format!("cannot set tray tooltip: {err}"))?;

    tray.on_menu_event(|app, event| match event.id().as_ref() {
        "connect" => connect_from_tray(app),
        "disconnect" => disconnect_from_tray(app),
        "show" => show_main_window(app),
        "quit" => app.exit(0),
        _ => {}
    });

    tray.on_tray_icon_event(|tray, event| {
        if let TrayIconEvent::Click {
            button: MouseButton::Left,
            button_state: MouseButtonState::Up,
            ..
        } = event
        {
            show_main_window(tray.app_handle());
        }
    });

    app.manage(TrayMenu {
        connect,
        disconnect,
    });
    Ok(())
}

/// Reflect a daemon state (`connected`, `error`, …) in the menu items.
pub fn apply_state(app: &AppHandle, state: &str) {
    let Some(menu) = app.try_state::<TrayMenu>() else {
        return;
    };
    let active = matches!(state, "connected" | "connecting" | "stopping");
    if let Err(err) = menu.connect.set_enabled(!active) {
        eprintln!("[delulu] cannot update tray menu: {err}");
    }
    if let Err(err) = menu.disconnect.set_enabled(active) {
        eprintln!("[delulu] cannot update tray menu: {err}");
    }
}

fn show_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        if let Err(err) = window.show() {
            eprintln!("[delulu] cannot show the window: {err}");
        }
        if let Err(err) = window.unminimize() {
            eprintln!("[delulu] cannot unminimize the window: {err}");
        }
        if let Err(err) = window.set_focus() {
            eprintln!("[delulu] cannot focus the window: {err}");
        }
    }
}

fn connect_from_tray(app: &AppHandle) {
    let (profile_id, kill_switch) = {
        let state = app.state::<AppState>();
        let profile_id = state
            .with_store(|store| {
                store
                    .get_setting("last_profile_id")
                    .map_err(|err| err.to_string())
            })
            .ok()
            .flatten()
            .unwrap_or_default();
        let kill_switch = state
            .with_store(|store| {
                store
                    .settings()
                    .map(|settings| settings.kill_switch)
                    .map_err(|err| err.to_string())
            })
            .unwrap_or(true);
        (profile_id, kill_switch)
    };

    if profile_id.is_empty() {
        show_main_window(app);
        report(app, "Import a profile before connecting.");
        return;
    }

    let handle = app.clone();
    tauri::async_runtime::spawn(async move {
        if let Err(err) = commands::connect_inner(&handle, &profile_id, kill_switch).await {
            report(&handle, &err);
        }
    });
}

fn disconnect_from_tray(app: &AppHandle) {
    let handle = app.clone();
    tauri::async_runtime::spawn(async move {
        if let Err(err) = commands::disconnect_inner(&handle).await {
            report(&handle, &err);
        }
    });
}

fn report(app: &AppHandle, message: &str) {
    let _ = app.emit("app-error", message.to_string());
    show_main_window(app);
}
