use crate::{Stage, FRAME};
use df::tract::{DfParams, DfTract, RuntimeParams};
use ndarray::{ArrayView2, ArrayViewMut2};

struct SendDf(DfTract);

// SAFETY: DfTract holds Rc/OpState values that are created by DfTract::new and never
// cloned out of the instance (DfParams is consumed). The whole struct is moved once into
// the audio thread and only ever used from one thread at a time, so no Rc is shared
// across threads.
unsafe impl Send for SendDf {}

pub struct Denoise {
    df: SendDf,
    out: [f32; FRAME],
    strength: f32,
}

fn atten_db(s: f32) -> f32 {
    6.0 + s.clamp(0.0, 1.0) * 94.0
}

impl Denoise {
    pub fn new() -> Result<Self, String> {
        let rp = RuntimeParams::default_with_ch(1).with_atten_lim(atten_db(0.7));
        let df = DfTract::new(DfParams::default(), &rp).map_err(|e| e.to_string())?;
        if df.hop_size != FRAME {
            return Err(format!("hop {} != {FRAME}", df.hop_size));
        }
        Ok(Self { df: SendDf(df), out: [0.0; FRAME], strength: 0.7 })
    }

    pub fn set_strength(&mut self, s: f32) {
        let s = s.clamp(0.0, 1.0);
        if (s - self.strength).abs() > f32::EPSILON {
            self.strength = s;
            self.df.0.set_atten_lim(atten_db(s));
        }
    }
}

impl Stage for Denoise {
    fn process(&mut self, frame: &mut [f32]) {
        if frame.len() != FRAME {
            return;
        }
        let noisy = ArrayView2::from_shape((1, FRAME), &*frame).expect("shape");
        let enh = ArrayViewMut2::from_shape((1, FRAME), &mut self.out[..]).expect("shape");
        if self.df.0.process(noisy, enh).is_ok() {
            frame.copy_from_slice(&self.out);
        }
    }

    fn reset(&mut self) {}

    fn latency_samples(&self) -> usize {
        let d = &self.df.0;
        d.lookahead * d.hop_size + (d.fft_size - d.hop_size)
    }

    fn configure(&mut self, p: &crate::engine::ChainParams) {
        self.set_strength(p.denoise_strength);
    }
}
