//! Um relógio por execução da música. A tela pode desaparecer sem parar o relógio.
use super::{Life, Sound, identity};
use crate::library;
use serde::{Deserialize, Serialize};
use std::{
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU64, Ordering::Relaxed},
        mpsc,
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
};

#[derive(Clone, Default)]
pub struct Listening(Arc<Session>);
#[derive(Default)]
struct Session {
    elapsed: AtomicU64,
    cancel: AtomicBool,
    retired: AtomicBool,
    threshold: f64,
    result: Mutex<Option<(Sound, Life)>>,
    ready: AtomicBool,
}
impl Listening {
    fn new(duration: f32) -> Self {
        let threshold = if duration > 0. { (duration as f64 * 0.65).min(20.) } else { 20. };
        Self(Arc::new(Session { threshold, ..Default::default() }))
    }
    /// O callback publica apenas um inteiro por bloco. Avançar a posição não soma tempo.
    pub(crate) fn add(&self, ns: u64) {
        if !self.0.retired.load(Relaxed) {
            self.0.elapsed.fetch_add(ns, Relaxed);
        }
    }
    fn seconds(&self) -> f64 {
        self.0.elapsed.load(Relaxed) as f64 / 1e9
    }
    fn credit(&self, already: f64) -> f64 {
        let heard = self.seconds();
        if heard >= self.0.threshold { (heard - already).max(0.) } else { 0. }
    }
    pub(crate) fn retire(&self) {
        self.0.retired.store(true, Relaxed);
        if self.seconds() < self.0.threshold {
            self.0.cancel.store(true, Relaxed);
        }
    }
    pub fn read(&self) -> (bool, Option<(Sound, Life)>) {
        (self.0.ready.load(std::sync::atomic::Ordering::Acquire), *self.0.result.lock().unwrap())
    }
}
#[derive(Serialize, Deserialize, PartialEq)]
struct Stamp {
    path: PathBuf,
    bytes: u64,
    modified: u64,
    created: u64,
}
impl Stamp {
    fn new(path: &Path) -> Option<Self> {
        use std::os::windows::fs::MetadataExt;
        let meta = path.metadata().ok()?;
        Some(Self { path: path.to_owned(), bytes: meta.len(), modified: meta.last_write_time(), created: meta.creation_time() })
    }
}
#[derive(Serialize, Deserialize)]
struct Cache {
    version: u8,
    stamp: Stamp,
    sound: Sound,
}
pub fn cached(dir: &Path, path: &Path, cancel: &AtomicBool) -> Option<Sound> {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut h = DefaultHasher::new();
    path.hash(&mut h);
    let cache = dir.join("analise-v2").join(format!("{:016x}.json", h.finish()));
    let stamp = Stamp::new(path)?;
    if let Some(c) = library::load::<Cache>(&cache)
        && c.version == 3
        && c.stamp == stamp
    {
        return Some(c.sound);
    }
    let mut print = identity::Print::default();
    let sound = super::scan(crate::engine::decode(path).ok()?, cancel, &mut print)?;
    if Stamp::new(path)? != stamp {
        return None;
    }
    let sound = identity::resolve(dir, sound, print);
    static WRITE: Mutex<()> = Mutex::new(());
    let _writer = WRITE.lock().unwrap_or_else(|e| e.into_inner());
    let _ = library::store(&cache, &Cache { version: 3, stamp, sound });
    Some(sound)
}
struct Track {
    listen: Listening,
    path: PathBuf,
}
enum Work {
    Start(Track),
    Finish(mpsc::Sender<()>),
}
pub(crate) struct History(mpsc::Sender<Work>);
impl History {
    pub fn new(dir: PathBuf, simulate: bool, wake: Arc<dyn Fn() + Send + Sync>) -> Self {
        let (tx, rx) = mpsc::channel();
        std::thread::Builder::new()
            .name("planetas".into())
            .spawn(move || {
                use windows::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_LOWEST};
                unsafe {
                    let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_LOWEST);
                }
                let mut next = rx.recv().ok();
                while let Some(work) = next.take() {
                    let track = match work {
                        Work::Finish(done) => {
                            let _ = done.send(());
                            break;
                        }
                        Work::Start(t) => t,
                    };
                    let l = track.listen;
                    if l.0.cancel.load(Relaxed) {
                        next = rx.recv().ok();
                        continue;
                    }
                    let s = std::panic::catch_unwind(|| cached(&dir, &track.path, &l.0.cancel)).ok().flatten();
                    let file = dir.join(format!("{:016x}.json", s.unwrap_or_default().id));
                    let mut life: Life = if simulate || s.is_none() { Life::default() } else { library::load(&file).unwrap_or_default() };
                    *l.0.result.lock().unwrap() = s.map(|s| (s, life));
                    l.0.ready.store(true, std::sync::atomic::Ordering::Release);
                    wake();
                    let mut credited = 0.;
                    let mut dirty = 0.;
                    loop {
                        let wait = rx.recv_timeout(Duration::from_secs(1));
                        let end = !matches!(wait, Err(mpsc::RecvTimeoutError::Timeout));
                        if !simulate && let Some(sound) = s {
                            let add = l.credit(credited);
                            if add > 0. {
                                credited += add;
                                let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
                                life.grow(now, add as f32);
                                dirty += add;
                                *l.0.result.lock().unwrap() = Some((sound, life));
                            }
                            if dirty > 0. && (dirty >= 10. || end) && library::store(&file, &life).is_ok() {
                                dirty = 0.
                            }
                        }
                        if end {
                            next = wait.ok();
                            break;
                        }
                    }
                }
            })
            .expect("planetas");
        Self(tx)
    }
    pub fn start(&self, path: &Path, secs: f32) -> Listening {
        let listen = Listening::new(secs);
        let _ = self.0.send(Work::Start(Track { listen: listen.clone(), path: path.to_owned() }));
        listen
    }
    pub fn finish(&self) {
        let (tx, rx) = mpsc::channel();
        if self.0.send(Work::Finish(tx)).is_ok() {
            let _ = rx.recv_timeout(Duration::from_millis(500));
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn once_per_sample() {
        let l = Listening::new(100.);
        l.add(4_000_000_000);
        assert_eq!(l.credit(0.), 0.);
        let other = l.clone();
        other.add(17_000_000_000);
        let first = l.credit(0.);
        assert_eq!(first, 21.);
        assert_eq!(other.credit(first), 0.);
        l.add(500_000_000);
        assert_eq!(l.credit(first), 0.5);
    }
}
