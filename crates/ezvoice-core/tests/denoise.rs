mod common;
use common::*;
use ezvoice_core::stages::Denoise;
use ezvoice_core::{Stage, FRAME, SAMPLE_RATE};

#[test]
fn white_noise_attenuated() {
    let mut d = Denoise::new().expect("model loads");
    d.set_strength(1.0);
    let amp = 10f32.powf(-30.0 / 20.0);
    let input = noise(amp, 3.0);
    let out = run(&mut d, &input);
    let tail = &out[out.len() - SAMPLE_RATE as usize..];
    let reduction = db(rms(&input)) - db(rms(tail));
    assert!(reduction >= 10.0, "{reduction}");
}

#[test]
fn loads_and_reports_latency() {
    let d = Denoise::new().expect("model loads");
    let l = d.latency_samples();
    assert!(l > 0 && l <= 1440, "{l}");
}

#[test]
fn frame_size_is_480() {
    let mut d = Denoise::new().expect("model loads");
    let mut f = vec![0.01f32; FRAME];
    d.process(&mut f);
    assert_eq!(f.len(), 480);
}
