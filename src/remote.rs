//! Controla outros players pelos controles de mídia do Windows.
//! O login, a assinatura e o som continuam no player oficial.
use egui::{Color32, ColorImage, Context};
use std::{
    sync::{
        Arc, Mutex,
        mpsc::{self, Receiver, RecvTimeoutError, Sender},
    },
    time::Duration,
};
use windows::{
    Media::Control::{GlobalSystemMediaTransportControlsSession as Session, GlobalSystemMediaTransportControlsSessionManager as Manager, GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status},
    Storage::Streams::DataReader,
    Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize},
};

pub const OWN_ID: &str = "Lume.Player";

#[derive(Clone, Default)]
pub struct Player {
    pub id: String,
    pub label: String,
    pub title: String,
    pub artist: String,
    pub playing: bool,
    pub pos: f32,
    pub secs: f32,
    /// Anterior, tocar/pausar, próxima, mudar posição.
    pub can: [bool; 4],
    pub cover: Option<Arc<(ColorImage, Color32, crate::covers::Soft)>>,
    /// Muda quando a capa muda.
    pub cover_id: u64,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Act {
    Toggle,
    Pause,
    Next,
    Prev,
    Seek(f32),
}
enum Cmd {
    Watch(bool),
    Do(String, Act),
}
#[derive(Default)]
struct Shared {
    list: Vec<Player>,
    refused: bool,
    ready: bool,
}
pub struct Remote {
    tx: Sender<Cmd>,
    shared: Arc<Mutex<Shared>>,
    watching: bool,
    pub chosen: Option<String>,
}

pub fn label(raw: &str) -> String {
    let low = raw.to_lowercase();
    // Identificador do aplicativo instalado do YouTube Music no Chrome e no Edge.
    if low.contains("cinhimbnkkaeohfgg") {
        return "YouTube Music".into();
    }
    for (k, v) in [
        ("spotify", "Spotify"),
        ("applemusic", "Apple Music"),
        ("tidal", "TIDAL"),
        ("deezer", "Deezer"),
        ("chrome", "Chrome"),
        ("msedge", "Edge"),
        ("firefox", "Firefox"),
        ("308046b0af4a39cb", "Firefox"),
        ("brave", "Brave"),
        ("opera", "Opera"),
        ("vivaldi", "Vivaldi"),
        ("vlc", "VLC"),
        ("zunemusic", "Media Player"),
    ] {
        if low.contains(k) {
            return v.into();
        }
    }
    let tail = raw.rsplit(['\\', '!']).next().unwrap_or(raw);
    let tail = tail.strip_suffix(".exe").unwrap_or(tail);
    if tail.is_empty() { crate::lang::tr("Outro player").into() } else { tail.chars().take(40).collect() }
}

fn thumbnail(p: &windows::Media::Control::GlobalSystemMediaTransportControlsSessionMediaProperties) -> Option<Vec<u8>> {
    let stream = p.Thumbnail().ok()?.OpenReadAsync().ok()?.join().ok()?;
    let size = stream.Size().ok()?.min(12_000_000) as u32;
    let reader = DataReader::CreateDataReader(&stream.GetInputStreamAt(0).ok()?).ok()?;
    let got = reader.LoadAsync(size).ok()?.join().ok()?;
    let mut bytes = vec![0; got as usize];
    reader.ReadBytes(&mut bytes).ok()?;
    Some(bytes)
}

fn read(s: &Session, id: String, old: Option<&Player>) -> windows::core::Result<Player> {
    let clean = |h: windows::core::HSTRING| h.to_string_lossy().chars().filter(|c| !c.is_control()).take(200).collect::<String>();
    let props = s.TryGetMediaPropertiesAsync()?.join()?;
    let info = s.GetPlaybackInfo()?;
    let c = info.Controls()?;
    let mut p = Player {
        label: label(&s.SourceAppUserModelId()?.to_string_lossy()),
        id,
        title: clean(props.Title()?),
        artist: clean(props.Artist().unwrap_or_default()),
        playing: info.PlaybackStatus()? == Status::Playing,
        can: [
            c.IsPreviousEnabled().unwrap_or(false),
            c.IsPlayPauseToggleEnabled().unwrap_or(false) || c.IsPlayEnabled().unwrap_or(false) || c.IsPauseEnabled().unwrap_or(false),
            c.IsNextEnabled().unwrap_or(false),
            c.IsPlaybackPositionEnabled().unwrap_or(false),
        ],
        ..Default::default()
    };
    if let Ok(line) = s.GetTimelineProperties() {
        let secs = |t: i64| t as f64 / 1e7;
        let end = secs(line.EndTime()?.Duration).clamp(0., 864_000.);
        let mut pos = secs(line.Position()?.Duration);
        if p.playing
            && let Ok(last) = line.LastUpdatedTime()
        {
            // O Windows só atualiza a posição de vez em quando: soma o tempo que passou.
            let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs_f64() + 11_644_473_600.;
            let dt = now - secs(last.UniversalTime);
            if (0.0..86_400.).contains(&dt) {
                pos += dt
            }
        }
        p.secs = end as f32;
        p.pos = pos.clamp(0., end) as f32
    }
    match old {
        // A capa às vezes chega depois do título, então tenta de novo enquanto faltar.
        Some(o) if o.title == p.title && o.artist == p.artist && o.cover.is_some() => {
            p.cover = o.cover.clone();
            p.cover_id = o.cover_id
        }
        _ => {
            p.cover = thumbnail(&props).and_then(|b| crate::covers::picture(&b)).map(Arc::new);
            p.cover_id = old.map_or(0, |o| o.cover_id) + 1
        }
    }
    Ok(p)
}

fn act(s: &Session, a: &Act) -> bool {
    let r = match a {
        Act::Toggle => s.TryTogglePlayPauseAsync(),
        Act::Pause => s.TryPauseAsync(),
        Act::Next => s.TrySkipNextAsync(),
        Act::Prev => s.TrySkipPreviousAsync(),
        Act::Seek(t) => s.TryChangePlaybackPositionAsync((*t as f64 * 1e7) as i64),
    };
    r.and_then(|x| x.join()).unwrap_or(false)
}

fn sessions(m: &Manager) -> Vec<(String, Session)> {
    let mut out: Vec<(String, Session)> = vec![];
    let Ok(list) = m.GetSessions() else { return out };
    for i in 0..list.Size().unwrap_or(0).min(20) {
        let Ok(s) = list.GetAt(i) else { continue };
        let raw = s.SourceAppUserModelId().unwrap_or_default().to_string_lossy();
        if raw == OWN_ID || raw.eq_ignore_ascii_case("lume.exe") {
            continue;
        }
        // Nos testes, só o player simulado existe: os da pessoa ficam intocados.
        #[cfg(feature = "roteiro")]
        if std::env::var("LUME_SO_PLAYER").ok().is_none_or(|x| x != raw) {
            continue;
        }
        let n = out.iter().filter(|x| x.0.starts_with(&raw)).count();
        out.push((format!("{raw}#{n}"), s))
    }
    out
}

fn work(rx: Receiver<Cmd>, shared: Arc<Mutex<Shared>>, ctx: Context) {
    let _ = unsafe { RoInitialize(RO_INIT_MULTITHREADED) };
    let mut manager: Option<Manager> = None;
    let mut watch = false;
    loop {
        let cmd = if watch {
            match rx.recv_timeout(Duration::from_millis(900)) {
                Ok(c) => Some(c),
                Err(RecvTimeoutError::Timeout) => None,
                Err(_) => return,
            }
        } else {
            match rx.recv() {
                Ok(c) => Some(c),
                Err(_) => return,
            }
        };
        if manager.is_none() {
            manager = Manager::RequestAsync().and_then(|x| x.join()).ok()
        }
        let live = manager.as_ref().map(sessions).unwrap_or_default();
        match cmd {
            Some(Cmd::Watch(on)) => watch = on,
            Some(Cmd::Do(id, a)) => {
                let ok = live.iter().find(|x| x.0 == id).is_some_and(|x| act(&x.1, &a));
                if !ok && a != Act::Pause {
                    shared.lock().unwrap().refused = true
                }
                std::thread::sleep(Duration::from_millis(120))
            }
            None => {}
        }
        if !watch {
            continue;
        }
        let old = shared.lock().unwrap().list.clone();
        let list: Vec<Player> = live.iter().filter_map(|(id, s)| read(s, id.clone(), old.iter().find(|o| o.id == *id)).ok()).filter(|p| !p.title.is_empty()).collect();
        let same = old.len() == list.len() && old.iter().zip(&list).all(|(a, b)| a.id == b.id && a.title == b.title && a.playing == b.playing && a.can == b.can && a.cover_id == b.cover_id && (a.pos - b.pos).abs() < 0.5);
        let mut g = shared.lock().unwrap();
        g.list = list;
        g.ready = true;
        let refused = g.refused;
        drop(g);
        if !same || refused {
            ctx.request_repaint()
        }
    }
}

impl Remote {
    pub fn new(ctx: Context) -> Self {
        let (tx, rx) = mpsc::channel();
        let shared = Arc::new(Mutex::new(Shared::default()));
        let s = shared.clone();
        std::thread::Builder::new().name("players".into()).spawn(move || work(rx, s, ctx)).expect("thread de players");
        Self { tx, shared, watching: false, chosen: None }
    }
    /// Só consulta o Windows quando há motivo.
    pub fn watch(&mut self, on: bool) {
        if on != self.watching {
            self.watching = on;
            let _ = self.tx.send(Cmd::Watch(on));
        }
    }
    pub fn list(&self) -> Vec<Player> {
        self.shared.lock().unwrap().list.clone()
    }
    pub fn ready(&self) -> bool {
        self.shared.lock().unwrap().ready
    }
    pub fn refused(&self) -> bool {
        std::mem::take(&mut self.shared.lock().unwrap().refused)
    }
    pub fn act(&self, id: &str, a: Act) {
        let _ = self.tx.send(Cmd::Do(id.into(), a));
    }
}

#[cfg(test)]
mod tests {
    use super::label;
    #[test]
    fn labels() {
        assert_eq!(label("Spotify.exe"), "Spotify");
        assert_eq!(label("Chrome"), "Chrome");
        assert_eq!(label("Chrome._crx_cinhimbnkkaeohfgghhk"), "YouTube Music");
        assert_eq!(label(r"C:\x\foo.exe"), "foo");
        assert_eq!(label(""), "Outro player");
    }
}
