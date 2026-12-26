//! Equalizador de dez faixas. Desligado, o som passa intacto.
use std::{
    f64::consts::TAU,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU32, Ordering::Relaxed},
    },
};

pub const BANDS: [f32; 10] = [31., 62., 125., 250., 500., 1000., 2000., 4000., 8000., 16000.];
/// Quanto cada faixa pode subir ou descer, em dB.
pub const REACH: f32 = 12.;
const Q: f64 = 1.41;
pub type Gains = [f32; 10];

pub const PRESETS: [(&str, Gains); 9] = [
    ("Reto", [0.; 10]),
    ("Grave forte", [7., 6., 4.5, 2., 0., 0., 0., 0., 0., 0.]),
    ("Voz", [-3., -2., -1., 1., 3., 4., 3.5, 2., 0., -1.]),
    ("Brilho", [0., 0., 0., 0., 0., 0.5, 2., 4., 5.5, 6.]),
    ("Rock", [4.5, 3.5, 2., 0., -1., -0.5, 1.5, 3., 4., 4.]),
    ("Eletrônica", [6., 5., 2., 0., -2., 0., 1., 2.5, 4., 5.]),
    ("Funk e rap", [7., 6.5, 3., 1.5, -1., -0.5, 1., 1.5, 2., 3.]),
    ("Acústico", [2., 2., 1., 0., 1., 1., 2., 2.5, 2., 1.]),
    ("Noite", [-5., -4., -2., 0., 1.5, 2., 1.5, 0., -2., -4.]),
];

/// Arruma o que veio do arquivo de preferências.
pub fn gains(v: &[f32]) -> Gains {
    std::array::from_fn(|i| v.get(i).copied().filter(|x| x.is_finite()).unwrap_or(0.).clamp(-REACH, REACH))
}

/// Filtro de pico, o mesmo cálculo que os navegadores usam.
#[derive(Clone, Copy, Default)]
struct Peak {
    b: [f64; 3],
    a: [f64; 2],
}
impl Peak {
    fn new(freq: f64, gain: f64, rate: f64) -> Self {
        let (w, amp) = (TAU * freq / rate, 10f64.powf(gain / 40.));
        let alpha = w.sin() / (2. * Q);
        let a0 = 1. + alpha / amp;
        Self { b: [(1. + alpha * amp) / a0, -2. * w.cos() / a0, (1. - alpha * amp) / a0], a: [-2. * w.cos() / a0, (1. - alpha / amp) / a0] }
    }
    /// Quanto o filtro muda uma frequência.
    fn power(&self, freq: f64, rate: f64) -> f64 {
        let w = TAU * freq / rate;
        let size = |c: [f64; 3]| (c[0] + c[1] * w.cos() + c[2] * (2. * w).cos()).powi(2) + (c[1] * w.sin() + c[2] * (2. * w).sin()).powi(2);
        size(self.b) / size([1., self.a[0], self.a[1]])
    }
}
fn filters(g: &Gains, rate: f64) -> [Option<Peak>; 10] {
    // Faixas acima do que o arquivo guarda ficam de fora.
    std::array::from_fn(|i| (g[i] != 0. && (BANDS[i] as f64) < rate * 0.45).then(|| Peak::new(BANDS[i] as f64, g[i] as f64, rate)))
}
/// Ganho em dB numa frequência, com todas as faixas somadas.
pub fn curve(g: &Gains, freq: f32) -> f32 {
    let p: f64 = filters(g, 48000.).iter().flatten().map(|f| f.power(freq as f64, 48000.)).product();
    (10. * p.log10()) as f32
}
/// Volume que evita estourar: desce o tanto que a curva sobe.
pub fn guard(g: &Gains) -> f32 {
    let top = (0..=120).map(|k| curve(g, 20. * 1000f32.powf(k as f32 / 120.))).fold(0f32, f32::max);
    10f32.powf(-top / 20.)
}

#[derive(Default)]
struct Shared {
    on: AtomicBool,
    gains: [AtomicU32; 10],
    guard: AtomicU32,
    version: AtomicU32,
}
/// Botões do equalizador, lidos pela música que está tocando.
#[derive(Clone, Default)]
pub struct Eq(Arc<Shared>);
impl Eq {
    pub fn set(&self, on: bool, g: &Gains) {
        for (a, x) in self.0.gains.iter().zip(g) {
            a.store(x.to_bits(), Relaxed)
        }
        self.0.guard.store(guard(g).to_bits(), Relaxed);
        self.0.on.store(on && g.iter().any(|x| *x != 0.), Relaxed);
        self.0.version.fetch_add(1, std::sync::atomic::Ordering::Release);
    }
}

