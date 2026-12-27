//! Assinatura do PCM e evolução local. Nunca depende do nome, das tags ou do volume de saída.
pub mod history;
mod identity;
use crate::engine;
use rodio::Source;
use serde::{Deserialize, Serialize};
use std::{
    path::Path,
    sync::atomic::{AtomicBool, Ordering::Relaxed},
};

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq)]
pub struct Sound {
    pub id: u64,
    pub bass: f32,
    pub air: f32,
    pub power: f32,
    pub rhythm: f32,
    pub change: f32,
    pub tone: f32,
    pub dynamics: f32,
    pub width: f32,
    pub pulse: f32,
    #[serde(default)]
    pub family: u64,
}
pub fn analyze(path: &Path, stop: &AtomicBool) -> Option<Sound> {
    let src = engine::decode(path).ok()?;
    measure(src, stop)
}
fn measure(src: impl Source, stop: &AtomicBool) -> Option<Sound> {
    scan(src, stop, &mut identity::Print::default())
}
fn scan(src: impl Source, stop: &AtomicBool, print: &mut identity::Print) -> Option<Sound> {
    let rate = src.sample_rate().get();
    let channels = src.channels().get() as usize;
    let frame = (rate as usize / 50).max(1) * channels;
    let mut state = vec![[0f64; 3]; channels];
    let filter = |hz: f64| 1. - (-std::f64::consts::TAU * hz / rate as f64).exp();
    let (l, h) = (filter(150.), filter(2800.));
    let mut id = 0xcbf29ce484222325u64 ^ ((rate as u64) << 16) ^ channels as u64;
    let (mut low, mut high, mut energy, mut crossings) = (0., 0., 0., 0u64);
    let (mut sum, mut last, mut total, mut steps, mut attacks, mut block) = (0., 0., 0., 0u64, 0u64, 0.);
    // Variação de intensidade e regularidade dos ataques, em janelas de 20 ms.
    let mut history = [0f64; 64];
    let mut lag = [0f64; 64];
    let (mut side, mut first, mut squares, mut flux2) = (0., 0., 0., 0.);
    let mut n = 0u64;
    for sample in src {
        if n % 8192 == 0 && stop.load(Relaxed) {
            return None;
        }
        let x = if sample.is_finite() { sample.clamp(-1., 1.) as f64 } else { 0. };
        id = (id ^ (sample.to_bits() as u64)).wrapping_mul(1099511628211);
        let [a, b, old] = &mut state[(n % channels as u64) as usize];
        *a += l * (x - *a);
        *b += h * (x - *b);
        low += *a * *a;
        high += (x - *b).powi(2);
        if x * *old < 0. && (x - *old).abs() > 0.001 {
            crossings += 1
        }
        *old = x;
        if channels >= 2 {
            match n % channels as u64 {
                0 => first = x,
                1 => side += (first - x) * (first - x),
                _ => {}
            }
        }
        energy += x * x;
        block += x * x;
        n += 1;
        print.push([x * x, *a * *a, (x - *b).powi(2)], n, rate, channels);
        if n % frame as u64 == 0 {
            let rms = (block / frame as f64).sqrt();
            if rms > last * 1.38 + 0.009 {
                attacks += 1
            }
            let onset = (rms - last).max(0.);
            let at = steps as usize;
            for j in 14..51 {
                lag[j] += onset * history[(at + 64 - j) % 64];
            }
            history[at % 64] = onset;
            flux2 += onset * onset;
            squares += rms * rms;
            sum += rms;
            total += (rms - last).abs();
            last = rms;
            block = 0.;
            steps += 1;
        }
    }
    if n == 0 {
        return None;
    }
    let e = energy.max(1e-12);
    print.ms = n * 1000 / rate as u64 / channels as u64;
    Some(Sound {
        id,
        family: 0,
        dynamics: (squares * steps as f64 / sum.max(1e-12).powi(2) - 1.).max(0.).sqrt() as f32,
        width: (side / (2. * e)).sqrt() as f32,
        pulse: (lag.into_iter().fold(0., f64::max) / flux2.max(1e-12)) as f32,
        bass: (low / e).sqrt() as f32,
        air: (high / e).sqrt() as f32,
        power: (energy / n as f64).sqrt() as f32,
        rhythm: attacks as f32 / steps.max(1) as f32 * 50.,
        change: (total / sum.max(1e-9)) as f32,
        tone: (crossings as f64 * rate as f64 / n as f64 / 2000.) as f32,
    })
}

