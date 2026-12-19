mod common;
use common::*;
use ezvoice_core::framer::{InputFramer, OutputFramer};
use ezvoice_core::FRAME;

fn collect(fr: &mut InputFramer, data: &[f32], block: usize) -> Vec<f32> {
    let mut out = Vec::new();
    for chunk in data.chunks(block) {
        fr.push(chunk, &mut |f: &[f32; FRAME]| out.extend_from_slice(f));
    }
    out
}

fn freq_by_zero_crossings(x: &[f32], rate: f32) -> f32 {
    let z = x.windows(2).filter(|w| w[0] <= 0.0 && w[1] > 0.0).count();
    z as f32 * rate / x.len() as f32
}

#[test]
fn passthrough_48k_mono_exact() {
    let input: Vec<f32> = (0..4800).map(|i| (i as f32 * 0.01).sin()).collect();
    let mut fr = InputFramer::new(48_000, 1);
    let out = collect(&mut fr, &input, 4800);
    assert_eq!(out.len(), 4800);
    assert_eq!(out, input);
}

#[test]
fn stereo_mixed_to_mono() {
    let input: Vec<f32> = (0..960).flat_map(|_| [1.0f32, 0.0]).collect();
    let mut fr = InputFramer::new(48_000, 2);
    let out = collect(&mut fr, &input, 960);
    assert_eq!(out.len(), 960);
    assert!(out.iter().all(|s| (*s - 0.5).abs() < 1e-6));
}

#[test]
fn resample_44k1_keeps_pitch() {
    let input = sine(1000.0, 0.5, 2.0, 44_100);
    let mut fr = InputFramer::new(44_100, 1);
    let out = collect(&mut fr, &input, 441);
    let tail = &out[out.len() / 4..];
    let f = freq_by_zero_crossings(tail, 48_000.0);
    assert!((f - 1000.0).abs() < 5.0, "{f}");
}

#[test]
fn roundtrip_44k1_stereo_keeps_level() {
    let mono = sine(440.0, 0.5, 2.0, 44_100);
    let input: Vec<f32> = mono.iter().flat_map(|s| [*s, *s]).collect();
    let mut inf = InputFramer::new(44_100, 2);
    let mut outf = OutputFramer::new(44_100, 2);
    let mut result = Vec::new();
    for chunk in input.chunks(882) {
        inf.push(chunk, &mut |f: &[f32; FRAME]| outf.push_frame(f));
        let mut buf = vec![0.0; 882];
        let n = outf.pull(&mut buf);
        result.extend_from_slice(&buf[..n]);
    }
    let tail = &result[result.len() / 4..];
    let d = db(rms(tail)) - db(rms(&input));
    assert!(d.abs() < 0.5, "{d}");
}

#[test]
fn odd_block_sizes() {
    let input = sine(300.0, 0.3, 1.0, 44_100);
    let mut a = InputFramer::new(44_100, 1);
    let whole = collect(&mut a, &input, input.len()).len();
    for block in [441usize, 7, 1000] {
        let mut b = InputFramer::new(44_100, 1);
        let n = collect(&mut b, &input, block).len();
        assert_eq!(n, whole, "block {block}");
    }
}
