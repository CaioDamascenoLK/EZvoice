use ezvoice_core::settings::{load, save, Settings};
use ezvoice_core::StageId;

fn tmp(name: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("ezvoice-test-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d.join("settings.json")
}

#[test]
fn roundtrip() {
    let p = tmp("rt");
    let mut s = Settings { input_id: Some("Mic USB".into()), monitor_volume: 0.3, ..Default::default() };
    s.stages.insert(StageId::Eq, false);
    save(&p, &s).unwrap();
    assert_eq!(load(&p), s);
}

#[test]
fn missing_file_gives_default() {
    assert_eq!(load(&tmp("missing").with_file_name("nope.json")), Settings::default());
}

#[test]
fn corrupt_file_gives_default() {
    let p = tmp("corrupt");
    std::fs::write(&p, "{ isso não é json").unwrap();
    assert_eq!(load(&p), Settings::default());
}

#[test]
fn unknown_fields_ignored() {
    let p = tmp("unknown");
    let mut v = serde_json::to_value(Settings::default()).unwrap();
    v["campo_do_futuro"] = serde_json::json!(42);
    v["monitor_volume"] = serde_json::json!(0.25);
    std::fs::write(&p, v.to_string()).unwrap();
    assert_eq!(load(&p).monitor_volume, 0.25);
}

#[test]
fn defaults_match_plan() {
    let s = Settings::default();
    assert!(!s.monitor_on);
    assert_eq!(s.monitor_volume, 0.8);
    assert_eq!(s.hotkey_toggle, "Ctrl+Alt+V");
    assert_eq!(s.version, 1);
    for id in [StageId::Denoise, StageId::Eq, StageId::Compressor, StageId::Gain] {
        assert_eq!(s.stages.get(&id), Some(&true));
    }
}
