use crate::engine::ChainParams;
use crate::StageId;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io;
use std::path::Path;

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Settings {
    pub input_id: Option<String>,
    pub monitor_id: Option<String>,
    pub monitor_on: bool,
    pub monitor_volume: f32,
    pub stages: HashMap<StageId, bool>,
    pub params: ChainParams,
    pub hotkey_toggle: String,
    pub version: u32,
}

impl Default for Settings {
    fn default() -> Self {
        let stages = [StageId::Denoise, StageId::Eq, StageId::Compressor, StageId::Gain]
            .into_iter()
            .map(|id| (id, true))
            .collect();
        Self {
            input_id: None,
            monitor_id: None,
            monitor_on: false,
            monitor_volume: 0.8,
            stages,
            params: ChainParams::default(),
            hotkey_toggle: "Ctrl+Alt+V".into(),
            version: 1,
        }
    }
}

pub fn load(path: &Path) -> Settings {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save(path: &Path, s: &Settings) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("json.tmp");
    let json = serde_json::to_string_pretty(s).map_err(io::Error::other)?;
    std::fs::write(&tmp, json)?;
    std::fs::rename(&tmp, path)
}
