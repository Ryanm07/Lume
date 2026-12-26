//! Confere a classificação em pastas reais, somente leitura.
use lume::{classify::Group, scan::*};
use std::{collections::BTreeMap, sync::Arc, time::Instant};
fn main() {
    let roots: Vec<_> = std::env::args().skip(1).map(Into::into).collect();
    let p = Arc::new(Progress::default());
    let t = Instant::now();
    let v = scan(&roots, &[], &p).unwrap();
    println!("{} achados, {} lidos, {:.1}s", p.found.load(std::sync::atomic::Ordering::Relaxed), v.len(), t.elapsed().as_secs_f32());
    for g in [Group::Music, Group::Maybe, Group::Ignored] {
        let l: Vec<_> = v.iter().filter(|t| t.group == g && !t.twin).collect();
        println!("\n== {g:?}: {} (+{} cópias)", l.len(), v.iter().filter(|t| t.group == g && t.twin).count());
        let mut dirs: BTreeMap<_, Vec<_>> = BTreeMap::new();
        for t in &l {
            dirs.entry(t.meta.path.parent().unwrap()).or_default().push(t)
        }
        let mut dirs: Vec<_> = dirs.into_iter().collect();
        dirs.sort_by_key(|d| std::cmp::Reverse(d.1.len()));
        for (d, l) in dirs.iter().take(if g == Group::Ignored { 14 } else { 26 }) {
            let t = l[0];
            println!("{:4} {} | ex: {} [{} | {} | {:.0}s] {}", l.len(), d.display(), t.meta.path.file_name().unwrap().to_string_lossy(), t.meta.artist, t.meta.album, t.meta.secs, t.why);
        }
    }
}
