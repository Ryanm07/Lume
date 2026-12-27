//! Volume por faixa, calculado fora da saída de áudio. A curva do equalizador continua independente.
use crate::{engine, library, tags};
use rodio::Source;
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering::Relaxed},
        mpsc,
    },
    time::{Duration, Instant},
};

#[derive(Clone, Copy, Serialize, Deserialize, PartialEq)]
struct Stamp {
    size: u64,
    changed: u64,
}
impl Stamp {
    fn read(p: &Path) -> Option<Self> {
        use std::os::windows::fs::MetadataExt;
        let m = p.metadata().ok()?;
        if !m.is_file() || m.file_attributes() & (0x0040_0000 | 0x0004_0000 | 0x1000) != 0 {
            return None;
        }
        Some(Self { size: m.len(), changed: m.last_write_time() })
    }
}
#[derive(Clone, Copy, Serialize, Deserialize)]
struct Entry {
    stamp: Stamp,
    gain: f32,
}
type Cache = HashMap<PathBuf, Entry>;
fn cached(cache: &Cache, path: &Path, stamp: Stamp) -> Option<f32> {
    cache.get(path).filter(|e| e.stamp == stamp && e.gain.is_finite() && (0.0..=16.).contains(&e.gain)).map(|e| e.gain)
}
enum Work {
    Tracks(Vec<PathBuf>),
    Finish(mpsc::Sender<()>),
}
pub(crate) struct Volume {
    cache: Arc<Mutex<Cache>>,
    tx: mpsc::Sender<Work>,
    on: Arc<AtomicBool>,
}
impl Volume {
    pub fn new(file: PathBuf) -> Self {
        let (tx, rx) = mpsc::channel::<Work>();
        let cache = Arc::new(Mutex::new(library::load::<Cache>(&file).unwrap_or_default()));
        let on = Arc::new(AtomicBool::new(false));
        let (data, active) = (cache.clone(), on.clone());
        std::thread::Builder::new()
            .name("volume".into())
            .spawn(move || {
                use windows::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_LOWEST};
                unsafe {
                    let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_LOWEST);
                }
                let mut last = Instant::now();
                let mut dirty = false;
                for work in rx {
                    let paths = match work {
                        Work::Tracks(v) => v,
                        Work::Finish(done) => {
                            if dirty {
                                let _ = library::store(&file, &*data.lock().unwrap());
                            }
                            let _ = done.send(());
                            return;
                        }
                    };
                    for p in paths {
                        if !active.load(Relaxed) {
                            break;
                        }
                        let Some(stamp) = Stamp::read(&p) else { continue };
                        if cached(&data.lock().unwrap(), &p, stamp).is_some() {
                            continue;
                        }
                        let result = std::panic::catch_unwind(|| tags::replay_gain(&p).or_else(|| measure(engine::decode(&p).ok()?, &active))).ok().flatten();
                        if let Some(gain) = result
                            && Stamp::read(&p) == Some(stamp)
                        {
                            data.lock().unwrap().insert(p, Entry { stamp, gain });
                            dirty = true
                        }
                        if dirty && last.elapsed() > Duration::from_secs(5) {
                            let copy = data.lock().unwrap().clone();
                            dirty = library::store(&file, &copy).is_err();
                            last = Instant::now()
                        }
                    }
                    if dirty {
                        let copy = data.lock().unwrap().clone();
                        dirty = library::store(&file, &copy).is_err();
                        last = Instant::now()
                    }
                }
            })
            .expect("volume");
        Self { cache, tx, on }
    }
    pub fn finish(&self, done: mpsc::Sender<()>) {
        self.enable(false);
        let _ = self.tx.send(Work::Finish(done));
    }
    pub fn enable(&self, on: bool) {
        self.on.store(on, Relaxed)
    }
    pub fn queue(&self, paths: Vec<PathBuf>) {
        if self.on.load(Relaxed) && !paths.is_empty() {
            let _ = self.tx.send(Work::Tracks(paths));
        }
    }
    /// Lido só no início, nunca no callback de áudio nem ao buscar outra posição.
    pub fn start(&self, p: &Path) -> f32 {
        let Some(stamp) = Stamp::read(p) else { return 1. };
        if let Some(g) = cached(&self.cache.lock().unwrap(), p, stamp) {
            return g;
        }
        self.queue(vec![p.to_owned()]);
        std::panic::catch_unwind(|| tags::replay_gain(p)).ok().flatten().unwrap_or(1.)
    }
}
/// Nível a que as músicas chegam, em LUFS: perto do que o YouTube usa.
const TARGET: f64 = -14.;
/// O ReplayGain é gravado para chegar a -18 LUFS.
pub(crate) const REPLAY: f64 = TARGET + 18.;
pub(crate) fn gain(db: f64, peak: Option<f64>) -> f32 {
    if !db.is_finite() {
        return 1.;
    }
    let mut k = 10f64.powf(db.clamp(-60., 24.) / 20.);
    if let Some(p) = peak.filter(|p| p.is_finite() && *p > 0.) {
        k = k.min(0.89 / p)
    }
    k as f32
}

