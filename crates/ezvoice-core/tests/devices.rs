use ezvoice_core::devices::{find_virtual_cable, validate_route, DeviceInfo, RouteError};

fn dev(name: &str, is_input: bool) -> DeviceInfo {
    DeviceInfo { id: name.to_string(), name: name.to_string(), is_input, default_rate: 48_000, channels: 2 }
}

#[test]
fn finds_cable_input() {
    let devs = vec![dev("Alto-falantes (Realtek)", false), dev("CABLE Input (VB-Audio Virtual Cable)", false)];
    assert_eq!(find_virtual_cable(&devs).unwrap().name, "CABLE Input (VB-Audio Virtual Cable)");
}

#[test]
fn prefers_cable_input() {
    let devs = vec![dev("Virtual Audio X", false), dev("CABLE Input (VB-Audio Virtual Cable)", false)];
    assert!(find_virtual_cable(&devs).unwrap().name.starts_with("CABLE Input"));
}

#[test]
fn ignores_input_side_of_cable() {
    let devs = vec![dev("CABLE Output (VB-Audio Virtual Cable)", true)];
    assert!(find_virtual_cable(&devs).is_none());
}

#[test]
fn none_without_cable() {
    assert!(find_virtual_cable(&[dev("Alto-falantes (Realtek)", false)]).is_none());
}

#[test]
fn route_without_output_fails() {
    assert_eq!(validate_route(&dev("Mic", true), None, None), Err(RouteError::NoVirtualCable));
}

#[test]
fn monitor_on_cable_rejected() {
    let cable = dev("CABLE Input", false);
    assert_eq!(validate_route(&dev("Mic", true), Some(&cable), Some(&cable)), Err(RouteError::MonitorIsCable));
}

#[test]
fn monitor_same_name_as_input_rejected() {
    let cable = dev("CABLE Input", false);
    let mon = dev("Headset USB", false);
    assert_eq!(validate_route(&dev("Headset USB", true), Some(&cable), Some(&mon)), Err(RouteError::MonitorIsInput));
}

#[test]
fn valid_route_ok() {
    let cable = dev("CABLE Input", false);
    let mon = dev("Fones (Realtek)", false);
    assert_eq!(validate_route(&dev("Mic USB", true), Some(&cable), Some(&mon)), Ok(()));
}
