mod common;
use common::*;
use ezvoice_core::stages::{CompParams, Compressor, EqParams, Gain, VoiceEq};
use ezvoice_core::SAMPLE_RATE;

const R: u32 = SAMPLE_RATE;

fn flat_eq(highpass_hz: f32) -> EqParams {
    EqParams { highpass_hz, presence_db: 0.0, warmth_db: 0.0 }
}

#[test]
fn gain_plus_6db_doubles() {
    let mut g = Gain::new(6.0);
    let out = run(&mut g, &[0.25; 480]);
    assert!((out[0] - 0.4988).abs() < 0.001, "{}", out[0]);
}

#[test]
fn highpass_kills_30hz() {
    let mut eq = VoiceEq::new(flat_eq(80.0));
    let out = run(&mut eq, &sine(30.0, 0.5, 1.0, R));
    let tail = &out[out.len() / 2..];
    assert!(rms(tail) < 0.05, "{}", rms(tail));
}

#[test]
fn highpass_keeps_1khz() {
    let mut eq = VoiceEq::new(flat_eq(80.0));
    let input = sine(1000.0, 0.5, 1.0, R);
    let out = run(&mut eq, &input);
    let d = db(rms(&out[R as usize / 2..])) - db(rms(&input[R as usize / 2..]));
    assert!(d.abs() < 0.5, "{d}");
}

#[test]
fn presence_boosts_3khz() {
    let mut eq = VoiceEq::new(EqParams { highpass_hz: 80.0, presence_db: 6.0, warmth_db: 0.0 });
    let input = sine(3000.0, 0.1, 1.0, R);
    let out = run(&mut eq, &input);
    let d = db(rms(&out[R as usize / 2..])) - db(rms(&input[R as usize / 2..]));
    assert!(d > 5.0 && d < 7.0, "{d}");
}

fn comp0() -> CompParams {
    CompParams { makeup_db: 0.0, ..CompParams::default() }
}

#[test]
fn compressor_reduces_loud() {
    let mut c = Compressor::new(comp0());
    let amp = 10f32.powf(-6.0 / 20.0) * 2f32.sqrt();
    let out = run(&mut c, &sine(1000.0, amp, 1.0, R));
    let level = db(rms(&out[(R as usize / 5)..]));
    assert!(level > -15.0 && level < -13.0, "{level}");
}

#[test]
fn compressor_leaves_quiet() {
    let mut c = Compressor::new(comp0());
    let amp = 10f32.powf(-30.0 / 20.0) * 2f32.sqrt();
    let input = sine(1000.0, amp, 1.0, R);
    let out = run(&mut c, &input);
    let d = db(rms(&out[R as usize / 5..])) - db(rms(&input[R as usize / 5..]));
    assert!(d.abs() < 0.5, "{d}");
}

#[test]
fn no_nan_on_silence_or_full_scale() {
    let inputs = [vec![0.0; R as usize], vec![1.0; R as usize], vec![-1.0; R as usize]];
    for input in inputs.iter() {
        let mut eq = VoiceEq::new(EqParams::default());
        let mut c = Compressor::new(CompParams::default());
        let mut g = Gain::new(24.0);
        for out in [run(&mut eq, input), run(&mut c, input), run(&mut g, input)] {
            assert!(out.iter().all(|s| s.is_finite()));
        }
    }
}
