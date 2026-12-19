use crate::devices::DeviceInfo;
use crate::framer::{InputFramer, OutputFramer};
use crate::metrics::Metrics;
use crate::stages::{CompParams, Compressor, EqParams, Gain, VoiceEq};
use crate::{Chain, StageId, FRAME, SAMPLE_RATE};
use ringbuf::traits::{Consumer, Observer, Producer, Split};
use ringbuf::{HeapCons, HeapProd, HeapRb};
use serde::{Deserialize, Serialize};
use std::sync::atomic::Ordering::Relaxed;
use std::sync::{Arc, Mutex};
use std::time::Instant;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ChainParams {
    pub eq: EqParams,
    pub comp: CompParams,
    pub gain_db: f32,
    pub denoise_strength: f32,
}

impl Default for ChainParams {
    fn default() -> Self {
        Self { eq: EqParams::default(), comp: CompParams::default(), gain_db: 0.0, denoise_strength: 0.7 }
    }
}

#[derive(Clone, Debug)]
pub struct EngineConfig {
    pub input: DeviceInfo,
    pub output: DeviceInfo,
    pub monitor: Option<DeviceInfo>,
    pub monitor_volume: f32,
}

#[derive(Clone, Debug, Serialize)]
pub struct EngineStatus {
    pub running: bool,
    pub latency_ms: f32,
    pub cpu_percent: f32,
    pub input_level_db: f32,
    pub error: Option<String>,
    pub denoise_available: bool,
}

#[derive(Debug, Serialize)]
pub enum EngineError {
    DeviceLost(String),
    DeviceOpen(String),
}

impl EngineError {
    pub fn message(&self) -> String {
        match self {
            EngineError::DeviceLost(d) => format!("Dispositivo desconectado: {d}"),
            EngineError::DeviceOpen(d) => format!("Não consegui abrir o dispositivo: {d}"),
        }
    }
}

enum Command {
    Stage(StageId, bool),
    Params(ChainParams),
}

pub type ChainFactory = Box<dyn Fn(&ChainParams) -> Chain + Send + Sync>;

pub fn default_chain(p: &ChainParams) -> Chain {
    let mut c = Chain::new();
    if let Ok(mut d) = crate::stages::Denoise::new() {
        d.set_strength(p.denoise_strength);
        c.push(StageId::Denoise, Box::new(d));
    }
    c.push(StageId::Eq, Box::new(VoiceEq::new(p.eq)));
    c.push(StageId::Compressor, Box::new(Compressor::new(p.comp)));
    c.push(StageId::Gain, Box::new(Gain::new(p.gain_db)));
    c
}

fn apply_params(chain: &mut Chain, p: &ChainParams) {
    chain.configure(p);
}

pub struct InputSide {
    framer: InputFramer,
    chain: Chain,
    cmds: HeapCons<Command>,
    out: HeapProd<f32>,
    mon: Option<HeapProd<f32>>,
    device_rate: u32,
    channels: usize,
    metrics: Arc<Metrics>,
}

impl InputSide {
    pub fn process(&mut self, interleaved: &[f32]) {
        let t = Instant::now();
        while let Some(c) = self.cmds.try_pop() {
            match c {
                Command::Stage(id, on) => self.chain.set_enabled(id, on),
                Command::Params(p) => apply_params(&mut self.chain, &p),
            }
        }
        let (chain, out, mon) = (&mut self.chain, &mut self.out, &mut self.mon);
        let mut sq = 0.0f32;
        let mut n = 0usize;
        self.framer.push(interleaved, &mut |f: &[f32; FRAME]| {
            for s in f.iter() {
                sq += s * s;
            }
            n += FRAME;
            let mut frame = *f;
            chain.process(&mut frame);
            out.push_slice(&frame);
            if let Some(m) = mon.as_mut() {
                m.push_slice(&frame);
            }
        });
        if n > 0 {
            self.metrics.set_level((sq / n as f32).sqrt());
        }
        let frames = interleaved.len() / self.channels.max(1);
        let block48 = frames as u64 * SAMPLE_RATE as u64 / self.device_rate.max(1) as u64;
        let total = block48 as usize
            + self.framer.latency_samples()
            + self.chain.latency_samples()
            + self.out.occupied_len()
            + self.metrics.out_latency_samples.load(Relaxed) as usize;
        self.metrics.set_latency_samples(total);
        let audio = frames as f32 / self.device_rate.max(1) as f32;
        self.metrics.update_cpu(t.elapsed().as_secs_f32(), audio);
    }
}