// Ponderação K por canal. A energia é integrada em blocos de 400 ms, a cada 100 ms.
// Um histograma em décimos de dB limita o uso de memória mesmo em arquivos muito longos.
#[derive(Clone, Copy)]
struct Filter {
    b: [f64; 3],
    a: [f64; 2],
    z: [f64; 2],
}
impl Filter {
    fn new(rate: f64, shelf: bool) -> Self {
        let (freq, q): (f64, f64) = if shelf { (1681.974450955533, 0.7071752369554196) } else { (38.13547087602444, 0.5003270373238773) };
        let k = (std::f64::consts::PI * freq.min(rate * 0.45) / rate).tan();
        let d = 1. + k / q + k * k;
        let b = if shelf {
            let v = 10f64.powf(3.999843853973347 / 20.);
            let t = v.powf(0.4996667741545416) * k / q;
            [(v + t + k * k) / d, 2. * (k * k - v) / d, (v - t + k * k) / d]
        } else {
            [1., -2., 1.]
        };
        Self { b, a: [2. * (k * k - 1.) / d, (1. - k / q + k * k) / d], z: [0.; 2] }
    }
    fn sample(&mut self, x: f64) -> f64 {
        let y = self.b[0] * x + self.z[0];
        self.z = [self.b[1] * x - self.a[0] * y + self.z[1], self.b[2] * x - self.a[1] * y];
        y
    }
}
fn measure(src: impl Source, on: &AtomicBool) -> Option<f32> {
    let rate = src.sample_rate().get() as f64;
    let channels = src.channels().get() as usize;
    let mut filters = vec![(Filter::new(rate, true), Filter::new(rate, false)); channels];
    let step = (rate / 10.).round().max(1.) as usize * channels;
    let mut bins = vec![(0f64, 0u64); 1001];
    let mut peak = 0f64;
    let mut sums = [0.; 4];
    let mut n = 0;
    let mut section = 0;
    let mut add = |energy: f64| {
        let l = -0.691 + 10. * energy.log10();
        if l.is_finite() && l >= -70. {
            let b = &mut bins[(((l + 70.) * 10.).round() as usize).min(1000)];
            b.0 += energy;
            b.1 += 1;
        }
    };
    for x in src {
        if n % 4096 == 0 && !on.load(Relaxed) {
            return None;
        }
        let c = n % channels;
        let (s, h) = &mut filters[c];
        let x = if x.is_finite() { x as f64 } else { 0. };
        peak = peak.max(x.abs());
        let y = h.sample(s.sample(x));
        let weight = if channels >= 6 && c == 3 {
            0.
        } else if channels >= 5 && c >= channels.min(6) - 2 {
            1.41
        } else {
            1.
        };
        sums[section % 4] += weight * y * y;
        n += 1;
        if n % step == 0 {
            section += 1;
            if section >= 4 {
                add(sums.iter().sum::<f64>() * channels as f64 / (4 * step) as f64)
            }
            sums[section % 4] = 0.
        }
    }
    if section < 4 && n > 0 {
        add(sums.iter().sum::<f64>() * channels as f64 / n as f64)
    }
    let mean = |from: usize| {
        let (e, n) = bins.iter().skip(from).fold((0., 0u64), |(a, b), &(x, y)| (a + x, b + y));
        e / n.max(1) as f64
    };
    let threshold = -0.691 + 10. * mean(0).log10() - 10.;
    let level = -0.691 + 10. * mean(((threshold + 70.) * 10.).round() as usize).log10();
    Some(gain(TARGET - level, Some(peak)))
}

