use ezvoice_core::{Chain, Stage, StageId, FRAME};

struct Half(usize);
impl Stage for Half {
    fn process(&mut self, frame: &mut [f32]) {
        for s in frame.iter_mut() {
            *s *= 0.5;
        }
    }
    fn reset(&mut self) {}
    fn latency_samples(&self) -> usize {
        self.0
    }
}

fn chain2() -> Chain {
    let mut c = Chain::new();
    c.push(StageId::Gain, Box::new(Half(480)));
    c.push(StageId::Eq, Box::new(Half(240)));
    c
}

#[test]
fn all_disabled_is_bit_exact() {
    let mut c = chain2();
    c.set_enabled(StageId::Gain, false);
    c.set_enabled(StageId::Eq, false);
    for _ in 0..3 {
        let input: Vec<f32> = (0..FRAME).map(|i| (i as f32 * 0.013).sin()).collect();
        let mut f = input.clone();
        c.process(&mut f);
        assert_eq!(f, input);
    }
}

#[test]
fn enabled_stage_applies() {
    let mut c = chain2();
    c.set_enabled(StageId::Eq, false);
    c.set_enabled(StageId::Gain, false);
    let mut f = vec![1.0; FRAME];
    c.process(&mut f);
    c.set_enabled(StageId::Gain, true);
    let mut f = vec![1.0; FRAME];
    c.process(&mut f);
    let mut f = vec![1.0; FRAME];
    c.process(&mut f);
    assert!(f.iter().all(|s| (s - 0.5).abs() < 1e-6), "got {}", f[0]);
}

#[test]
fn toggle_crossfades_without_click() {
    let mut c = chain2();
    c.set_enabled(StageId::Eq, false);
    c.set_enabled(StageId::Gain, false);
    let mut f = vec![1.0; FRAME];
    c.process(&mut f);
    c.set_enabled(StageId::Gain, true);
    let mut f = vec![1.0; FRAME];
    c.process(&mut f);
    let max_step = f.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0f32, f32::max);
    assert!(max_step < 0.01, "step {max_step}");
    assert!((f[0] - 1.0).abs() < 0.01);
}

#[test]
fn latency_sums_enabled_only() {
    let mut c = chain2();
    c.set_enabled(StageId::Eq, false);
    assert_eq!(c.latency_samples(), 480);
}
