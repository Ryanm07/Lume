//! Procura músicas nas pastas que a pessoa autorizou.
use crate::lang::mark;
use crate::{
    classify::{Group, classify},
    tags::{self, EXT, Meta},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed},
    },
    time::UNIX_EPOCH,
};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Track {
    pub meta: Meta,
    pub group: Group,
    pub why: String,
    /// Outra cópia da mesma gravação já está na lista.
    #[serde(default)]
    pub twin: bool,
}

#[derive(Default)]
pub struct Progress {
    pub folders: AtomicUsize,
    pub found: AtomicUsize,
    pub read: AtomicUsize,
    pub cancel: AtomicBool,
    pub place: Mutex<String>,
}

pub fn env_dir(var: &str) -> PathBuf {
    std::env::var_os(var).map(PathBuf::from).unwrap_or_default()
}

/// Pastas oferecidas na primeira abertura: (nome, caminho, marcada por padrão).
pub fn suggestions() -> Vec<(String, PathBuf, bool)> {
    let home = env_dir("USERPROFILE");
    let mut v: Vec<(String, PathBuf, bool)> = [(mark("Músicas"), "Music", true), (mark("Downloads"), "Downloads", true), (mark("Vídeos"), "Videos", true), (mark("Documentos"), "Documents", false), (mark("Área de trabalho"), "Desktop", false)]
        .into_iter()
        .map(|(n, d, on)| (n.to_owned(), home.join(d), on))
        .collect();
    for drive in drives() {
        for steam in ["Program Files (x86)\\Steam", "Steam", "SteamLibrary", "Games\\SteamLibrary", "Jogos\\SteamLibrary"] {
            let apps = drive.join(steam).join("steamapps");
            for (sub, name) in [("music", mark("Trilhas da Steam")), ("common", mark("Jogos da Steam"))] {
                v.push((format!("{name} ({})", drive.display().to_string().trim_end_matches('\\')), apps.join(sub), true));
            }
        }
    }
    v.retain(|x| x.1.is_dir());
    v
}

pub fn drives() -> Vec<PathBuf> {
    use windows::{
        Win32::Storage::FileSystem::{GetDriveTypeW, GetLogicalDrives},
        core::HSTRING,
    };
    let mask = unsafe { GetLogicalDrives() };
    (0..26u8)
        .filter(|i| mask & (1 << i) != 0)
        .map(|i| format!("{}:\\", (b'A' + i) as char))
        .filter(|d| unsafe { GetDriveTypeW(&HSTRING::from(d.as_str())) } == 3) // discos fixos
        .map(PathBuf::from)
        .collect()
}

/// Pastas que nunca guardam a música da pessoa.
fn skip(path: &Path) -> bool {
    let n = path.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
    n.starts_with('.')
        || n.starts_with('$')
        || matches!(n.as_str(), "windows" | "appdata" | "programdata" | "node_modules" | "system volume information" | "recovery" | "msocache" | "windowsapps" | "winsxs" | "site-packages" | "__pycache__" | "venv")
        // pasta de compilação do Rust
        || n == "target" && path.join("CACHEDIR.TAG").exists()
}

struct Found {
    path: PathBuf,
    size: u64,
    modified: u64,
}

fn walk(roots: &[PathBuf], p: &Progress) -> Vec<Found> {
    use std::os::windows::fs::MetadataExt;
    const CLOUD_ONLY: u32 = 0x0040_0000 | 0x0004_0000 | 0x1000;
    let mut roots = roots.to_vec();
    roots.sort();
    // Uma pasta dentro de outra já escolhida seria lida duas vezes.
    let mut top: Vec<PathBuf> = vec![];
    for r in roots {
        if !top.iter().any(|t| r.starts_with(t)) {
            top.push(r)
        }
    }
    let mut out = vec![];
    let mut stack = top;
    while let Some(dir) = stack.pop() {
        if p.cancel.load(Relaxed) {
            break;
        }
        let Ok(items) = std::fs::read_dir(&dir) else { continue };
        if p.folders.fetch_add(1, Relaxed).is_multiple_of(40) {
            *p.place.lock().unwrap() = dir.display().to_string();
        }
        for item in items.flatten() {
            let Ok(kind) = item.file_type() else { continue };
            if kind.is_symlink() {
                continue; // atalhos de pasta podem dar voltas
            }
            let path = item.path();
            if kind.is_dir() {
                if !skip(&path) {
                    stack.push(path)
                }
            } else if EXT.contains(&tags::ext(&path).as_str())
                && let Ok(md) = item.metadata()
                && md.file_attributes() & CLOUD_ONLY == 0 // ler baixaria da nuvem
                && md.len() > 20_000
            {
                p.found.fetch_add(1, Relaxed);
                let modified = md.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs());
                out.push(Found { path, size: md.len(), modified })
            }
        }
    }
    out
}

