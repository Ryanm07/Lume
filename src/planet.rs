//! Assinatura do PCM e evolução local. Nunca depende do nome, das tags ou do volume de saída.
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
}
pub fn analyze(path: &Path, stop: &AtomicBool) -> Option<Sound> {
    let src = engine::decode(path).ok()?;
    measure(src, stop)
}
fn measure(src: impl Source, stop: &AtomicBool) -> Option<Sound> {
    let rate = src.sample_rate().get();
    let channels = src.channels().get() as usize;
    let frame = (rate as usize / 50).max(1) * channels;
    let mut state = vec![[0f64; 3]; channels];
    let filter = |hz: f64| 1. - (-std::f64::consts::TAU * hz / rate as f64).exp();
    let (l, h) = (filter(150.), filter(2800.));
    let mut id = 0xcbf29ce484222325u64 ^ ((rate as u64) << 16) ^ channels as u64;
    let (mut low, mut high, mut energy, mut crossings) = (0., 0., 0., 0u64);
    let (mut sum, mut last, mut total, mut steps, mut attacks, mut block) = (0., 0., 0., 0u64, 0u64, 0.);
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
        energy += x * x;
        block += x * x;
        n += 1;
        if n % frame as u64 == 0 {
            let rms = (block / frame as f64).sqrt();
            if rms > last * 1.38 + 0.009 {
                attacks += 1
            }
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
    Some(Sound {
        id,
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

/// Cinco vetores de quatro componentes, alinhados como o cbuffer do HLSL.
#[derive(Clone, Copy)]
pub struct Frame(pub [[f32; 4]; 5]);
impl Sound {
    pub fn biome(self) -> u8 {
        if self.bass > 0.72 && self.rhythm + self.air * 9. > 3.5 {
            1
        } else if self.tone < 0.24 && self.bass > 0.65 {
            3
        } else if self.rhythm < 1.3 && self.change < 0.1 {
            0
        } else if self.air > 0.15 && self.rhythm > 3.3 {
            4
        } else {
            2
        }
    }
}