pub struct OutputSide {
    framer: OutputFramer,
    ring: HeapCons<f32>,
    volume: f32,
    channels: usize,
    device_rate: u32,
    report: Option<Arc<Metrics>>,
}

impl OutputSide {
    pub fn fill(&mut self, interleaved: &mut [f32]) {
        let max_backlog = FRAME * 4;
        let occ = self.ring.occupied_len();
        if occ > max_backlog {
            self.ring.skip(occ - max_backlog + FRAME);
        }
        let need_frames = interleaved.len() / self.channels.max(1);
        let need48 = need_frames as u64 * SAMPLE_RATE as u64 / self.device_rate.max(1) as u64 + FRAME as u64;
        let mut f = [0.0f32; FRAME];
        let mut pulled = 0u64;
        while pulled < need48 && self.ring.occupied_len() >= FRAME {
            self.ring.pop_slice(&mut f);
            self.framer.push_frame(&f);
            pulled += FRAME as u64;
        }
        self.framer.pull(interleaved);
        if self.volume != 1.0 {
            for s in interleaved.iter_mut() {
                *s *= self.volume;
            }
        }
        if let Some(m) = &self.report {
            let block48 = need_frames as u64 * SAMPLE_RATE as u64 / self.device_rate.max(1) as u64;
            m.out_latency_samples.store((self.framer.latency_samples() as u64 + block48) as u32, Relaxed);
        }
    }
}

#[derive(Clone)]
pub struct ErrorSink(Arc<Metrics>);

impl ErrorSink {
    pub fn report(&self, e: EngineError) {
        self.0.fail(e.message());
    }
}

pub struct AudioIo {
    pub input: InputSide,
    pub output: OutputSide,
    pub monitor: Option<OutputSide>,
    pub errors: ErrorSink,
}

pub trait AudioBackend: Send {
    fn start(&mut self, cfg: &EngineConfig, io: AudioIo) -> Result<(), EngineError>;
    fn stop(&mut self);
}

pub struct Engine {
    backend: Mutex<Box<dyn AudioBackend>>,
    metrics: Arc<Metrics>,
    cmds: Mutex<Option<HeapProd<Command>>>,
    factory: ChainFactory,
    enabled: Mutex<Vec<(StageId, bool)>>,
    params: Mutex<ChainParams>,
}

impl Engine {
    pub fn new(backend: Box<dyn AudioBackend>) -> Self {
        Self::with_chain(backend, Box::new(default_chain))
    }

    pub fn with_chain(backend: Box<dyn AudioBackend>, factory: ChainFactory) -> Self {
        Self {
            backend: Mutex::new(backend),
            metrics: Arc::new(Metrics::default()),
            cmds: Mutex::new(None),
            factory,
            enabled: Mutex::new(Vec::new()),
            params: Mutex::new(ChainParams::default()),
        }
    }

