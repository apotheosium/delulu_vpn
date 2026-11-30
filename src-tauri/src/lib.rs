//! delulu VPN desktop application: Tauri wiring, state and commands.

pub mod commands;
pub mod daemon;
pub mod state;
pub mod tray;

use tauri::Manager;

/// Build and run the desktop application.
pub fn run() {
    let result = tauri::Builder::default()
        .setup(|app| {
            let state = state::AppState::open()?;
            app.manage(state);

            tray::create(app.handle())?;

            let handle = app.handle().clone();
            tauri::async_runtime::spawn(daemon::subscribe(handle));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::status,
            commands::list_profiles,
            commands::import_profile,
            commands::rename_profile,
            commands::delete_profile,
            commands::set_active_profile,
            commands::active_profile,
            commands::connect,
            commands::disconnect,
            commands::preview_config,
            commands::list_rules,
            commands::save_rule,
            commands::delete_rule,
            commands::reorder_rules,
            commands::test_rule,
            commands::get_settings,
            commands::save_settings,
            commands::logs,
        ])
        .run(tauri::generate_context!());

    if let Err(err) = result {
        eprintln!("[delulu] cannot run the application: {err}");
    }
}
