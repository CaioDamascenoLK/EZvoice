use super::db_to_lin;
use crate::{Stage, SAMPLE_RATE};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct CompParams {
    pub threshold_db: f32,
    pub ratio: f32,
    pub attack_ms: f32,
    pub release_ms: f32,
    pub makeup_db: f32,
}

impl Default for CompParams {
    fn default() -> Self {
        Self { threshold_db: -18.0, ratio: 3.0, attack_ms: 5.0, release_ms: 120.0, makeup_db: 4.0 }
    }
}

pub struct Compressor {
    p: CompParams,
    att: f32,
    rel: f32,
    makeup: f32,
    env: f32,
    avg: f32,
    avg_c: f32,
}

fn coef(ms: f32) -> f32 {
    (-1.0 / (ms.max(0.1) * 0.001 * SAMPLE_RATE as f32)).exp()
}

impl Compressor {
    pub fn new(p: CompParams) -> Self {
        let mut c = Self { p, att: 0.0, rel: 0.0, makeup: 1.0, env: 0.0, avg: 0.0, avg_c: coef(10.0) };
        c.set_params(p);
        c
    }

    pub fn set_params(&mut self, p: CompParams) {
        self.p = CompParams { ratio: p.ratio.max(1.0), ..p };
        self.att = coef(p.attack_ms);
        self.rel = coef(p.release_ms);
        self.makeup = db_to_lin(p.makeup_db.clamp(0.0, 24.0));
    }
}

impl Stage for Compressor {
    fn process(&mut self, frame: &mut [f32]) {
        for s in frame.iter_mut() {
            let x = if s.is_finite() { *s } else { 0.0 };
            self.avg = self.avg_c * self.avg + (1.0 - self.avg_c) * x * x;
            let c = if self.avg > self.env { self.att } else { self.rel };
            self.env = c * self.env + (1.0 - c) * self.avg;
            let level_db = 10.0 * self.env.max(1e-12).log10();
            let over = level_db - self.p.threshold_db;
            let gr_db = if over > 0.0 { over * (1.0 - 1.0 / self.p.ratio) } else { 0.0 };
            *s = x * db_to_lin(-gr_db) * self.makeup;
        }
    }

    fn configure(&mut self, p: &crate::engine::ChainParams) {
        self.set_params(p.comp);
    }

    fn reset(&mut self) {
        self.env = 0.0;
        self.avg = 0.0;
    }
}