pub fn scan(roots: &[PathBuf], old: &[Track], p: &Arc<Progress>) -> Option<Vec<Track>> {
    let files = walk(roots, p);
    let known: HashMap<&Path, &Meta> = old.iter().map(|t| (t.meta.path.as_path(), &t.meta)).collect();
    let home = env_dir("USERPROFILE").join("Music");
    let next = AtomicUsize::new(0);
    let out = Mutex::new(Vec::with_capacity(files.len()));
    std::thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| {
                let mut mine = vec![];
                while let Some(f) = files.get(next.fetch_add(1, Relaxed)) {
                    if p.cancel.load(Relaxed) {
                        break;
                    }
                    let same = known.get(f.path.as_path()).filter(|m| m.size == f.size && m.modified == f.modified);
                    // Um arquivo corrompido não pode derrubar a busca.
                    let meta = same.map(|m| (*m).clone()).or_else(|| std::panic::catch_unwind(|| tags::read(&f.path, f.size, f.modified)).ok().flatten());
                    if let Some(meta) = meta {
                        let (group, _, why) = classify(&meta, &home);
                        mine.push(Track { meta, group, why, twin: false })
                    }
                    p.read.fetch_add(1, Relaxed);
                }
                out.lock().unwrap().append(&mut mine)
            });
        }
    });
    if p.cancel.load(Relaxed) {
        return None;
    }
    let mut v = out.into_inner().unwrap();
    twins(&mut v);
    Some(v)
}

fn fold(s: &str) -> String {
    s.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect()
}

/// Marca cópias da mesma gravação e deixa visível a de melhor qualidade.
pub fn twins(v: &mut [Track]) {
    let rank = |t: &Track| {
        let lossless = matches!(tags::ext(&t.meta.path).as_str(), "flac" | "wav" | "aiff" | "aif");
        (t.meta.album.is_empty(), !lossless, u64::MAX - t.meta.size)
    };
    v.sort_by_cached_key(|t| (rank(t), t.meta.path.clone()));
    let mut seen: HashMap<String, Vec<f32>> = HashMap::new();
    for t in v.iter_mut() {
        let m = &t.meta;
        let key = if m.artist.is_empty() { format!("{}|{}", fold(&m.title), m.size) } else { format!("{}|{}|{}", fold(&m.artist), fold(&m.title), fold(&m.album)) };
        let times = seen.entry(key).or_default();
        t.twin = times.iter().any(|x| (x - m.secs).abs() < 2.);
        if !t.twin {
            times.push(m.secs)
        }
    }
    v.sort_by_cached_key(|t| {
        let m = &t.meta;
        let who = if m.album_artist.is_empty() { &m.artist } else { &m.album_artist };
        (who.is_empty(), fold(who), fold(&m.album), m.disc, m.track, fold(&m.title), m.path.clone())
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn best_copy_stays() {
        let t = |p: &str, size, secs| Track { meta: Meta { path: p.into(), size, secs, title: "A".into(), artist: "B".into(), album: "C".into(), ..Default::default() }, group: Group::Music, why: String::new(), twin: false };
        let mut v = vec![t("a.mp3", 5, 100.), t("a.flac", 50, 100.4), t("ao vivo.mp3", 9, 180.)];
        twins(&mut v);
        let shown: Vec<_> = v.iter().filter(|t| !t.twin).map(|t| t.meta.path.display().to_string()).collect();
        assert_eq!(shown.len(), 2);
        assert!(shown.contains(&"a.flac".into()) && shown.contains(&"ao vivo.mp3".into()));
    }
}
