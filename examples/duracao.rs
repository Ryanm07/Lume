//! Compara a duração anunciada, a das etiquetas, a contada amostra por amostra e o que sobra após um salto.
use rodio::Source;
use std::time::Duration;
fn main() {
    for a in std::env::args().skip(1) {
        let Ok(d) = lume::engine::decode(a.as_ref()) else {
            println!("sem áudio | {a}");
            continue;
        };
        let per_sec = d.sample_rate().get() as f32 * d.channels().get() as f32;
        let said = d.total_duration().map_or(-1., |x| x.as_secs_f32());
        let real = d.count() as f32 / per_sec;
        let size = std::fs::metadata(&a).unwrap().len();
        let tag = lume::tags::read(a.as_ref(), size, 1).map_or(-1., |m| m.secs);
        let mut d = lume::engine::decode(a.as_ref()).unwrap();
        let ok = d.try_seek(Duration::from_secs_f32(real * 0.75)).is_ok();
        println!("anunciada {said:.2} etiqueta {tag:.2} contada {real:.2} | salto {ok} para {:.2}, sobrou {:.2} (certo {:.2}) | {a}", real * 0.75, d.count() as f32 / per_sec, real * 0.25);
    }
}
