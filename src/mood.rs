//! O quanto o Lume se mexe: nível de efeitos conforme o PC e a batida do que está tocando.
use crate::lang::{tr, trf};
use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering::Relaxed},
    },
    time::{Duration, Instant},
};
use windows::{
    Win32::{
        Media::Audio::{Endpoints::IAudioMeterInformation, IAudioSessionControl2, IAudioSessionManager2, IMMDeviceEnumerator, MMDeviceEnumerator, eMultimedia, eRender},
        System::{
            Com::{CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize},
            Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS},
            SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX},
        },
        UI::{
            Shell::{QUNS_BUSY, QUNS_RUNNING_D3D_FULL_SCREEN, SHQueryUserNotificationState},
            WindowsAndMessaging::{SPI_GETCLIENTAREAANIMATION, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW},
        },
    },
    core::{BOOL, Interface, Result},
};

#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub enum Level {
    Lean,
    Mid,
    Full,
}
impl Level {
    pub fn name(self) -> &'static str {
        match self {
            Level::Lean => tr("Leve"),
            Level::Mid => tr("Médio"),
            Level::Full => tr("Completo"),
        }
    }
}

/// Placa que desenha a janela, anotada quando ela abre.
#[derive(Clone, Default)]
pub struct Card {
    pub name: String,
    pub memory: u64,
    /// Sem placa utilizável: quem desenha é o processador.
    pub soft: bool,
}
pub static CARD: Mutex<Option<Card>> = Mutex::new(None);

pub struct Machine {
    pub card: Card,
    pub ram: u64,
    pub threads: usize,
    /// O Windows está com as animações desligadas.
    pub still: bool,
}
const GB: u64 = 1 << 30;
impl Machine {
    pub fn read() -> Self {
        let mut m = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
        let mut moves = BOOL(1);
        unsafe {
            let _ = GlobalMemoryStatusEx(&mut m);
            let _ = SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, Some((&raw mut moves).cast()), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0));
        }
        Self { card: CARD.lock().unwrap().clone().unwrap_or_default(), ram: m.ullTotalPhys, threads: std::thread::available_parallelism().map_or(1, |n| n.get()), still: !moves.as_bool() }
    }
    /// O nível que este PC leva com folga.
    pub fn level(&self, battery: bool) -> Level {
        // O Windows desconta da memória o que reserva para si: 8 GB aparecem como 7 e pouco.
        if self.card.soft || self.still || battery || self.ram < 7 * GB || self.threads <= 4 {
            Level::Lean
        } else if self.card.memory >= 3 * GB && self.ram >= 14 * GB && self.threads >= 8 {
            Level::Full
        } else {
            Level::Mid
        }
    }
    pub fn describe(&self) -> String {
        let card = if self.card.soft || self.card.name.is_empty() { tr("sem placa de vídeo") } else { &self.card.name };
        trf("{}, {} GB de memória", &[&card, &(self.ram.div_ceil(GB))])
    }
}
pub fn on_battery() -> bool {
    let mut s = SYSTEM_POWER_STATUS::default();
    unsafe { GetSystemPowerStatus(&mut s) }.is_ok() && s.ACLineStatus == 0
}
/// Há um jogo ou vídeo em tela cheia.
pub fn fullscreen() -> bool {
    unsafe { SHQueryUserNotificationState() }.is_ok_and(|s| s == QUNS_BUSY || s == QUNS_RUNNING_D3D_FULL_SCREEN)
}