/// O mixer soma as duas saídas já equalizadas, reamostradas e com o volume de cada
/// player. Dois blocos de 5 ms permitem antecipar o pico seguinte sem cortar a onda.
pub(crate) struct Protected<S> {
    src: S,
    data: Vec<f32>,
    next: Vec<f32>,
    pos: usize,
    limit: f32,
    gain: f32,
    slope: f32,
    release: f32,
    sides: usize,
}
impl<S: Source> Protected<S> {
    pub fn new(src: S) -> Self {
        let sides = src.channels().get() as usize;
        let rate = src.sample_rate().get() as usize;
        let len = (rate / 200).max(1) * sides;
        Self { src, data: vec![0.; len], next: vec![0.; len], pos: len, limit: 1., gain: 1., slope: 0., release: 1. / (rate as f32 * 0.15), sides }
    }
}
impl<S: Source> Iterator for Protected<S> {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        if self.pos == self.data.len() {
            std::mem::swap(&mut self.data, &mut self.next);
            let mut peak = 0.89f32;
            for v in &mut self.next {
                let x = self.src.next().unwrap_or_default();
                *v = if x.is_finite() { x } else { 0. };
                peak = peak.max(v.abs());
            }
            let current = self.limit;
            self.limit = 0.89 / peak;
            self.gain = self.gain.min(current);
            let target = current.min(self.limit);
            let frames = (self.data.len() / self.sides) as f32;
            self.slope = if target < self.gain { (target - self.gain) / frames } else { ((target - self.gain) / frames).min((1. - self.gain) * self.release) };
            self.pos = 0
        }
        if self.pos.is_multiple_of(self.sides) {
            self.gain = (self.gain + self.slope).clamp(0., 1.)
        }
        let x = self.data[self.pos] * self.gain;
        self.pos += 1;
        Some(x)
    }
}
impl<S: Source> Source for Protected<S> {
    fn current_span_len(&self) -> Option<usize> {
        None
    }
    fn sample_rate(&self) -> rodio::SampleRate {
        self.src.sample_rate()
    }
    fn channels(&self) -> rodio::ChannelCount {
        self.src.channels()
    }
    fn total_duration(&self) -> Option<Duration> {
        None
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use rodio::buffer::SamplesBuffer;
    fn source(data: Vec<f32>) -> SamplesBuffer {
        SamplesBuffer::new(2.try_into().unwrap(), 48000.try_into().unwrap(), data)
    }
    #[test]
    fn quiet_loud_and_silence() {
        let run = |amp: f32| measure(source((0..96000).map(|i| amp * (std::f32::consts::TAU * (i / 2) as f32 / 48.).sin()).collect()), &AtomicBool::new(true)).unwrap();
        assert!((run(0.05) / run(0.5) - 10.).abs() < 0.01);
        assert!((run(0.5) * 0.5 - 0.2).abs() < 0.005);
        assert_eq!(run(0.), 1.);
        assert_eq!(gain(f64::NAN, None), 1.);
        assert!(gain(15., Some(0.5)) <= 1.78);
        assert_eq!(measure(source(vec![1.; 2000]), &AtomicBool::new(false)), None);
    }
    #[test]
    fn after_sum_and_equalizer() {
        let eq = crate::eq::Eq::default();
        eq.set(true, &[12.; 10]);
        let mut filter = crate::eq::Shaper::new(eq);
        filter.refresh(48000, 2);
        let wave: Vec<_> = (0..96000).map(|i| filter.run(if i % 4800 == 0 { 7. } else { 2. * (i as f32 * 0.13).sin() })).collect();
        let (mix, output) = rodio::mixer::mixer(2.try_into().unwrap(), 48000.try_into().unwrap());
        for _ in 0..2 {
            mix.add(source(wave.clone()).amplify(0.707))
        }
        let peak = Protected::new(output).take(97000).map(f32::abs).fold(0., f32::max);
        assert!(peak > 0.8 && peak <= 0.891, "{peak}")
    }
}
