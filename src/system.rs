//! Teclas de mídia, instância única e abertura de links.
use crate::engine::Cmd;
use std::{path::Path, sync::mpsc::Sender};
use windows::{
    Foundation::{TypedEventHandler, Uri},
    Media::{MediaPlaybackStatus, MediaPlaybackType, Playback::MediaPlayer, SystemMediaTransportControls as Controls, SystemMediaTransportControlsButton as Button, SystemMediaTransportControlsButtonPressedEventArgs as Pressed},
    Storage::Streams::RandomAccessStreamReference,
    Win32::{
        Foundation::{ERROR_ALREADY_EXISTS, GetLastError},
        System::Threading::CreateMutexW,
        UI::{
            Shell::{SetCurrentProcessExplicitAppUserModelID, ShellExecuteW},
            WindowsAndMessaging::{MB_ICONERROR, MessageBoxW, SW_SHOWNORMAL},
        },
    },
    core::{HSTRING, w},
};

pub fn identify() {
    let _ = unsafe { SetCurrentProcessExplicitAppUserModelID(&HSTRING::from(crate::remote::OWN_ID)) };
}

/// Falso quando já há um Lume aberto; nesse caso, traz a janela dele para a frente.
/// `quiet`: aberto pelo Windows, não mexe na janela que já existe.
pub fn only_one(test: Option<&Path>, quiet: bool) -> bool {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut key = String::from("LumePlayerAberto");
    if let Some(profile) = test {
        let mut hash = DefaultHasher::new();
        profile.hash(&mut hash);
        key += &format!("Teste{}", hash.finish())
    }
    unsafe {
        let m = CreateMutexW(None, false, &HSTRING::from(format!("Local\\{key}")));
        let existing = m.is_ok() && GetLastError() == ERROR_ALREADY_EXISTS;
        crate::tray::instance(HSTRING::from(key), existing && !quiet);
        !existing
    }
}

/// Vai na entrada de início do Windows: com o ícone perto do relógio ligado, o Lume abre sem a janela.
pub const QUIET: &str = "--escondido";
const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
fn set_run(key: &str, name: &str, exe: Option<&Path>) -> bool {
    use std::os::windows::ffi::OsStrExt;
    use windows::Win32::{
        Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS},
        System::Registry::*,
    };
    let (key, name) = (HSTRING::from(key), HSTRING::from(name));
    unsafe {
        if let Some(path) = exe {
            let data: Vec<u16> = std::iter::once(34).chain(path.as_os_str().encode_wide()).chain([34, 32]).chain(QUIET.encode_utf16()).chain([0]).collect();
            let mut h = HKEY::default();
            if RegCreateKeyW(HKEY_CURRENT_USER, &key, &mut h) != ERROR_SUCCESS {
                return false;
            }
            let bytes = std::slice::from_raw_parts(data.as_ptr().cast(), data.len() * 2);
            let result = RegSetValueExW(h, &name, None, REG_SZ, Some(bytes));
            let _ = RegCloseKey(h);
            result == ERROR_SUCCESS
        } else {
            matches!(RegDeleteKeyValueW(HKEY_CURRENT_USER, &key, &name), ERROR_SUCCESS | ERROR_FILE_NOT_FOUND)
        }
    }
}
pub fn startup(on: bool, mute: bool) -> bool {
    if mute {
        return true;
    }
    if on { std::env::current_exe().is_ok_and(|path| set_run(RUN, "Lume.Player", Some(&path))) } else { set_run(RUN, "Lume.Player", None) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn per_user_path_moves_and_disables() {
        use windows::Win32::{Foundation::ERROR_SUCCESS, System::Registry::*};
        // Valor temporário fora de Run. Nem uma falha do teste habilita o início automático.
        let key = "Software";
        let name = format!("LumeTeste-{}-{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos());
        let read = || unsafe {
            let mut buf = [0u16; 512];
            let mut len = size_of_val(&buf) as u32;
            (RegGetValueW(HKEY_CURRENT_USER, &HSTRING::from(key), &HSTRING::from(&name), RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr().cast()), Some(&mut len)) == ERROR_SUCCESS).then(|| String::from_utf16_lossy(&buf[..len as usize / 2 - 1]))
        };
        assert!(read().is_none());
        for p in [r"C:\Pasta antiga\Lume.exe", r"D:\Música\Lume.exe"] {
            assert!(set_run(key, &name, Some(Path::new(p))));
            assert_eq!(read(), Some(format!("\"{p}\" {QUIET}")))
        }
        assert!(set_run(key, &name, None));
        assert_eq!(read(), None);
    }
}

pub fn open(target: &str) {
    unsafe { ShellExecuteW(None, w!("open"), &HSTRING::from(target), None, None, SW_SHOWNORMAL) };
}
pub fn show_in_folder(p: &Path) {
    let args = HSTRING::from(format!("/select,\"{}\"", p.display()));
    unsafe { ShellExecuteW(None, w!("open"), w!("explorer.exe"), &args, None, SW_SHOWNORMAL) };
}

/// Conteúdo de um arquivo lido só quando é usado e dividido com os outros programas. Fica aberto até o Lume fechar.
pub fn map(path: &str) -> Option<&'static [u8]> {
    use windows::Win32::{
        Foundation::HANDLE,
        System::Memory::{CreateFileMappingW, FILE_MAP_READ, MapViewOfFile, PAGE_READONLY},
    };
    let f = std::fs::File::open(path).ok()?;
    let len = f.metadata().ok()?.len() as usize;
    if len == 0 {
        return None;
    }
    unsafe {
        let m = CreateFileMappingW(HANDLE(std::os::windows::io::AsRawHandle::as_raw_handle(&f)), None, PAGE_READONLY, 0, 0, None).ok()?;
        let p = MapViewOfFile(m, FILE_MAP_READ, 0, 0, 0).Value;
        (!p.is_null()).then(|| std::slice::from_raw_parts(p.cast(), len))
    }
}
pub fn alert(text: &str) {
    unsafe { MessageBoxW(None, &HSTRING::from(text), w!("Lume"), MB_ICONERROR) };
}