/// Volume do som a cada instante, passado de quem ouve para quem desenha.
#[derive(Clone, Default)]
pub struct Loud(Arc<Heard>);
#[derive(Default)]
struct Heard {
    level: AtomicU32,
    /// As últimas amostras, só enquanto um medidor está na tela.
    ring: std::sync::OnceLock<Vec<AtomicU32>>,
    at: AtomicUsize,
    rate: AtomicU32,
    on: AtomicBool,
}
const RING: usize = 2048;
impl Loud {
    pub fn set(&self, x: f32) {
        self.0.level.store(x.to_bits(), Relaxed)
    }
    pub fn get(&self) -> f32 {
        f32::from_bits(self.0.level.load(Relaxed))
    }
    pub fn watch(&self, on: bool) {
        self.0.on.store(on, Relaxed)
    }
    pub fn watched(&self) -> bool {
        self.0.on.load(Relaxed)
    }
    pub fn push(&self, x: f32, rate: u32) {
        let ring = self.0.ring.get_or_init(|| (0..RING).map(|_| AtomicU32::new(0)).collect());
        ring[self.0.at.fetch_add(1, Relaxed) % RING].store(x.to_bits(), Relaxed);
        self.0.rate.store(rate, Relaxed)
    }
    /// Força de cada faixa, do grave ao agudo, de 0 a 1.
    pub fn bands(&self, out: &mut [f32]) {
        let Some(ring) = self.0.ring.get() else { return out.fill(0.) };
        let at = self.0.at.load(Relaxed);
        let samples: Vec<f32> = (0..RING).map(|i| f32::from_bits(ring[(at + i) % RING].load(Relaxed))).collect();
        spectrum(&samples, self.0.rate.load(Relaxed).max(8000) as f32, out)
    }
}
/// Separa o som em faixas com a transformada de Fourier.
fn spectrum(x: &[f32], rate: f32, out: &mut [f32]) {
    use std::f32::consts::{PI, TAU};
    let n = x.len();
    let bits = n.trailing_zeros();
    let (mut re, mut im) = (vec![0f32; n], vec![0f32; n]);
    for (i, v) in x.iter().enumerate() {
        re[i.reverse_bits() >> (usize::BITS - bits)] = v * (0.5 - 0.5 * (TAU * i as f32 / n as f32).cos())
    }
    let mut half = 1;
    while half < n {
        for k in 0..half {
            let (s, c) = (-PI * k as f32 / half as f32).sin_cos();
            for a in (k..n).step_by(half * 2) {
                let b = a + half;
                let (r, i) = (re[b] * c - im[b] * s, re[b] * s + im[b] * c);
                (re[b], im[b]) = (re[a] - r, im[a] - i);
                re[a] += r;
                im[a] += i
            }
        }
        half *= 2
    }
    let hz = |k: f32| 45. * (13_000f32.min(rate * 0.45) / 45.).powf(k);
    let count = out.len() as f32;
    for (i, o) in out.iter_mut().enumerate() {
        let bin = |k: f32| (hz(k / count) * n as f32 / rate).clamp(1., n as f32 / 2. - 2.);
        let (a, b) = (bin(i as f32), bin(i as f32 + 1.));
        let force = |j: usize| re[j].hypot(im[j]);
        let top = if b - a < 1.5 {
            // No grave, várias faixas dividem o mesmo ponto da conta: vale o meio-termo entre os vizinhos.
            let c = (a + b) / 2.;
            force(c as usize) * (1. - c.fract()) + force(c as usize + 1) * c.fract()
        } else {
            (a as usize..=b as usize).map(force).fold(0f32, f32::max)
        } * 4.
            / n as f32;
        // Os agudos têm menos força por natureza: sobem um pouco para aparecer.
        *o = ((20. * top.max(1e-6).log10() + 58. + 14. * i as f32 / count) / 58.).clamp(0., 1.)
    }
}

/// Lê no Windows o medidor de volume do player do YouTube, o mesmo do Misturador de Volume. Só o número, nunca o som.
pub struct Meter {
    pub pid: u32,
    loud: Loud,
    found: Arc<AtomicBool>,
    stop: Arc<AtomicBool>,
}
impl Meter {
    pub fn new(pid: u32) -> Self {
        let m = Self { pid, loud: Loud::default(), found: Default::default(), stop: Default::default() };
        let (loud, found, stop) = (m.loud.clone(), m.found.clone(), m.stop.clone());
        std::thread::spawn(move || unsafe {
            if CoInitializeEx(None, COINIT_MULTITHREADED).is_err() {
                return;
            }
            while !stop.load(Relaxed) {
                let meter = session(pid).ok().flatten();
                found.store(meter.is_some(), Relaxed);
                let Some(meter) = meter else {
                    std::thread::sleep(Duration::from_millis(700));
                    continue;
                };
                // Muda de aparelho ou de sessão: silêncio por muito tempo pede nova procura.
                let mut heard = Instant::now();
                while !stop.load(Relaxed) && heard.elapsed() < Duration::from_secs(3) {
                    let Ok(x) = meter.GetPeakValue() else { break };
                    if x > 0. {
                        heard = Instant::now()
                    }
                    loud.set(x.max(loud.get() * 0.75));
                    std::thread::sleep(Duration::from_millis(16))
                }
            }
            CoUninitialize()
        });
        m
    }
    pub fn get(&self) -> Option<f32> {
        self.found.load(Relaxed).then(|| self.loud.get())
    }
}
impl Drop for Meter {
    fn drop(&mut self) {
        self.stop.store(true, Relaxed)
    }
}
/// Processo, nome e volume de cada programa com som, para diagnóstico.
pub fn sessions() -> Result<Vec<(u32, String, f32)>> {
    unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
        let all: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let manager: IAudioSessionManager2 = all.GetDefaultAudioEndpoint(eRender, eMultimedia)?.Activate(CLSCTX_ALL, None)?;
        let list = manager.GetSessionEnumerator()?;
        (0..list.GetCount()?)
            .map(|i| {
                let s: IAudioSessionControl2 = list.GetSession(i)?.cast()?;
                let id = s.GetSessionIdentifier()?;
                let name = id.to_string().unwrap_or_default();
                windows::Win32::System::Com::CoTaskMemFree(Some(id.0.cast()));
                let name = name.rsplit('\\').next().unwrap_or_default().split('%').next().unwrap_or_default().to_owned();
                Ok((s.GetProcessId()?, name, s.cast::<IAudioMeterInformation>()?.GetPeakValue()?))
            })
            .collect()
    }
}
unsafe fn session(pid: u32) -> Result<Option<IAudioMeterInformation>> {
    unsafe {
        let all: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let manager: IAudioSessionManager2 = all.GetDefaultAudioEndpoint(eRender, eMultimedia)?.Activate(CLSCTX_ALL, None)?;
        let list = manager.GetSessionEnumerator()?;
        for i in 0..list.GetCount()? {
            let s: IAudioSessionControl2 = list.GetSession(i)?.cast()?;
            if s.GetProcessId().is_ok_and(|p| p == pid) {
                return Ok(Some(s.cast()?));
            }
        }
        Ok(None)
    }
}

