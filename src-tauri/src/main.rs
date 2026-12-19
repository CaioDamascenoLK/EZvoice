#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod hotkeys;

use commands::AppState;

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let state = AppState::load(app.handle())?;
            let hotkey = state.settings.lock().map(|s| s.hotkey_toggle.clone()).unwrap_or_default();
            tauri::Manager::manage(app, state);
            hotkeys::install(app.handle(), &hotkey);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::list_devices,
            commands::start,
            commands::stop,
            commands::set_stage,
            commands::set_params,
            commands::set_monitor,
            commands::get_status,
            commands::open_cable_page,
            commands::get_settings,
        ])
        .run(tauri::generate_context!())
        .expect("erro ao iniciar o EZvoice");
}
