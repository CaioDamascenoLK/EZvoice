use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::Mutex;

#[derive(Default)]
pub struct Metrics {
    pub running: AtomicBool,
    pub denoise_ok: AtomicBool,
    latency_us: AtomicU32,
    cpu_milli: AtomicU32,
    level_cdb: AtomicU32,
    pub out_latency_samples: AtomicU32,
    error: Mutex<Option<String>>,
}

impl Metrics {
    pub fn set_latency_samples(&self, n: usize) {
        self.latency_us.store((n as u64 * 1_000_000 / crate::SAMPLE_RATE as u64) as u32, Relaxed);
    }

    pub fn latency_ms(&self) -> f32 {
        self.latency_us.load(Relaxed) as f32 / 1000.0
    }

    pub fn update_cpu(&self, busy_secs: f32, audio_secs: f32) {
        let now = (busy_secs / audio_secs.max(1e-6) * 100.0).clamp(0.0, 1000.0);
        let prev = self.cpu_milli.load(Relaxed) as f32 / 1000.0;
        let a = (audio_secs / 1.0).clamp(0.0, 1.0);
        self.cpu_milli.store(((prev * (1.0 - a) + now * a) * 1000.0) as u32, Relaxed);
    }

    pub fn cpu_percent(&self) -> f32 {
        self.cpu_milli.load(Relaxed) as f32 / 1000.0
    }

    pub fn set_level(&self, rms: f32) {
        let db = (20.0 * rms.max(1e-6).log10()).clamp(-120.0, 0.0);
        self.level_cdb.store(((db + 120.0) * 100.0) as u32, Relaxed);
    }

    pub fn level_db(&self) -> f32 {
        self.level_cdb.load(Relaxed) as f32 / 100.0 - 120.0
    }

    pub fn fail(&self, msg: String) {
        self.running.store(false, Relaxed);
        if let Ok(mut e) = self.error.lock() {
            *e = Some(msg);
        }
    }

    pub fn error(&self) -> Option<String> {
        self.error.lock().ok().and_then(|e| e.clone())
    }

    pub fn clear(&self) {
        if let Ok(mut e) = self.error.lock() {
            *e = None;
        }
        self.latency_us.store(0, Relaxed);
        self.cpu_milli.store(0, Relaxed);
        self.level_cdb.store(0, Relaxed);
    }
}
