//! Confere se uma tecla de mídia do Windows chega ao Lume. Só mexe na própria sessão.
use lume::{engine::Cmd, remote::OWN_ID, system};
use std::{sync::mpsc, time::Duration};
use windows::{
    Media::Control::GlobalSystemMediaTransportControlsSessionManager as Manager,
    Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize},
};
fn main() {
    unsafe { RoInitialize(RO_INIT_MULTITHREADED).unwrap() };
    system::identify();
    let (tx, rx) = mpsc::channel();
    let mut k = system::Keys::new(tx, || {}).expect("controles");
    k.update("Faixa do Lume", "Teste", "https://www.gstatic.com/images/branding/product/1x/youtube_music_96dp.png", true);
    std::thread::sleep(Duration::from_millis(1200));
    let m = Manager::RequestAsync().unwrap().join().unwrap();
    let list = m.GetSessions().unwrap();
    let mine = (0..list.Size().unwrap()).map(|i| list.GetAt(i).unwrap()).find(|s| s.SourceAppUserModelId().unwrap() == OWN_ID).expect("sessão do Lume");
    println!("titulo visto pelo Windows: {}", mine.TryGetMediaPropertiesAsync().unwrap().join().unwrap().Title().unwrap());
    let picture = mine.TryGetMediaPropertiesAsync().unwrap().join().unwrap().Thumbnail();
    println!("capa: {}", picture.is_ok_and(|p| p.OpenReadAsync().is_ok_and(|s| s.join().is_ok_and(|s| s.Size().is_ok_and(|n| n > 0)))));
    mine.TrySkipNextAsync().unwrap().join().unwrap();
    println!("next chegou: {}", matches!(rx.recv_timeout(Duration::from_secs(3)), Ok(Cmd::Next)));
    mine.TryPauseAsync().unwrap().join().unwrap();
    println!("pause chegou: {}", matches!(rx.recv_timeout(Duration::from_secs(3)), Ok(Cmd::Pause)));
}
