//! Mostra quem está com som no Windows e o volume de cada um, só lendo. Com um número de processo, acompanha a batida dele.
use lume::mood::{Meter, Pulse, sessions};
fn main() {
    for (pid, name, peak) in sessions().unwrap_or_default() {
        println!("{pid} {name} {peak:.3}")
    }
    let Some(pid) = std::env::args().nth(1).and_then(|p| p.parse().ok()) else { return };
    let (m, mut p) = (Meter::new(pid), Pulse::default());
    for i in 0..160 {
        std::thread::sleep(std::time::Duration::from_millis(33));
        p.feed(m.get(), 0.033, 0.);
        if i > 30 && i % 3 == 0 {
            print!("{:.2}/{:.2} ", m.get().unwrap_or(-1.), p.now)
        }
    }
    println!()
}
