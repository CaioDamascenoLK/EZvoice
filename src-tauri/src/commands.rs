use ezvoice_core::devices::{self, find_virtual_cable, validate_route, DeviceInfo, VB_CABLE_URL};
use ezvoice_core::engine::{cpal_backend::CpalBackend, ChainParams, Engine, EngineConfig, EngineStatus};
use ezvoice_core::settings::{self, Settings};
use ezvoice_core::StageId;
use serde::Serialize;
use std::path::PathBuf;
use std::sync::Mutex;
use tauri::{AppHandle, Manager, State};

pub struct AppState {
    pub engine: Mutex<Engine>,
    pub settings: Mutex<Settings>,
    path: PathBuf,
}

impl AppState {
    pub fn load(app: &AppHandle) -> Result<Self, Box<dyn std::error::Error>> {
        let dir = app.path().app_config_dir()?;
        let path = dir.join("settings.json");
        let settings = settings::load(&path);
        let engine = Engine::new(Box::new(CpalBackend::default()));
        for (id, on) in settings.stages.iter() {
            engine.set_stage(*id, *on);
        }
        engine.set_params(settings.params);
        Ok(Self { engine: Mutex::new(engine), settings: Mutex::new(settings), path })
    }

    fn save(&self, s: &Settings) {
        let _ = settings::save(&self.path, s);
    }

    pub fn start_saved(&self) -> Result<(), String> {
        let input = self.settings.lock().map_err(|e| e.to_string())?.input_id.clone();
        match input {
            Some(id) => self.start_with(&id),
            None => Err("Escolha um microfone primeiro.".into()),
        }
    }

    pub fn start_with(&self, input_id: &str) -> Result<(), String> {
        let devs = devices::list_devices();
        let input = devs
            .iter()
            .find(|d| d.is_input && d.id == input_id)
            .cloned()
            .ok_or_else(|| "Microfone não encontrado. Ele foi desconectado?".to_string())?;
        let cable = find_virtual_cable(&devs);
        let mut s = self.settings.lock().map_err(|e| e.to_string())?;
        let monitor = if s.monitor_on {
            s.monitor_id.as_ref().and_then(|m| devs.iter().find(|d| !d.is_input && &d.id == m).cloned())
        } else {
            None
        };
        validate_route(&input, cable.as_ref(), monitor.as_ref()).map_err(|e| e.message().to_string())?;
        let cfg = EngineConfig {
            input: input.clone(),
            output: cable.expect("validated"),
            monitor,
            monitor_volume: s.monitor_volume,
        };
        let mut engine = self.engine.lock().map_err(|e| e.to_string())?;
        engine.start(cfg).map_err(|e| e.message())?;
        s.input_id = Some(input.id);
        self.save(&s);
        Ok(())
    }

    pub fn stop(&self) {
        if let Ok(mut e) = self.engine.lock() {
            e.stop();
        }
    }

    pub fn is_running(&self) -> bool {
        self.engine.lock().map(|e| e.status().running).unwrap_or(false)
    }
}

#[derive(Serialize)]
pub struct DeviceList {
    devices: Vec<DeviceInfo>,
    cable: Option<DeviceInfo>,
}

#[tauri::command]
pub fn list_devices() -> DeviceList {
    let devices = devices::list_devices();
    let cable = find_virtual_cable(&devices);
    DeviceList { devices, cable }
}

#[tauri::command]
pub fn start(state: State<AppState>, input_id: String) -> Result<(), String> {
    state.start_with(&input_id)
}

#[tauri::command]
pub fn stop(state: State<AppState>) {
    state.stop();
}

#[tauri::command]
pub fn set_stage(state: State<AppState>, id: StageId, on: bool) {
    if let Ok(e) = state.engine.lock() {
        e.set_stage(id, on);
    }
    if let Ok(mut s) = state.settings.lock() {
        s.stages.insert(id, on);
        state.save(&s);
    }
}

#[tauri::command]
pub fn set_params(state: State<AppState>, p: ChainParams) {
    if let Ok(e) = state.engine.lock() {
        e.set_params(p);
    }
    if let Ok(mut s) = state.settings.lock() {
        s.params = p;
        state.save(&s);
    }
}

#[tauri::command]
pub fn set_monitor(state: State<AppState>, id: Option<String>, on: bool, volume: f32) -> Result<(), String> {
    if let Ok(mut s) = state.settings.lock() {
        s.monitor_id = id;
        s.monitor_on = on;
        s.monitor_volume = volume.clamp(0.0, 1.0);
        state.save(&s);
    }
    if state.is_running() {
        state.start_saved()?;
    }
    Ok(())
}

#[tauri::command]
pub fn get_status(state: State<AppState>) -> Option<EngineStatus> {
    state.engine.lock().ok().map(|e| e.status())
}

#[tauri::command]
pub fn open_cable_page(app: AppHandle) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    app.opener().open_url(VB_CABLE_URL, None::<&str>).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_settings(state: State<AppState>) -> Option<Settings> {
    state.settings.lock().ok().map(|s| s.clone())
}