    pub fn start(&mut self, cfg: EngineConfig) -> Result<(), EngineError> {
        self.stop();
        self.metrics.clear();
        let params = *self.params.lock().unwrap();
        let mut chain = (self.factory)(&params);
        self.metrics.denoise_ok.store(chain.has(StageId::Denoise), Relaxed);
        for (id, on) in self.enabled.lock().unwrap().iter() {
            chain.set_enabled(*id, *on);
        }
        let (cp, cc) = HeapRb::<Command>::new(256).split();
        let ring_len = SAMPLE_RATE as usize / 2;
        let (op, oc) = HeapRb::<f32>::new(ring_len).split();
        let (mp, mc) = match cfg.monitor {
            Some(_) => {
                let (p, c) = HeapRb::<f32>::new(ring_len).split();
                (Some(p), Some(c))
            }
            None => (None, None),
        };
        let input = InputSide {
            framer: InputFramer::new(cfg.input.default_rate, cfg.input.channels),
            chain,
            cmds: cc,
            out: op,
            mon: mp,
            device_rate: cfg.input.default_rate,
            channels: cfg.input.channels.max(1) as usize,
            metrics: self.metrics.clone(),
        };
        let output = OutputSide {
            framer: OutputFramer::new(cfg.output.default_rate, cfg.output.channels),
            ring: oc,
            volume: 1.0,
            channels: cfg.output.channels.max(1) as usize,
            device_rate: cfg.output.default_rate,
            report: Some(self.metrics.clone()),
        };
        let monitor = match (cfg.monitor.as_ref(), mc) {
            (Some(m), Some(ring)) => Some(OutputSide {
                framer: OutputFramer::new(m.default_rate, m.channels),
                ring,
                volume: cfg.monitor_volume.clamp(0.0, 1.0),
                channels: m.channels.max(1) as usize,
                device_rate: m.default_rate,
                report: None,
            }),
            _ => None,
        };
        let io = AudioIo { input, output, monitor, errors: ErrorSink(self.metrics.clone()) };
        self.metrics.running.store(true, Relaxed);
        if let Err(e) = self.backend.lock().unwrap().start(&cfg, io) {
            self.metrics.fail(e.message());
            return Err(e);
        }
        *self.cmds.lock().unwrap() = Some(cp);
        Ok(())
    }

    pub fn stop(&mut self) {
        self.backend.lock().unwrap().stop();
        self.metrics.running.store(false, Relaxed);
        *self.cmds.lock().unwrap() = None;
    }

    fn send(&self, c: Command) {
        if let Ok(mut g) = self.cmds.lock() {
            if let Some(p) = g.as_mut() {
                let _ = p.try_push(c);
            }
        }
    }

    pub fn set_stage(&self, id: StageId, on: bool) {
        if let Ok(mut en) = self.enabled.lock() {
            en.retain(|(i, _)| *i != id);
            en.push((id, on));
        }
        self.send(Command::Stage(id, on));
    }

    pub fn set_params(&self, p: ChainParams) {
        if let Ok(mut g) = self.params.lock() {
            *g = p;
        }
        self.send(Command::Params(p));
    }

    pub fn status(&self) -> EngineStatus {
        let m = &self.metrics;
        EngineStatus {
            running: m.running.load(Relaxed),
            latency_ms: m.latency_ms(),
            cpu_percent: m.cpu_percent(),
            input_level_db: m.level_db(),
            error: m.error(),
            denoise_available: m.denoise_ok.load(Relaxed),
        }
    }
}

pub mod fake {
    use super::*;

    type Slot = Arc<Mutex<Option<AudioIo>>>;

    pub struct FakeBackend(Slot);

    #[derive(Clone)]
    pub struct FakeHandle(Slot);

    impl FakeBackend {
        pub fn new() -> (Self, FakeHandle) {
            let s: Slot = Arc::new(Mutex::new(None));
            (Self(s.clone()), FakeHandle(s))
        }
    }

    impl AudioBackend for FakeBackend {
        fn start(&mut self, _cfg: &EngineConfig, io: AudioIo) -> Result<(), EngineError> {
            *self.0.lock().unwrap() = Some(io);
            Ok(())
        }
        fn stop(&mut self) {
            *self.0.lock().unwrap() = None;
        }
    }

    impl FakeHandle {
        pub fn push_input(&self, block: &[f32]) {
            if let Some(io) = self.0.lock().unwrap().as_mut() {
                io.input.process(block);
            }
        }
        pub fn pull_output(&self, n: usize) -> Vec<f32> {
            let mut v = vec![0.0; n];
            if let Some(io) = self.0.lock().unwrap().as_mut() {
                io.output.fill(&mut v);
            }
            v
        }
        pub fn pull_monitor(&self, n: usize) -> Vec<f32> {
            let mut v = vec![0.0; n];
            if let Some(io) = self.0.lock().unwrap().as_mut() {
                if let Some(m) = io.monitor.as_mut() {
                    m.fill(&mut v);
                }
            }
            v
        }
        pub fn disconnect(&self, name: &str) {
            if let Some(io) = self.0.lock().unwrap().as_ref() {
                io.errors.report(EngineError::DeviceLost(name.to_string()));
            }
        }
    }
}

