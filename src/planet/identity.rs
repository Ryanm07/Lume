//! Resumo por bandas, nunca armazena amostras. A edição conserva seu próprio id.
use super::Sound;
use crate::library;
use serde::{Deserialize, Serialize};
use std::{path::Path, sync::Mutex};

#[derive(Default, Serialize, Deserialize)]
pub(super) struct Print {
    pub ms: u64,
    blocks: Vec<[i16; 3]>,
    #[serde(skip)]
    sum: [f64; 3],
}
impl Print {
    pub fn push(&mut self, values: [f64; 3], n: u64, rate: u32, channels: usize) {
        for (s, x) in self.sum.iter_mut().zip(values) {
            *s += x
        }
        if n % (rate as u64 / 5).max(1).saturating_mul(channels as u64) == 0 {
            self.blocks.push(self.sum.map(|v| (40. * (v * 5. / (rate as f64 * channels as f64)).max(1e-8).log10()).round() as i16));
            self.sum = [0.; 3];
        }
    }
    // Aceita pequenas diferenças de padding e nível. Confere também divergências
    // locais para não juntar montagens de mesma duração com um trecho substituído.
    fn matches(&self, other: &Self) -> bool {
        if self.ms.abs_diff(other.ms) > 125 {
            return false;
        }
        let len = self.blocks.len().min(other.blocks.len());
        if len < 30 {
            return false;
        }
        let mut mean = [0.; 3];
        let mut variance = 0.;
        let mut last = 0;
        for (a, b) in self.blocks.iter().zip(&other.blocks) {
            for j in 0..3 {
                mean[j] += (a[j] as f64 - b[j] as f64) / len as f64
            }
            variance += (a[0] as f64 - last as f64).abs().min(40.);
            last = a[0];
        }
        if variance < 4. * len as f64 || mean.iter().any(|x| x.abs() > 32.) {
            return false;
        }
        let mut total = 0.;
        let mut run = 0;
        for (a, b) in self.blocks.iter().zip(&other.blocks) {
            let mut d = 0.;
            for j in 0..3 {
                d += (a[j] as f64 - b[j] as f64 - mean[j]).abs()
            }
            total += d.min(50.);
            run = if d > 32. { run + 1 } else { 0 };
            if run >= 3 {
                return false;
            }
        }
        total < 8. * len as f64
    }
}
#[derive(Serialize, Deserialize)]
struct Record {
    sound: Sound,
    print: Print,
}
static INDEX: Mutex<()> = Mutex::new(());
pub(super) fn resolve(dir: &Path, sound: Sound, print: Print) -> Sound {
    let _guard = INDEX.lock().unwrap_or_else(|p| p.into_inner());
    let seconds = print.ms / 1000;
    let bucket = |s: u64| dir.join("gravacoes").join(format!("{s}.json"));
    let mut found = None;
    let mut candidates = 0;
    let mut own = vec![];
    for sec in seconds.saturating_sub(1)..=seconds + 1 {
        let rows: Vec<Record> = library::load(&bucket(sec)).unwrap_or_default();
        for row in &rows {
            if row.sound.id == sound.id {
                return row.sound;
            }
            if print.matches(&row.print) {
                candidates += 1;
                found = Some(row.sound);
            }
        }
        if sec == seconds {
            own = rows
        }
    }
    if candidates == 1 && !dir.join(format!("{:016x}.json", sound.id)).exists() {
        return found.unwrap();
    }
    let mut sound = sound;
    // Um trecho em comum só transmite a família visual, nunca o histórico.
    if print.blocks.len() >= 40 {
        let prefix = Print { ms: 8000, blocks: print.blocks[..40].to_vec(), ..Default::default() };
        let path = dir.join("familias").join(format!("{}.json", (prefix.blocks.iter().map(|x| x[1] as i32 - x[0] as i32).sum::<i32>() / 240)));
        let mut heads: Vec<Record> = library::load(&path).unwrap_or_default();
        if let Some(row) = heads.iter().find(|x| prefix.matches(&x.print)) {
            sound.family = row.sound.id
        } else {
            heads.push(Record { sound, print: prefix });
            let _ = library::store(&path, &heads);
        }
    }
    own.push(Record { sound, print });
    let _ = library::store(&bucket(seconds), &own);
    sound
}
#[test]
fn no_ambiguous_or_edited_recordings() {
    let mut a = Print { ms: 12000, blocks: (0..60).map(|i| [-100 - i % 4 * 8, -120, -160]).collect(), ..Default::default() };
    let mut b = Print { ms: 12010, blocks: a.blocks.clone(), ..Default::default() };
    assert!(a.matches(&b));
    b.blocks[30..35].fill([-30, -30, -30]);
    assert!(!a.matches(&b));
    a.blocks.fill([-320; 3]);
    assert!(!a.matches(&a));
}
