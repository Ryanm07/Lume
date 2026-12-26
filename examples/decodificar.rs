//! Abre arquivos, confere amostras e salto. Não usa a saída de som.
use rodio::Source;
use std::time::{Duration, Instant};
fn main() {
    for a in std::env::args().skip(1) {
        let t = Instant::now();
        match lume::engine::decode(a.as_ref()) {
            Ok(mut d) => {
                let (hz, ch, secs) = (d.sample_rate(), d.channels(), d.total_duration());
                let peak = d.by_ref().take(400_000).fold(0f32, |m, x| m.max(x.abs()));
                let seek = d.try_seek(Duration::from_secs(20)).is_ok();
                let after = d.by_ref().take(200_000).fold(0f32, |m, x| m.max(x.abs()));
                println!("OK {hz}Hz {ch}ch {secs:?} pico {peak:.2} salto {seek} pico {after:.2} {:?} | {a}", t.elapsed())
            }
            Err(e) => println!("FALHA {e} | {a}"),
        }
    }
}
