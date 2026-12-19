use serde::{Deserialize, Serialize};

pub const SAMPLE_RATE: u32 = 48_000;
pub const FRAME: usize = 480;

pub trait Stage: Send {
    fn process(&mut self, frame: &mut [f32]);
    fn reset(&mut self);
    fn latency_samples(&self) -> usize {
        0
    }
    fn configure(&mut self, _p: &crate::engine::ChainParams) {}
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub enum StageId {
    Denoise,
    Eq,
    Compressor,
    Gain,
}

struct Entry {
    id: StageId,
    stage: Box<dyn Stage>,
    enabled: bool,
    fading: bool,
}

pub struct Chain {
    entries: Vec<Entry>,
    dry: Vec<f32>,
    started: bool,
}

impl Default for Chain {
    fn default() -> Self {
        Self::new()
    }
}

impl Chain {
    pub fn new() -> Self {
        Self {
            entries: Vec::new(),
            dry: Vec::with_capacity(FRAME),
            started: false,
        }
    }

    pub fn push(&mut self, id: StageId, stage: Box<dyn Stage>) {
        self.entries.push(Entry {
            id,
            stage,
            enabled: true,
            fading: false,
        });
    }

    pub fn set_enabled(&mut self, id: StageId, on: bool) {
        for e in self.entries.iter_mut().filter(|e| e.id == id) {
            if e.enabled != on {
                e.enabled = on;
                e.fading = self.started;
                if on {
                    e.stage.reset();
                }
            }
        }
    }

    pub fn has(&self, id: StageId) -> bool {
        self.entries.iter().any(|e| e.id == id)
    }

    pub fn is_enabled(&self, id: StageId) -> bool {
        self.entries.iter().any(|e| e.id == id && e.enabled)
    }

    pub fn stage_mut(&mut self, id: StageId) -> Option<&mut Box<dyn Stage>> {
        self.entries.iter_mut().find(|e| e.id == id).map(|e| &mut e.stage)
    }

    pub fn process(&mut self, frame: &mut [f32]) {
        self.started = true;
        for e in self.entries.iter_mut() {
            if !e.enabled && !e.fading {
                continue;
            }
            if !e.fading {
                e.stage.process(frame);
                continue;
            }
            self.dry.clear();
            self.dry.extend_from_slice(frame);
            e.stage.process(frame);
            let n = frame.len().max(1) as f32;
            for (i, (s, d)) in frame.iter_mut().zip(self.dry.iter()).enumerate() {
                let t = (i as f32 + 1.0) / n;
                let wet = if e.enabled { t } else { 1.0 - t };
                *s = *d * (1.0 - wet) + *s * wet;
            }
            e.fading = false;
        }
    }

    pub fn configure(&mut self, p: &crate::engine::ChainParams) {
        for e in self.entries.iter_mut() {
            e.stage.configure(p);
        }
    }

    pub fn latency_samples(&self) -> usize {
        self.entries
            .iter()
            .filter(|e| e.enabled)
            .map(|e| e.stage.latency_samples())
            .sum()
    }
}
