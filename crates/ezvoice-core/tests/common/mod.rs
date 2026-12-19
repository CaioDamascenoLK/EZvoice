#![allow(dead_code)]
use ezvoice_core::{Stage, FRAME, SAMPLE_RATE};

pub fn sine(freq: f32, amp: f32, secs: f32, rate: u32) -> Vec<f32> {
    let n = (secs * rate as f32) as usize;
    (0..n)
        .map(|i| amp * (2.0 * std::f32::consts::PI * freq * i as f32 / rate as f32).sin())
        .collect()
}

pub fn rms(x: &[f32]) -> f32 {
    (x.iter().map(|s| s * s).sum::<f32>() / x.len().max(1) as f32).sqrt()
}

pub fn db(x: f32) -> f32 {
    20.0 * x.max(1e-12).log10()
}

pub fn run(stage: &mut dyn Stage, input: &[f32]) -> Vec<f32> {
    let mut out = Vec::with_capacity(input.len());
    for chunk in input.chunks(FRAME) {
        let mut f = vec![0.0; FRAME];
        f[..chunk.len()].copy_from_slice(chunk);
        stage.process(&mut f);
        out.extend_from_slice(&f[..chunk.len()]);
    }
    out
}

pub fn noise(amp: f32, secs: f32) -> Vec<f32> {
    let mut x: u32 = 0x1234_5678;
    let n = (secs * SAMPLE_RATE as f32) as usize;
    (0..n)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            amp * ((x as f32 / u32::MAX as f32) * 2.0 - 1.0) * 1.732
        })
        .collect()
}