#[derive(Default, Clone, Copy, Serialize, Deserialize, Debug)]
pub struct Life {
    pub heard: f64,
    pub last: u64,
    pub frost: f32,
}
impl Life {
    pub fn ice(self, now: u64) -> f32 {
        if self.last == 0 {
            return 0.;
        }
        (self.frost + now.saturating_sub(self.last.saturating_add(7 * 86400)) as f32 / (30. * 86400.)).clamp(0., 1.)
    }
    pub fn grow(&mut self, now: u64, seconds: f32) {
        self.frost = (self.ice(now) - seconds / 120.).max(0.);
        self.last = now;
        self.heard += seconds as f64;
    }
    pub fn age(self) -> f32 {
        (1. - (-self.heard / 1200.).exp()) as f32
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stable_and_sensitive() {
        let read = |v: f32| {
            let src = rodio::buffer::SamplesBuffer::new(1.try_into().unwrap(), 8000.try_into().unwrap(), (0..8000).map(|i| (i as f32 * v).sin()).collect::<Vec<_>>());
            measure(src, &AtomicBool::new(false)).unwrap()
        };
        let deep = read(0.04);
        assert_eq!(deep, read(0.04));
        let bright = read(2.);
        assert_ne!(bright.id, deep.id);
        assert!(deep.bass > bright.bass && bright.air > deep.air);
    }
    #[test]
    fn cancellation_and_empty() {
        for n in [0, 16000] {
            let src = rodio::buffer::SamplesBuffer::new(1.try_into().unwrap(), 8000.try_into().unwrap(), vec![0.; n]);
            assert!(measure(src, &AtomicBool::new(true)).is_none());
        }
    }
    #[test]
    fn seasons() {
        let mut l = Life::default();
        l.grow(1, 1800.);
        let later = 40 * 86400;
        assert_eq!(l.ice(later), 1.);
        l.grow(later, 60.);
        assert_eq!(l.ice(later), 0.5);
        assert!(l.age() > 0.75)
    }
    #[test]
    fn silence_and_short() {
        for n in [1, 8000] {
            let s = rodio::buffer::SamplesBuffer::new(1.try_into().unwrap(), 8000.try_into().unwrap(), vec![0.; n]);
            let p = measure(s, &AtomicBool::new(false)).unwrap();
            assert_eq!(p.power, 0.);
            assert!(p.change.is_finite());
        }
    }
}

/// Vetores de quatro componentes na ordem do cbuffer World. A câmera é independente do relevo.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame(pub [[f32; 4]; 22]);

fn ramp(a: f32, b: f32, x: f32) -> f32 {
    let u = ((x - a) / (b - a)).clamp(0., 1.);
    u * u * (3. - 2. * u)
}
fn color(h: f32, s: f32) -> [f32; 4] {
    let channel = |k: f32| 1. - s + s * (((h * 6. + k).rem_euclid(6.) - 3.).abs() - 1.).clamp(0., 1.);
    [channel(0.), channel(4.), channel(2.), 1.]
}
struct Random(u64);
impl Random {
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (self.0 >> 40) as f32 / 16777216.
    }
}
impl Sound {
    /// Escalas contínuas das medidas por faixa, sem consultar catálogo, caminho ou estilo.
    #[allow(clippy::too_many_arguments)]
    pub fn frame(self, yaw: f32, pitch: f32, zoom: f32, time: f32, levels: [f32; 3], age: f32, ice: f32, low: bool) -> Frame {
        let mut rng = Random(if self.family != 0 { self.family } else { self.id });
        let mut r = || rng.next();
        let bass = ramp(0.47, 0.88, self.bass);
        let bright = ramp(0.066, 0.32, self.air);
        let power = ramp(0.14, 0.45, self.power);
        let attacks = ramp(0.35, 5.2, self.rhythm);
        let movement = ramp(0.07, 0.23, self.change);
        let tone = ramp(0.28, 1.85, self.tone);
        let space = ramp(0.12, 0.55, self.width);
        let swing = ramp(0.18, 0.6, self.dynamics);
        let pulse = ramp(0.32, 0.85, self.pulse);
        let dark = ramp(0.46, 0.94, bass * 0.56 + (1. - tone) * 0.26 + (1. - bright) * 0.18);
        let fire = ramp(0.45, 0.9, power * 0.36 + bass * 0.21 + movement * 0.25 + pulse * 0.18) * (1. - dark * (1. - attacks) * 0.98);
        let storm = (dark * 0.88 + space * 0.35 + movement * 0.3 - fire * 0.55).clamp(0., 1.);
        let wet = (0.82 + space * 0.43 + bright * 0.37 + movement * 0.22 - 0.66 * pulse - 0.42 * power - 0.29 * bass + 0.48 * (1. - attacks) + 0.37 * attacks * movement + 0.34 * (r() - 0.5)).clamp(0., 1.);
        let relief = (0.13 + 0.49 * pulse + 0.37 * dark + 0.27 * swing + 0.4 * (1. - wet) - 0.47 * movement + 0.25 * (r() - 0.5)).clamp(0., 1.);
        let sea = 0.37 + 0.235 * wet + 0.085 * fire;
        let snow = (0.06 + 0.35 * space + 0.36 * (1. - power) + 0.24 * relief - 0.45 * fire - 0.25 * movement).clamp(0., 1.);
        let clouds = (0.17 + 0.38 * bright + 0.35 * storm + 0.23 * space - 0.45 * fire + 0.29 * r()).clamp(0., 1.);
        let aurora = ramp(0.79, 0.95, ((self.id >> 10) % 1000) as f32 / 1000.) * (0.1 + 0.57 * (1. - attacks) + 0.38 * bright + 0.26 * space - 0.54 * fire).clamp(0., 1.);
        let ring = ramp(0.47, 0.72, 0.32 * pulse + 0.24 * movement + 0.13 * tone + 0.45 * r());
        let tilt = (r() - 0.5) * 1.72;
        let flatten = 0.13 + 0.45 * r();
        let inner = 1.16 + 0.25 * r();
        let outer = inner + 0.11 + 0.33 * r() + 0.16 * fire;
        let span = outer * tilt.sin().hypot(flatten * tilt.cos());
        let scale = (0.76 - 0.075 * relief).min(0.93 / (1. + ramp(0., 0.18, ring) * (span - 1.).max(0.)));
        let mut v = [[0.; 4]; 22];
        v[0] = [0., scale * zoom, yaw, pitch];
        v[1] = [time, aurora, (self.id % 64001) as f32 / 1000., (!low) as u8 as f32];
        v[2] = [levels[0], levels[1], levels[2], age];
        v[3] = [ice, power, attacks, tone];
        v[4] = [bass, bright, movement, ((self.id >> 32) % 64001) as f32 / 1000.];
        v[5] = [sea, relief, fire, storm];
        v[6] = [snow, clouds, 0.55 + 0.48 * space + 0.41 * r(), 0.7 + 1.85 * r() + 0.85 * movement];
        v[7] = [tilt, flatten, inner, outer];
        v[8] = [ring, 1. + (r() * 3.9).floor(), (r() - 0.5) * 1.3, (r() - 0.5) * 1.36];
        let hue = 0.53 + 0.22 * dark + 0.23 * tone - 0.36 * movement - 0.18 * pulse + 0.16 * space + 0.39 * (r() - 0.5);
        let warm = (fire + attacks * movement * 0.87).min(1.);
        let mut sky = color(if hue < 0.43 { 0.055 + 0.14 * hue } else { hue.min(0.635) }, 0.36 + 0.36 * r());
        let amber = color(0.024 + 0.105 * (1. - fire), 0.7 + 0.25 * fire);
        for i in 0..3 {
            sky[i] += warm * (amber[i] - sky[i]);
        }
        v[9] = sky;
        v[10] = color(0.49 + 0.05 * dark + 0.045 * tone - 0.03 * movement + 0.136 * (r() - 0.5), 0.84);
        v[11] = color(0.075 + 0.12 * wet - 0.04 * bright + 0.045 * swing + 0.084 * (r() - 0.5), 0.36 + 0.38 * r());
        let count = (0.1 + 2.5 * dark + 1.6 * fire + 2.2 * relief + 2.3 * r()).floor().min(5.) as usize;
        let phase = 6.28 * r();
        for i in 0..count {
            let lon = phase + 2.4 * i as f32 + r() * 0.8;
            let y = (r() - 0.5) * 1.82;
            let x = (1. - y * y).sqrt();
            v[12 + i] = [x * lon.sin(), y, x * lon.cos(), 0.12 + r() * 0.32];
        }
        let moons = ((r() * 3.4 + 1.25 * space + 0.45 * swing).floor() as usize).min(4);
        for i in 0..moons {
            v[17 + i] = [phase + i as f32 * 2.4 + r(), 0.04 + 0.095 * r(), 1.31 + 0.39 * r(), (r() - 0.5) * 2.8];
        }
        // Regimes de vento, orientação dos continentes e cor mineral.
        v[21] = [1., (r() * 0.75 + 0.45 * storm - 0.2 * pulse).clamp(0., 1.), (r() - 0.5) * 2.8, r()];
        Frame(v)
    }
}
#[test]
fn continuous_world() {
    let s = Sound { id: 87, family: 0, bass: 0.72, air: 0.18, power: 0.35, rhythm: 2.7, change: 0.15, tone: 0.9, dynamics: 0.4, width: 0.24, pulse: 0.52 };
    let make = |s: Sound| s.frame(0., 0., 1., 0., [0.; 3], 1., 0., false).0;
    let a = make(s);
    assert_eq!(a, make(s));
    let b = make(Sound { id: 89, ..s });
    assert_ne!(a[7], b[7]);
    assert_ne!(a[12], b[12]);
    assert_ne!(a[10], b[10]);
    let c = make(Sound { bass: 0.721, ..s });
    assert_ne!(a[5], c[5]);
    assert!(a[5].iter().zip(c[5]).all(|(m, n)| (m - n).abs() < 0.01));
}
