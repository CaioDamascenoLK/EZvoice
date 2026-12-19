use crate::commands::AppState;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};

pub fn install(app: &AppHandle, combo: &str) {
    let plugin = tauri_plugin_global_shortcut::Builder::new()
        .with_handler(|app, _shortcut, event| {
            if event.state() != ShortcutState::Pressed {
                return;
            }
            let state = app.state::<AppState>();
            let result = if state.is_running() {
                state.stop();
                Ok(())
            } else {
                state.start_saved()
            };
            let _ = app.emit("engine-toggled", result.err());
        })
        .build();
    if app.plugin(plugin).is_err() {
        return;
    }
    if let Ok(sc) = combo.parse::<Shortcut>() {
        let _ = app.global_shortcut().register(sc);
    }
}
