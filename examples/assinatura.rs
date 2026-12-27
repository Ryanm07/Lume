use std::{path::Path, sync::atomic::AtomicBool};
fn main() {
    for p in std::env::args_os().skip(1) {
        println!("{:?} {:?}", p, lume::planet::analyze(Path::new(&p), &AtomicBool::new(false)));
    }
}