/// Mostra a música do Lume no Windows e recebe as teclas de mídia do teclado.
pub struct Keys {
    _player: MediaPlayer,
    controls: Controls,
    last: (String, bool),
    art: String,
}
impl Keys {
    pub fn new(tx: Sender<Cmd>, wake: impl Fn() + Send + 'static) -> windows::core::Result<Self> {
        let player = MediaPlayer::new()?;
        player.CommandManager()?.SetIsEnabled(false)?;
        let c = player.SystemMediaTransportControls()?;
        for f in [Controls::SetIsPlayEnabled, Controls::SetIsPauseEnabled, Controls::SetIsNextEnabled, Controls::SetIsPreviousEnabled] {
            f(&c, true)?
        }
        c.SetIsEnabled(false)?;
        let lock = std::sync::Mutex::new(wake);
        c.ButtonPressed(&TypedEventHandler::<Controls, Pressed>::new(move |_, e| {
            let cmd = match e.ok()?.Button()? {
                Button::Play => Cmd::Resume,
                Button::Pause => Cmd::Pause,
                Button::Next => Cmd::Next,
                Button::Previous => Cmd::Prev,
                _ => return Ok(()),
            };
            let _ = tx.send(cmd);
            if let Ok(w) = lock.lock() {
                w()
            }
            Ok(())
        }))?;
        Ok(Self { _player: player, controls: c, last: Default::default(), art: String::new() })
    }
    /// Sai do caminho enquanto outro player é quem recebe as teclas.
    pub fn off(&mut self) {
        if !self.last.0.is_empty() {
            let _ = self.controls.SetIsEnabled(false);
            self.last = Default::default();
            self.art.clear()
        }
    }
    /// `art` é o endereço da capa, quando ela vem da internet.
    pub fn update(&mut self, title: &str, artist: &str, art: &str, playing: bool) {
        let key = (format!("{title}\n{artist}"), playing);
        if key == self.last && art == self.art {
            return;
        }
        let run = || -> windows::core::Result<()> {
            if key.0 != self.last.0 || art != self.art {
                self.controls.SetIsEnabled(true)?;
                let d = self.controls.DisplayUpdater()?;
                d.SetType(MediaPlaybackType::Music)?;
                d.MusicProperties()?.SetTitle(&title.into())?;
                d.MusicProperties()?.SetArtist(&artist.into())?;
                let picture = if art.is_empty() { None } else { Some(RandomAccessStreamReference::CreateFromUri(&Uri::CreateUri(&art.into())?)?) };
                d.SetThumbnail(picture.as_ref())?;
                d.Update()?
            }
            self.controls.SetPlaybackStatus(if playing { MediaPlaybackStatus::Playing } else { MediaPlaybackStatus::Paused })
        };
        let _ = run();
        self.last = key;
        self.art = art.to_owned()
    }
}
