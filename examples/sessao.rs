//! Lê o título da sessão do Lume no Windows, manda "próxima" e lê de novo. Não toca em outras sessões.
use lume::remote::OWN_ID;
use std::{thread::sleep, time::Duration};
use windows::{
    Media::Control::GlobalSystemMediaTransportControlsSessionManager as Manager,
    Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize},
};
fn main() {
    unsafe { RoInitialize(RO_INIT_MULTITHREADED).unwrap() };
    let m = Manager::RequestAsync().unwrap().join().unwrap();
    let list = m.GetSessions().unwrap();
    let Some(s) = (0..list.Size().unwrap()).map(|i| list.GetAt(i).unwrap()).find(|s| s.SourceAppUserModelId().unwrap() == OWN_ID) else {
        println!("sem sessão do Lume");
        return;
    };
    let title = || s.TryGetMediaPropertiesAsync().unwrap().join().unwrap().Title().unwrap().to_string_lossy();
    println!("antes: {}", title());
    println!("aceitou: {}", s.TrySkipNextAsync().unwrap().join().unwrap());
    sleep(Duration::from_secs(2));
    println!("depois: {}", title());
}
