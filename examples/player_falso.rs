//! Player de mentira para testar o controle externo: sem som, registra o que recebe.
use std::{sync::mpsc, time::Duration};
use windows::{
    Foundation::{TimeSpan, TypedEventHandler},
    Media::{Playback::MediaPlayer, *},
    Storage::Streams::{DataWriter, InMemoryRandomAccessStream, RandomAccessStreamReference},
    Win32::{
        System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize},
        UI::Shell::SetCurrentProcessExplicitAppUserModelID,
    },
    core::h,
};
fn main() -> windows::core::Result<()> {
    let secs: u64 = std::env::args().nth(1).and_then(|x| x.parse().ok()).unwrap_or(20);
    unsafe {
        RoInitialize(RO_INIT_MULTITHREADED)?;
        SetCurrentProcessExplicitAppUserModelID(h!("SimulacaoLume"))?
    }
    let p = MediaPlayer::new()?;
    p.CommandManager()?.SetIsEnabled(false)?;
    let c = p.SystemMediaTransportControls()?;
    c.SetIsEnabled(true)?;
    c.SetIsPlayEnabled(true)?;
    c.SetIsPauseEnabled(true)?;
    c.SetIsNextEnabled(true)?;
    let (tx, rx) = mpsc::channel();
    c.ButtonPressed(&TypedEventHandler::<SystemMediaTransportControls, SystemMediaTransportControlsButtonPressedEventArgs>::new(move |_, e| {
        let _ = tx.send(e.ok()?.Button()?);
        Ok(())
    }))?;
    let up = c.DisplayUpdater()?;
    up.SetType(MediaPlaybackType::Music)?;
    let mem = InMemoryRandomAccessStream::new()?;
    let w = DataWriter::CreateDataWriter(&mem)?;
    w.WriteBytes(&std::fs::read("arte/lume.png").expect("arte/lume.png"))?;
    w.StoreAsync()?.join()?;
    up.SetThumbnail(&RandomAccessStreamReference::CreateFromStream(&mem)?)?;
    let show = |n: u32| -> windows::core::Result<()> {
        up.MusicProperties()?.SetTitle(&format!("Faixa simulada {n}").into())?;
        up.MusicProperties()?.SetArtist(h!("Artista de teste"))?;
        up.Update()?;
        let t = SystemMediaTransportControlsTimelineProperties::new()?;
        t.SetEndTime(TimeSpan { Duration: 1_800_000_000 })?;
        t.SetPosition(TimeSpan { Duration: 300_000_000 })?;
        c.UpdateTimelineProperties(&t)
    };
    let mut n = 1;
    show(n)?;
    c.SetPlaybackStatus(MediaPlaybackStatus::Playing)?;
    let end = std::time::Instant::now() + Duration::from_secs(secs);
    while std::time::Instant::now() < end {
        let Ok(b) = rx.recv_timeout(Duration::from_millis(200)) else { continue };
        println!(
            "recebido: {}",
            match b.0 {
                0 => "play",
                1 => "pause",
                6 => "next",
                7 => "prev",
                _ => "outro",
            }
        );
        match b.0 {
            0 => c.SetPlaybackStatus(MediaPlaybackStatus::Playing)?,
            1 => c.SetPlaybackStatus(MediaPlaybackStatus::Paused)?,
            6 => {
                // Como alguns navegadores: o título some por um instante.
                up.MusicProperties()?.SetTitle(h!(""))?;
                up.Update()?;
                std::thread::sleep(Duration::from_millis(1800));
                n += 1;
                show(n)?
            }
            _ => {}
        }
    }
    Ok(())
}