pub mod cpal_backend {
    use super::*;
    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
    use std::sync::mpsc;
    use std::thread::JoinHandle;

    #[derive(Default)]
    pub struct CpalBackend {
        stop_tx: Option<mpsc::Sender<()>>,
        thread: Option<JoinHandle<()>>,
    }

    fn find(name: &str, input: bool) -> Option<cpal::Device> {
        let host = cpal::default_host();
        let mut devs = if input { host.input_devices().ok()? } else { host.output_devices().ok()? };
        devs.find(|d| d.name().map(|n| n == name).unwrap_or(false))
    }

    fn out_stream(info: &DeviceInfo, mut side: OutputSide, errs: ErrorSink) -> Result<cpal::Stream, EngineError> {
        let dev = find(&info.name, false).ok_or_else(|| EngineError::DeviceOpen(info.name.clone()))?;
        let cfg = cpal::StreamConfig {
            channels: info.channels,
            sample_rate: cpal::SampleRate(info.default_rate),
            buffer_size: cpal::BufferSize::Default,
        };
        let name = info.name.clone();
        dev.build_output_stream(
            &cfg,
            move |data: &mut [f32], _| side.fill(data),
            move |_| errs.report(EngineError::DeviceLost(name.clone())),
            None,
        )
        .map_err(|e| EngineError::DeviceOpen(format!("{}: {e}", info.name)))
    }

    impl AudioBackend for CpalBackend {
        fn start(&mut self, cfg: &EngineConfig, io: AudioIo) -> Result<(), EngineError> {
            self.stop();
            let cfg = cfg.clone();
            let (res_tx, res_rx) = mpsc::channel();
            let (stop_tx, stop_rx) = mpsc::channel::<()>();
            let thread = std::thread::spawn(move || {
                let build = || -> Result<Vec<cpal::Stream>, EngineError> {
                    let AudioIo { mut input, output, monitor, errors } = io;
                    let mut streams = vec![out_stream(&cfg.output, output, errors.clone())?];
                    if let (Some(m), Some(side)) = (cfg.monitor.as_ref(), monitor) {
                        streams.push(out_stream(m, side, errors.clone())?);
                    }
                    let dev = find(&cfg.input.name, true).ok_or_else(|| EngineError::DeviceOpen(cfg.input.name.clone()))?;
                    let icfg = cpal::StreamConfig {
                        channels: cfg.input.channels,
                        sample_rate: cpal::SampleRate(cfg.input.default_rate),
                        buffer_size: cpal::BufferSize::Default,
                    };
                    let name = cfg.input.name.clone();
                    let errs = errors.clone();
                    let s = dev
                        .build_input_stream(&icfg, move |data: &[f32], _| input.process(data), move |_| errs.report(EngineError::DeviceLost(name.clone())), None)
                        .map_err(|e| EngineError::DeviceOpen(format!("{}: {e}", cfg.input.name)))?;
                    streams.push(s);
                    for s in &streams {
                        s.play().map_err(|e| EngineError::DeviceOpen(e.to_string()))?;
                    }
                    Ok(streams)
                };
                match build() {
                    Ok(streams) => {
                        let _ = res_tx.send(Ok(()));
                        let _ = stop_rx.recv();
                        drop(streams);
                    }
                    Err(e) => {
                        let _ = res_tx.send(Err(e));
                    }
                }
            });
            match res_rx.recv() {
                Ok(Ok(())) => {
                    self.stop_tx = Some(stop_tx);
                    self.thread = Some(thread);
                    Ok(())
                }
                Ok(Err(e)) => {
                    let _ = thread.join();
                    Err(e)
                }
                Err(_) => Err(EngineError::DeviceOpen("thread de áudio".into())),
            }
        }

        fn stop(&mut self) {
            if let Some(tx) = self.stop_tx.take() {
                let _ = tx.send(());
            }
            if let Some(t) = self.thread.take() {
                let _ = t.join();
            }
        }
    }
}
