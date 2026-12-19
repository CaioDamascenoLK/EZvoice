use crate::{FRAME, SAMPLE_RATE};
use rubato::{FftFixedIn, Resampler};
use std::collections::VecDeque;

struct Rs {
    inner: FftFixedIn<f32>,
    pending: Vec<f32>,
    chunk: usize,
    in_rate: u32,
    out_rate: u32,
}

impl Rs {
    fn new(in_rate: u32, out_rate: u32) -> Option<Self> {
        if in_rate == out_rate {
            return None;
        }
        let chunk = (in_rate / 100).max(1) as usize;
        let inner = FftFixedIn::<f32>::new(in_rate as usize, out_rate as usize, chunk, 1, 1).ok()?;
        Some(Self { inner, pending: Vec::with_capacity(chunk * 2), chunk, in_rate, out_rate })
    }

    fn feed(&mut self, x: &[f32], out: &mut impl FnMut(&[f32])) {
        self.pending.extend_from_slice(x);
        while self.pending.len() >= self.chunk {
            let rest = self.pending.split_off(self.chunk);
            if let Ok(res) = self.inner.process(&[&self.pending[..]], None) {
                out(&res[0]);
            }
            self.pending = rest;
        }
    }

    fn latency_out_samples(&self) -> usize {
        let pend = self.pending.len() as u64 * self.out_rate as u64 / self.in_rate as u64;
        self.inner.output_delay() + pend as usize + self.chunk * self.out_rate as usize / self.in_rate as usize
    }
}

pub struct InputFramer {
    channels: usize,
    rs: Option<Rs>,
    mono: Vec<f32>,
    acc: Vec<f32>,
}

impl InputFramer {
    pub fn new(device_rate: u32, device_channels: u16) -> Self {
        Self {
            channels: device_channels.max(1) as usize,
            rs: Rs::new(device_rate, SAMPLE_RATE),
            mono: Vec::new(),
            acc: Vec::with_capacity(FRAME * 2),
        }
    }

    pub fn push(&mut self, interleaved: &[f32], out: &mut impl FnMut(&[f32; FRAME])) {
        self.mono.clear();
        let ch = self.channels;
        self.mono.extend(interleaved.chunks(ch).map(|c| c.iter().sum::<f32>() / ch as f32));
        let acc = &mut self.acc;
        let mut emit = |x: &[f32]| {
            acc.extend_from_slice(x);
            while acc.len() >= FRAME {
                let mut f = [0.0f32; FRAME];
                f.copy_from_slice(&acc[..FRAME]);
                acc.drain(..FRAME);
                out(&f);
            }
        };
        match self.rs.as_mut() {
            Some(rs) => rs.feed(&self.mono, &mut emit),
            None => emit(&self.mono),
        }
    }

    pub fn latency_samples(&self) -> usize {
        self.acc.len() + self.rs.as_ref().map_or(0, |r| r.latency_out_samples())
    }
}

pub struct OutputFramer {
    channels: usize,
    rate: u32,
    rs: Option<Rs>,
    queue: VecDeque<f32>,
}

impl OutputFramer {
    pub fn new(device_rate: u32, device_channels: u16) -> Self {
        Self {
            channels: device_channels.max(1) as usize,
            rate: device_rate,
            rs: Rs::new(SAMPLE_RATE, device_rate),
            queue: VecDeque::new(),
        }
    }

    pub fn push_frame(&mut self, frame: &[f32; FRAME]) {
        let ch = self.channels;
        let q = &mut self.queue;
        let mut emit = |x: &[f32]| {
            for s in x {
                for _ in 0..ch {
                    q.push_back(*s);
                }
            }
        };
        match self.rs.as_mut() {
            Some(rs) => rs.feed(frame, &mut emit),
            None => emit(frame),
        }
        let max = self.rate as usize * ch / 5;
        while self.queue.len() > max {
            self.queue.pop_front();
        }
    }

    pub fn pull(&mut self, interleaved_out: &mut [f32]) -> usize {
        let n = interleaved_out.len().min(self.queue.len());
        for (o, s) in interleaved_out.iter_mut().zip(self.queue.drain(..n)) {
            *o = s;
        }
        for o in interleaved_out[n..].iter_mut() {
            *o = 0.0;
        }
        n
    }

    pub fn latency_samples(&self) -> usize {
        let queued = self.queue.len() / self.channels;
        let q48 = queued as u64 * SAMPLE_RATE as u64 / self.rate.max(1) as u64;
        q48 as usize + self.rs.as_ref().map_or(0, |r| r.latency_out_samples() * SAMPLE_RATE as usize / r.out_rate as usize)
    }
}