/// Transforma o volume em batida: 0 no trecho calmo, 1 no mais forte dos últimos segundos.
#[derive(Default)]
pub struct Pulse {
    low: f32,
    high: f32,
    pub now: f32,
}
impl Pulse {
    /// `level` vazio: não há como medir, e a luz só respira devagar.
    pub fn feed(&mut self, level: Option<f32>, dt: f32, time: f64) {
        let goal = match level {
            Some(x) => {
                // Os dois limites se aproximam aos poucos: funciona em qualquer volume.
                self.high = x.max(self.high + (x - self.high) * (dt / 4.).min(1.));
                self.low = x.min(self.low + (x - self.low) * (dt / 2.).min(1.));
                let span = self.high - self.low;
                if self.high < 0.004 { 0. } else { ((x - self.low) / span.max(self.high * 0.2)).clamp(0., 1.) }
            }
            None => 0.3 + 0.3 * (time * 1.4).sin() as f32,
        };
        // Sobe rápido e desce devagar.
        let speed = if goal > self.now { 22. } else { 5. };
        self.now += (goal - self.now) * (1. - (-dt * speed).exp())
    }
    pub fn rest(&mut self, dt: f32) {
        self.now *= (-dt * 5.).exp();
        if self.now < 0.01 {
            self.now = 0.
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn pc(memory: u64, ram: u64, threads: usize) -> Machine {
        Machine { card: Card { name: "x".into(), memory, soft: false }, ram, threads, still: false }
    }
    #[test]
    fn levels() {
        let good = pc(8 * GB, 32 * GB, 16);
        assert_eq!(good.level(false), Level::Full);
        assert_eq!(good.level(true), Level::Lean);
        assert_eq!(pc(GB / 8, 16 * GB, 12).level(false), Level::Mid);
        assert_eq!(pc(8 * GB, 8 * GB - 200_000_000, 12).level(false), Level::Mid);
        assert_eq!(pc(GB / 8, 4 * GB, 4).level(false), Level::Lean);
        let mut m = pc(8 * GB, 32 * GB, 16);
        m.card.soft = true;
        assert_eq!(m.level(false), Level::Lean);
    }
    #[test]
    fn spectrum_finds_the_note() {
        for (hz, low, high) in [(60., 0, 3), (1000., 15, 18), (8000., 28, 30)] {
            let l = Loud::default();
            for i in 0..RING * 2 {
                l.push((std::f32::consts::TAU * hz * i as f32 / 48000.).sin() * 0.5, 48000)
            }
            let mut b = [0f32; 32];
            l.bands(&mut b);
            let top = (0..32).max_by(|a, c| b[*a].total_cmp(&b[*c])).unwrap();
            assert!((low..=high).contains(&top) && b[top] > 0.8, "{hz}: faixa {top}, {b:?}");
            assert!(b.iter().enumerate().filter(|x| x.0.abs_diff(top) > 5).all(|x| *x.1 < 0.35), "{hz}: {b:?}")
        }
    }
    #[test]
    fn pulse_follows_beats_at_any_volume() {
        for volume in [1., 0.05] {
            let mut p = Pulse::default();
            let (mut top, mut floor) = (0f32, 1f32);
            for i in 0..600 {
                let beat = if i % 30 < 5 { 1. } else { 0.35 };
                p.feed(Some(beat * volume), 1. / 60., 0.);
                if i > 300 {
                    top = top.max(p.now);
                    floor = floor.min(p.now)
                }
            }
            assert!(top > 0.6 && floor < 0.35, "{volume}: {floor} a {top}");
            for _ in 0..200 {
                p.feed(Some(0.), 1. / 60., 0.)
            }
            assert!(p.now < 0.1)
        }
    }
}