/// O equalizador dentro de uma música.
pub struct Shaper {
    eq: Eq,
    seen: Option<(u32, u32, usize)>,
    on: bool,
    /// Sobe e desce aos poucos, para ligar sem estalo.
    wet: f64,
    guard: f64,
    goal: f64,
    filters: [Option<Peak>; 10],
    state: Vec<[[f64; 2]; 10]>,
    channel: usize,
    pace: f64,
}
impl Shaper {
    pub fn new(eq: Eq) -> Self {
        let on = eq.0.on.load(Relaxed);
        Self { eq, seen: None, on, wet: on as u8 as f64, guard: 0., goal: 1., filters: [None; 10], state: vec![], channel: 0, pace: 0. }
    }
    /// Confere os botões. Basta chamar algumas dezenas de vezes por segundo, no começo de um quadro.
    pub fn refresh(&mut self, rate: u32, channels: usize) {
        let now = (self.eq.0.version.load(std::sync::atomic::Ordering::Acquire), rate, channels);
        if self.seen == Some(now) {
            return;
        }
        if self.state.len() != channels || self.seen.is_some_and(|s| s.1 != rate) {
            self.state = vec![Default::default(); channels];
            self.channel = 0
        }
        self.on = self.eq.0.on.load(Relaxed);
        let g: Gains = std::array::from_fn(|i| f32::from_bits(self.eq.0.gains[i].load(Relaxed)));
        self.filters = filters(&g, rate as f64);
        self.goal = f32::from_bits(self.eq.0.guard.load(Relaxed)) as f64;
        if self.seen.is_none() {
            self.guard = self.goal
        }
        // Cerca de 20 ms para chegar ao novo valor.
        self.pace = 1. - (-1. / (0.02 * rate as f64 * channels.max(1) as f64)).exp();
        self.seen = Some(now)
    }
    pub fn run(&mut self, x: f32) -> f32 {
        if !self.on && self.wet == 0. {
            return x;
        }
        let sides = self.state.len();
        let Some(state) = self.state.get_mut(self.channel) else { return x };
        self.channel = (self.channel + 1) % sides;
        self.guard += (self.goal - self.guard) * self.pace;
        self.wet += (self.on as u8 as f64 - self.wet) * self.pace;
        if !self.on && self.wet < 1e-4 {
            self.wet = 0.;
            self.channel = 0;
            self.state.fill(Default::default());
            return x;
        }
        let mut y = x as f64;
        for (f, s) in self.filters.iter().zip(state) {
            if let Some(f) = f {
                let out = f.b[0] * y + s[0];
                s[0] = f.b[1] * y - f.a[0] * out + s[1] + 1e-25;
                s[1] = f.b[2] * y - f.a[1] * out;
                y = out
            }
        }
        (x as f64 + (y * self.guard - x as f64) * self.wet) as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn level(eq: &Eq, freq: f32, rate: u32) -> f32 {
        let mut s = Shaper::new(eq.clone());
        let (mut top, n) = (0f32, rate as usize);
        for i in 0..n {
            if i % 800 == 0 {
                s.refresh(rate, 2)
            }
            let x = (std::f32::consts::TAU * freq * i as f32 / rate as f32).sin() * 0.5;
            let (l, r) = (s.run(x), s.run(0.));
            assert!(r.abs() < 1e-20, "o outro lado fica quieto");
            if i > n / 2 {
                top = top.max(l.abs())
            }
        }
        20. * (top / 0.5).log10()
    }
    #[test]
    fn bands_do_what_they_say() {
        let eq = Eq::default();
        // Desligado: nem um bit muda.
        let mut s = Shaper::new(eq.clone());
        s.refresh(44100, 2);
        for i in 0..1000 {
            let x = (i as f32 * 0.37).sin();
            assert_eq!(s.run(x).to_bits(), x.to_bits())
        }
        for rate in [44100, 48000, 96000] {
            for (n, up) in [(1, 6.), (5, -9.), (7, 12.)] {
                let mut g = [0.; 10];
                g[n] = up;
                eq.set(true, &g);
                let (at, far) = (level(&eq, BANDS[n], rate), level(&eq, if n > 4 { 80. } else { 9000. }, rate));
                let low = -up.max(0.);
                assert!((at - (up + low)).abs() < 0.4, "{rate} {n}: {at}");
                assert!((far - low).abs() < 0.5, "{rate} {n} longe: {far}")
            }
        }
        // Nada estoura, nem com tudo no máximo.
        for g in PRESETS.iter().map(|p| p.1).chain([[12.; 10]]) {
            eq.set(true, &g);
            for f in [31., 62., 100., 1000., 3000., 9000.] {
                assert!(level(&eq, f, 48000) < 0.1)
            }
        }
        // Um arquivo de 22 kHz não tem a faixa de 16 kHz.
        eq.set(true, &[6.; 10]);
        assert!(level(&eq, 1000., 22050).is_finite());
        assert_eq!(gains(&[f32::NAN, 40., -40.])[..4], [0., 12., -12., 0.])
    }
}
