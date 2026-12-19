
use crate::{Stage, SAMPLE_RATE};
use serde::{Deserialize, Serialize};
use std::f32::consts::PI;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct EqParams {
    pub highpass_hz: f32,
    pub presence_db: f32,
    pub warmth_db: f32,
}

impl Default for EqParams {
    fn default() -> Self {
        Self { highpass_hz: 80.0, presence_db: 3.0, warmth_db: 2.0 }
    }
}

#[derive(Clone, Copy, Default)]
struct Biquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}

impl Biquad {
    fn set(&mut self, b: [f32; 3], a: [f32; 3]) {
        self.b0 = b[0] / a[0];
        self.b1 = b[1] / a[0];
        self.b2 = b[2] / a[0];
        self.a1 = a[1] / a[0];
        self.a2 = a[2] / a[0];
    }

    fn highpass(&mut self, f: f32, q: f32) {
        let w = 2.0 * PI * f / SAMPLE_RATE as f32;
        let (s, c) = w.sin_cos();
        let al = s / (2.0 * q);
        self.set([(1.0 + c) / 2.0, -(1.0 + c), (1.0 + c) / 2.0], [1.0 + al, -2.0 * c, 1.0 - al]);
    }

    fn peak(&mut self, f: f32, q: f32, db: f32) {
        let a = 10f32.powf(db / 40.0);
        let w = 2.0 * PI * f / SAMPLE_RATE as f32;
        let (s, c) = w.sin_cos();
        let al = s / (2.0 * q);
        self.set([1.0 + al * a, -2.0 * c, 1.0 - al * a], [1.0 + al / a, -2.0 * c, 1.0 - al / a]);
    }

    fn lowshelf(&mut self, f: f32, db: f32) {
        let a = 10f32.powf(db / 40.0);
        let w = 2.0 * PI * f / SAMPLE_RATE as f32;
        let (s, c) = w.sin_cos();
        let al = s / 2.0 * 2f32.sqrt();
        let sa = 2.0 * a.sqrt() * al;
        self.set(
            [
                a * ((a + 1.0) - (a - 1.0) * c + sa),
                2.0 * a * ((a - 1.0) - (a + 1.0) * c),
                a * ((a + 1.0) - (a - 1.0) * c - sa),
            ],
            [
                (a + 1.0) + (a - 1.0) * c + sa,
                -2.0 * ((a - 1.0) + (a + 1.0) * c),
                (a + 1.0) + (a - 1.0) * c - sa,
            ],
        );
    }

    fn tick(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        if !self.z1.is_finite() || !self.z2.is_finite() {
            self.z1 = 0.0;
            self.z2 = 0.0;
        }
        y
    }

    fn clear(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }
}

pub struct VoiceEq {
    bands: [Biquad; 3],
}

impl VoiceEq {
    pub fn new(p: EqParams) -> Self {
        let mut eq = Self { bands: [Biquad::default(); 3] };
        eq.set_params(p);
        eq
    }

    pub fn set_params(&mut self, p: EqParams) {
        self.bands[0].highpass(p.highpass_hz.clamp(20.0, 400.0), std::f32::consts::FRAC_1_SQRT_2);
        self.bands[1].peak(3000.0, 1.0, p.presence_db.clamp(-12.0, 12.0));
        self.bands[2].lowshelf(200.0, p.warmth_db.clamp(-12.0, 12.0));
    }
}

impl Stage for VoiceEq {
    fn process(&mut self, frame: &mut [f32]) {
        for s in frame.iter_mut() {
            let mut x = *s;
            for b in self.bands.iter_mut() {
                x = b.tick(x);
            }
            *s = x;
        }
    }

    fn configure(&mut self, p: &crate::engine::ChainParams) {
        self.set_params(p.eq);
    }

    fn reset(&mut self) {
        for b in self.bands.iter_mut() {
            b.clear();
        }
    }
}
