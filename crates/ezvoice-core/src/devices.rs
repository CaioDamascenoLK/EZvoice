use cpal::traits::{DeviceTrait, HostTrait};
use serde::Serialize;

pub const VB_CABLE_URL: &str = "https://vb-audio.com/Cable/";

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct DeviceInfo {
    pub id: String,
    pub name: String,
    pub is_input: bool,
    pub default_rate: u32,
    pub channels: u16,
}

#[derive(Debug, PartialEq, Serialize)]
pub enum RouteError {
    NoVirtualCable,
    MonitorIsCable,
    MonitorIsInput,
}

impl RouteError {
    pub fn message(&self) -> &'static str {
        match self {
            RouteError::NoVirtualCable => "Cabo virtual não encontrado. Instale o cabo virtual pra outros programas ouvirem sua voz.",
            RouteError::MonitorIsCable => "O retorno não pode ir pro cabo virtual. Escolha seus fones.",
            RouteError::MonitorIsInput => "O retorno não pode ser o mesmo dispositivo do microfone.",
        }
    }
}

pub fn list_devices() -> Vec<DeviceInfo> {
    let host = cpal::default_host();
    let mut out = Vec::new();
    if let Ok(devs) = host.input_devices() {
        for d in devs {
            if let (Ok(name), Ok(cfg)) = (d.name(), d.default_input_config()) {
                out.push(DeviceInfo { id: name.clone(), name, is_input: true, default_rate: cfg.sample_rate().0, channels: cfg.channels() });
            }
        }
    }
    if let Ok(devs) = host.output_devices() {
        for d in devs {
            if let (Ok(name), Ok(cfg)) = (d.name(), d.default_output_config()) {
                out.push(DeviceInfo { id: name.clone(), name, is_input: false, default_rate: cfg.sample_rate().0, channels: cfg.channels() });
            }
        }
    }
    out
}

pub fn find_virtual_cable(devs: &[DeviceInfo]) -> Option<DeviceInfo> {
    let outputs = || devs.iter().filter(|d| !d.is_input);
    let has = |d: &&DeviceInfo, k: &str| d.name.to_lowercase().contains(&k.to_lowercase());
    outputs()
        .find(|d| has(d, "CABLE Input"))
        .or_else(|| outputs().find(|d| has(d, "VB-Audio Virtual Cable")))
        .or_else(|| outputs().find(|d| has(d, "Virtual Audio")))
        .cloned()
}

pub fn validate_route(input: &DeviceInfo, output: Option<&DeviceInfo>, monitor: Option<&DeviceInfo>) -> Result<(), RouteError> {
    let output = output.ok_or(RouteError::NoVirtualCable)?;
    if let Some(m) = monitor {
        if m.name == output.name {
            return Err(RouteError::MonitorIsCable);
        }
        if m.name == input.name {
            return Err(RouteError::MonitorIsInput);
        }
    }
    Ok(())
}
