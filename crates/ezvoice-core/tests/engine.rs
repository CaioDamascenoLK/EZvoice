use ezvoice_core::devices::DeviceInfo;
use ezvoice_core::engine::{fake::FakeBackend, ChainParams, Engine, EngineConfig};
use ezvoice_core::StageId;

fn dev(name: &str, is_input: bool) -> DeviceInfo {
    DeviceInfo { id: name.into(), name: name.into(), is_input, default_rate: 48_000, channels: 1 }
}

fn cfg(monitor: bool) -> EngineConfig {
    EngineConfig {
        input: dev("Mic", true),
        output: dev("CABLE Input", false),
        monitor: if monitor { Some(dev("Fones", false)) } else { None },
        monitor_volume: 0.5,
    }
}

fn gain_only(engine: &Engine, db: f32) {
    for id in [StageId::Denoise, StageId::Eq, StageId::Compressor] {
        engine.set_stage(id, false);
    }
    engine.set_stage(StageId::Gain, true);
    engine.set_params(ChainParams { gain_db: db, ..ChainParams::default() });
}

#[test]
fn processes_through_chain() {
    let (backend, h) = FakeBackend::new();
    let mut e = Engine::new(Box::new(backend));
    e.start(cfg(false)).unwrap();
    gain_only(&e, 6.0);
    let mut last = vec![];
    for _ in 0..5 {
        h.push_input(&[0.25; 480]);
        last = h.pull_output(480);
    }
    assert!((last[100] - 0.4988).abs() < 0.01, "{}", last[100]);
}

#[test]
fn device_lost_stops_engine() {
    let (backend, h) = FakeBackend::new();
    let mut e = Engine::new(Box::new(backend));
    e.start(cfg(false)).unwrap();
    h.disconnect("Mic");
    let st = e.status();
    assert!(!st.running);
    assert!(st.error.unwrap().contains("desconectado"));
}

#[test]
fn monitor_gets_same_signal_scaled() {
    let (backend, h) = FakeBackend::new();
    let mut e = Engine::new(Box::new(backend));
    e.start(cfg(true)).unwrap();
    gain_only(&e, 0.0);
    let (mut out, mut mon) = (vec![], vec![]);
    for _ in 0..5 {
        h.push_input(&[0.4; 480]);
        out = h.pull_output(480);
        mon = h.pull_monitor(480);
    }
    assert!((mon[200] - out[200] * 0.5).abs() < 1e-4, "{} {}", mon[200], out[200]);
}

#[test]
fn latency_reported_under_60ms_with_denoise() {
    let (backend, h) = FakeBackend::new();
    let mut e = Engine::new(Box::new(backend));
    e.start(cfg(false)).unwrap();
    for _ in 0..10 {
        h.push_input(&[0.1; 480]);
        h.pull_output(480);
    }
    let st = e.status();
    assert!(st.running);
    assert!(st.latency_ms > 0.0 && st.latency_ms < 60.0, "{}", st.latency_ms);
}

#[test]
fn stage_toggle_from_other_thread() {
    let (backend, h) = FakeBackend::new();
    let mut e = Engine::new(Box::new(backend));
    e.start(cfg(false)).unwrap();
    let e = std::sync::Arc::new(e);
    let e2 = e.clone();
    let t = std::thread::spawn(move || {
        for i in 0..2000 {
            e2.set_stage(StageId::Compressor, i % 2 == 0);
        }
    });
    let mut total = 0;
    for _ in 0..200 {
        h.push_input(&[0.1; 480]);
        total += h.pull_output(480).len();
    }
    t.join().unwrap();
    assert_eq!(total, 200 * 480);
    assert!(e.status().running);
}

#[test]
fn denoise_available_reported() {
    let (backend, _h) = FakeBackend::new();
    let mut e = Engine::new(Box::new(backend));
    e.start(cfg(false)).unwrap();
    assert!(e.status().denoise_available);
}
