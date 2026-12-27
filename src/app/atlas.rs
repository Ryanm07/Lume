//! Catálogo observado. Não consulta o site e não recebe amostras de áudio.
use super::*;
use lume::planet::{Life, Sound};
use serde::{Deserialize, Serialize};

pub(super) fn seed(key: &str) -> u64 {
    let n = key.bytes().fold(14695981039346656037u64, |h, b| (h ^ b as u64).wrapping_mul(1099511628211));
    let n = (n ^ (n >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    let n = (n ^ (n >> 27)).wrapping_mul(0x94d049bb133111eb);
    n ^ (n >> 31)
}
fn norm(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}
#[derive(Clone, Default, Serialize, Deserialize)]
pub(super) struct Entry {
    pub title: String,
    pub artist: String,
    pub secs: f32,
    pub video: String,
    pub off: bool,
    pub life: Life,
    pub tint: Option<[u8; 3]>,
    pub fixed: bool,
    #[serde(skip)]
    pub thumb: String,
}
impl Entry {
    pub fn visual(&self) -> Sound {
        // Reusa os controles contínuos do gerador como parâmetros de desenho.
        let a = seed(&norm(&self.artist));
        let id = seed(&format!("{a}/{}", norm(&self.title)));
        let byte = |v: u64, i: u32| ((v >> i) & 255u64) as f32 / 255.;
        let [r, g, b] = self.tint.unwrap_or([128; 3]).map(|v| v as f32 / 255.);
        let warmth = r - b;
        let f = |i| byte(id, i) * 0.74 + byte(a, i) * 0.26;
        Sound {
            id,
            family: 0,
            bass: 0.44 + 0.48 * f(0),
            air: 0.04 + 0.31 * (0.56 * byte(a, 8) + 0.44 * byte(id, 8)),
            power: 0.105 + 0.39 * f(16) + 0.13 * warmth,
            rhythm: 5.6 * f(24),
            change: 0.05 + 0.19 * f(32) + 0.03 * (r - g),
            tone: 0.2 + 1.8 * (0.66 * byte(a, 40) + 0.34 * byte(id, 40)),
            dynamics: 0.13 + 0.51 * f(48),
            width: 0.06 + 0.54 * f(56) + 0.15 * (b - r),
            pulse: 0.26 + 0.64 * byte(id.rotate_left(4), 16),
        }
    }
    pub fn item(&self) -> web::Item {
        web::Item { title: self.title.clone(), artist: self.artist.clone(), video: self.video.clone(), secs: self.secs, thumb: self.thumb.clone(), off: self.off, ..Default::default() }
    }
    pub fn confirms(&self, t: &str, a: &str, d: f32) -> bool {
        self.secs > 0. && d > 0. && (self.secs - d).abs() <= 1. && !self.artist.trim().is_empty() && !self.title.trim().is_empty() && norm(&self.artist) == norm(a) && norm(&self.title) == norm(t)
    }
}
pub(super) fn together(a: Life, b: Life) -> Life {
    Life { heard: a.heard + b.heard, ..if a.last > b.last { a } else { b } }
}
#[derive(Default)]
struct Clock {
    key: String,
    serial: u64,
    prev: Option<(f32, Instant)>,
    elapsed: f32,
    paid: f32,
}
impl Clock {
    fn tick(&mut self, s: &web::Song, loading: bool, now: Instant) -> f32 {
        if self.serial != s.serial || self.key != s.video {
            *self = Self { serial: s.serial, key: s.video.clone(), ..Default::default() }
        }
        if !s.playing || !s.active || loading || s.ad {
            self.prev = None;
            return 0.;
        }
        if let Some((pos, when)) = self.prev {
            let delta = s.pos - pos;
            if delta == 0. {
                return 0.;
            }
            if delta > 0. && delta <= (now - when).as_secs_f32() * 1.15 + 0.4 {
                self.elapsed += delta;
            }
        }
        self.prev = Some((s.pos, now));
        if self.elapsed < if s.secs > 0. { 20f32.min(s.secs * 0.65) } else { 20. } {
            return 0.;
        }
        let due = self.elapsed - self.paid;
        self.paid = self.elapsed;
        due
    }
}
pub(super) struct Atlas {
    pub net: HashMap<String, Entry>,
    clock: Clock,
    dir: PathBuf,
    dirty: bool,
    save: Instant,
    seen: Option<Arc<web::Sheet>>,
    start: Instant,
    pub version: u64,
    pub links: HashMap<String, (Sound, Life)>,
    rx: Option<Receiver<(String, Option<(Sound, Life)>)>>,
    check: Option<(String, u64, i32)>,
    pc: Option<(u64, u64, Option<String>)>,
}
impl Atlas {
    pub fn new(root: &Path) -> Self {
        let dir = root.join("planetas");
        Self { net: library::load(&dir.join("youtube.json")).unwrap_or_default(), clock: Default::default(), dir, dirty: false, save: Instant::now(), seen: None, start: Instant::now(), version: 0, links: Default::default(), rx: None, check: None, pc: None }
    }
    pub fn fix_all(&mut self, covers: &Covers) {
        for e in self.net.values_mut().filter(|e| !e.fixed) {
            Self::fix(e, covers);
            self.dirty = true;
        }
    }
    pub fn clear(&mut self) {
        self.net.clear();
        self.links.clear();
        self.pc = None;
        self.seen = None;
        self.rx = None;
        self.check = None;
        self.version += 1;
        self.dirty = true;
        self.save()
    }
    pub fn save(&mut self) {
        if self.dirty && library::store(&self.dir.join("youtube.json"), &self.net).is_ok() {
            self.dirty = false;
        }
        self.save = Instant::now()
    }
    fn remember(&mut self, i: &web::Item) {
        if i.video.is_empty() || i.kind != web::Kind::Song || i.title.is_empty() {
            return;
        }
        let e = self.net.entry(i.video.clone()).or_default();
        if e.video.is_empty() || e.off != i.off || e.secs <= 0. && i.secs > 0. || e.artist.is_empty() && !i.artist.is_empty() {
            e.video = i.video.clone();
            e.off = i.off;
            if i.secs > 0. {
                e.secs = i.secs;
            }
            if !e.fixed {
                e.title = i.title.clone();
                e.artist = i.artist.clone();
            }
            self.dirty = true;
            self.version += 1;
        }
        if !i.thumb.is_empty() {
            e.thumb = i.thumb.clone();
        }
    }
    pub fn opened(&mut self, s: &Arc<web::Sheet>) {
        if self.seen.as_ref().is_some_and(|p| Arc::ptr_eq(p, s)) {
            return;
        }
        self.seen = Some(s.clone());
        for i in s.sections.iter().flat_map(|s| &s.items) {
            // Num álbum as faixas usam a capa e o artista dele, como na fila.
            let mut i = i.clone();
            if i.thumb.is_empty() {
                i.thumb = s.thumb.clone()
            }
            if i.artist.is_empty() {
                i.artist = s.sub.split("  ·  ").next().unwrap_or_default().to_owned()
            }
            self.remember(&i)
        }
    }
    pub fn fix(e: &mut Entry, c: &Covers) {
        if !e.fixed {
            e.tint = c.known_color(&e.thumb);
            e.fixed = true;
        }
    }
    fn link(&mut self, k: &str, lib: &Library, ctx: &Context) {
        let Some(e) = self.net.get(k) else { return };
        if self.check.as_ref().is_some_and(|(v, n, d)| v == k && *n == lib.version && *d == e.secs.round() as i32) {
            return;
        }
        self.check = Some((k.into(), lib.version, e.secs.round() as i32));
        self.links.remove(k);
        let mut matches = lib.songs.iter().map(|i| &lib.all[*i].meta).filter(|m| e.confirms(&m.title, &m.artist, m.secs));
        let Some(m) = matches.next() else { return };
        if matches.next().is_some() || self.net.values().filter(|f| f.confirms(&m.title, &m.artist, m.secs)).take(2).count() != 1 {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        let (dir, path, k, c) = (self.dir.clone(), m.path.clone(), k.to_owned(), ctx.clone());
        std::thread::spawn(move || {
            let found = lume::planet::history::cached(&dir, &path, &Default::default()).map(|s| (s, library::load(&dir.join(format!("{:016x}.json", s.id))).unwrap_or_default()));
            let _ = tx.send((k, found));
            c.request_repaint();
        });
    }
}
impl App {
    pub(super) fn observe_worlds(&mut self, ctx: &Context) {
        let a = &mut self.atlas;
        if a.dirty && a.save.elapsed().as_secs() >= 4 {
            a.save()
        }
        if let Some((k, Some(pair))) = a.rx.as_ref().and_then(|r| r.try_recv().ok()) {
            a.links.insert(k, pair);
            a.version += 1;
        }
        if !self.tube || self.web.song.video.is_empty() {
            a.clock = Default::default();
            a.check = None;
            if self.local()
                && self.page == Page::Now
                && self.planet.on
                && let Some(m) = self.now.path.as_ref().and_then(|p| self.lib.get(p)).map(|t| &t.meta)
            {
                let a = &mut self.atlas;
                if a.pc.as_ref().is_none_or(|(n, v, _)| *n != self.now.started || *v != a.version) {
                    let mut found = a.net.values().filter(|e| e.confirms(&m.title, &m.artist, m.secs));
                    let mut key = found.next().map(|e| e.video.clone());
                    if found.next().is_some() || key.as_ref().is_some_and(|k| self.lib.songs.iter().map(|i| &self.lib.all[*i]).filter(|t| a.net[k].confirms(&t.meta.title, &t.meta.artist, t.meta.secs)).take(2).count() != 1) {
                        key = None
                    }
                    a.pc = Some((self.now.started, a.version, key));
                }
                if let Some((_, _, Some(k))) = &a.pc {
                    self.planet.include(a.net[k].life);
                }
            }
            return;
        }
        let s = &self.web.song;
        let k = &s.video;
        let loading = self.web.loading();
        if a.clock.key != *k || a.clock.serial != s.serial {
            a.start = Instant::now();
            a.check = None;
        }
        let due = a.clock.tick(s, loading, Instant::now());
        if !s.ad && (!a.net.contains_key(k) || a.net[k].secs <= 0. && s.secs > 0. || a.net[k].off) {
            a.remember(&web::Item { video: k.clone(), title: s.title.clone(), artist: s.artist.clone(), secs: s.secs, thumb: s.thumb.clone(), ..Default::default() });
        }
        let Some(e) = a.net.get_mut(k) else { return };
        if due > 0. {
            let before = e.life.heard;
            e.life.grow(planet::today(), due);
            if (before / 10.).floor() != (e.life.heard / 10.).floor() {
                a.version += 1;
            }
            a.dirty = true;
        }
        if !e.fixed && (e.thumb.is_empty() || self.covers.known_color(&e.thumb).is_some() || a.start.elapsed() > Duration::from_millis(1500)) {
            Atlas::fix(e, &self.covers);
            a.dirty = true;
        }
        if !self.planet.on || self.page != Page::Now || self.mini {
            return;
        }
        let fixed = e.fixed;
        a.link(k, &self.lib, ctx);
        let e = &a.net[k];
        let data = a.links.get(k).map(|&(s, l)| (s, together(l, e.life))).or_else(|| fixed.then(|| (e.visual(), e.life)));
        self.planet.online(seed(k) ^ s.serial, data, self.live.raw);
    }
}

#[cfg(feature = "roteiro")]
impl App {
    pub fn test_tube_world(&mut self, v: &str) -> bool {
        if let Some(q) = v.strip_prefix("busca,") {
            match self.web.sheet(&Sheets::Search(q.into(), "songs")) {
                web::Status::Loading => return false,
                web::Status::Ready(s) => {
                    let items = s.sections.iter().flat_map(|s| &s.items).filter(|i| i.kind == web::Kind::Song && !i.video.is_empty()).take(16).cloned().collect::<Vec<_>>();
                    eprintln!("itens={}", items.len());
                    library::store(&self.dir.join("amostra.json"), &items).unwrap();
                }
                _ => eprintln!("sem resposta"),
            }
            return true;
        }
        let items: Vec<web::Item> = library::load(&self.dir.join("amostra.json")).unwrap();
        let mut item = items[v.parse::<usize>().unwrap()].clone();
        item.thumb.clear();
        self.atlas.remember(&item);
        self.tube = true;
        self.web.song = web::Song { video: item.video, title: item.title, artist: item.artist, secs: item.secs, ..Default::default() };
        self.test_world(1, true, false);
        true
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn webcast_clock() {
        let mut clock = Clock::default();
        let mut s = web::Song { active: true, playing: true, video: "v".into(), secs: 100., ..Default::default() };
        let t = Instant::now();
        let mut total = 0.;
        for n in 0..51 {
            s.pos = (if n < 32 { n } else { n + 20 }) as f32;
            s.ad = (4..=8).contains(&n);
            s.playing = !(10..=13).contains(&n);
            s.active = n != 25;
            total += clock.tick(&s, (15..=16).contains(&n), t + Duration::from_secs(n));
            assert_eq!(clock.tick(&s, false, t + Duration::from_secs(n)), 0.);
            if n < 20 {
                assert_eq!(total, 0.);
            }
        }
        assert_eq!(total, 34.);
        s.video = "outra".into();
        assert_eq!(clock.tick(&s, false, t + Duration::from_secs(52)), 0.);
        assert_eq!(clock.elapsed, 0.);
    }
    #[test]
    fn clip_and_reopen() {
        let mut c = Clock::default();
        let mut s = web::Song { video: "track".into(), active: true, playing: true, secs: 60., ..Default::default() };
        let mut entry = Entry::default();
        let t = Instant::now();
        for n in 0..51 {
            s.pos = if n < 24 { n as f32 } else { (n - 24) as f32 };
            let delta = c.tick(&s, n == 24, t + Duration::from_secs(n));
            if delta > 0. {
                entry.life.grow(1000 + n, delta);
            }
        }
        let restored: Entry = serde_json::from_slice(&serde_json::to_vec(&entry).unwrap()).unwrap();
        assert_eq!(restored.life.heard, 48.);
        assert_eq!(restored.life.ice(1050 + 40 * 86400), 1.);
    }
    #[test]
    fn metadata() {
        let mut e = Entry { title: "Uma".into(), artist: "Banda".into(), secs: 202., ..Default::default() };
        assert!(e.confirms("UMA", "banda", 201.5));
        assert!(!e.confirms("Uma", "", 202.));
        assert!(!e.confirms("Uma", "Banda", 207.));
        let fallback = e.visual();
        e.video = "clipe".into();
        assert_eq!(fallback, e.visual());
        e.tint = Some([255, 80, 10]);
        assert_ne!(fallback, e.visual());
    }
}
