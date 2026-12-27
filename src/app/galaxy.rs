//! Galáxia local. Posições em coordenadas do disco, nunca em índices da lista.
use super::atlas::{Entry, seed};
use super::*;
use lume::planet::{Frame as World, Life, Sound};
use std::f32::consts::{PI, TAU};
use std::sync::atomic::AtomicBool;

#[derive(Clone, Default)]
struct Star {
    title: String,
    artist: String,
    query: String,
    secs: f32,
    path: Option<PathBuf>,
    video: String,
    off: bool,
    world: Sound,
    life: Life,
    center: Vec2,
    tint: Color32,
}
fn unit(key: u64) -> f32 {
    (key >> 40) as f32 / 16777216.
}
fn disk(radius: f32, side: bool, offset: f32) -> Vec2 {
    let theta = 4.55 * radius + offset + if side { PI } else { 0. };
    let p = Vec2::angled(theta) * radius * vec2(1., 0.64);
    vec2(p.x * 0.971338 + p.y * 0.237703, p.y * 0.971338 - p.x * 0.237703)
}
fn location(s: Sound) -> Vec2 {
    // Projeção fixa. O peso dos graves e o brilho separam os braços.
    let tone = (s.air * 2.6 + s.tone * 0.29 - s.bass * 0.83).clamp(-1., 1.);
    let impact = 0.96 * s.power + 0.6 * s.pulse + 0.047 * s.rhythm - 0.29 * s.dynamics;
    let radius = (impact * 1.04 + 0.12 * unit(s.id) - 0.18).clamp(0.08, 1.);
    let offset = 0.32 * (s.width - 0.3) + 0.72 * (s.change - 0.15) + 0.59 * ((tone - 0.23).abs() - 0.23);
    disk(radius, tone > 0.23, offset) + (Vec2::angled(TAU * unit(s.id.rotate_left(23))) * (0.012 + 0.062 * unit(s.id.rotate_left(45))))
}
fn online_location(artist: &str, id: u64, anchor: Option<Vec2>) -> Vec2 {
    let a = if artist.is_empty() { id } else { seed(artist) };
    let origin = anchor.unwrap_or_else(|| disk(0.13 + 0.81 * unit(a).sqrt(), a & 1 == 1, (unit(a.rotate_left(17)) - 0.5) * 0.41));
    origin + Vec2::angled(unit(id) * TAU) * (0.012 + unit(id.rotate_left(33)) * 0.046)
}
impl Star {
    fn finish(&mut self) {
        self.query = plain(&format!("{} {}", self.title, self.artist));
        let frame = self.world.frame(0., -0.17, 1., 0., [0.; 3], 0., 0., true);
        let sky = frame.0[9];
        let sea = frame.0[10];
        let c = |i: usize| ((0.22 + 0.66 * sky[i] + 0.22 * sea[i]) * 255.) as u8;
        self.tint = Color32::from_rgb(c(0), c(1), c(2));
    }
    fn matches(&self, filter: usize, q: &str) -> bool {
        (match filter {
            1 => self.path.is_some(),
            2 => !self.video.is_empty(),
            _ => true,
        }) && self.query.contains(q)
    }
    fn playable(&self, net: bool) -> bool {
        !self.off && (self.path.is_some() || net && !self.video.is_empty())
    }
}
#[derive(Default)]
struct Batch {
    stop: Arc<AtomicBool>,
    paused: Arc<AtomicBool>,
    rx: Option<Receiver<Progress>>,
    extra: Vec<tags::Meta>,
    retry: Option<Instant>,
    version: Option<u64>,
    done: usize,
    total: usize,
    files: HashMap<usize, (Sound, Life)>,
    invalid: HashSet<usize>,
}
enum Progress {
    Extra(Vec<tags::Meta>),
    Track(usize, Option<(Sound, Life)>),
    End,
}
impl Batch {
    fn start(&mut self, lib: &Library, dir: PathBuf, c: &Context, folders: Vec<PathBuf>) {
        self.stop.store(true, Relaxed);
        *self = Self { version: Some(lib.version), total: lib.songs.len(), ..Default::default() };
        let mut files = lib.songs.iter().map(|&i| (i, lib.all[i].meta.clone())).collect::<Vec<_>>();
        let base = lib.all.len();
        let known = lib.all.iter().map(|s| s.meta.path.clone()).collect::<HashSet<_>>();
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        let (stop, paused, ctx) = (self.stop.clone(), self.paused.clone(), c.clone());
        std::thread::spawn(move || {
            use windows::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_LOWEST};
            unsafe {
                let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_LOWEST);
            }
            let index = dir.join("faixas.json");
            let old: Vec<tags::Meta> = library::load(&index).unwrap_or_default();
            let extra = old.into_iter().filter(|m| !known.contains(&m.path) && folders.iter().any(|f| m.path.starts_with(f))).collect::<Vec<_>>();
            files.extend(extra.iter().cloned().enumerate().map(|(i, m)| (base + i, m)));
            if tx.send(Progress::Extra(extra)).is_err() {
                return;
            }
            if !stop.load(Relaxed) {
                let _ = library::store(&index, &files.iter().map(|s| &s.1).collect::<Vec<_>>());
            }
            for (i, meta) in files {
                let path = meta.path;
                while paused.load(Relaxed) && !stop.load(Relaxed) {
                    std::thread::sleep(Duration::from_millis(120));
                }
                if stop.load(Relaxed) {
                    break;
                }
                let value = std::panic::catch_unwind(|| lume::planet::history::cached(&dir, &path, &stop)).ok().flatten().map(|s| {
                    let life = library::load(&dir.join(format!("{:016x}.json", s.id))).unwrap_or_default();
                    (s, life)
                });
                if tx.send(Progress::Track(i, value)).is_err() {
                    break;
                }
                ctx.request_repaint();
            }
            let _ = tx.send(Progress::End);
            ctx.request_repaint();
        });
    }
    fn receive(&mut self) -> bool {
        let before = self.done;
        if let Some(rx) = &self.rx {
            while let Ok(message) = rx.try_recv() {
                let (i, data) = match message {
                    Progress::Extra(extra) => {
                        self.total += extra.len();
                        self.extra = extra;
                        continue;
                    }
                    Progress::Track(i, data) => (i, data),
                    Progress::End => {
                        self.retry = Some(Instant::now());
                        return true;
                    }
                };
                self.done += 1;
                if let Some(pair) = data {
                    self.files.insert(i, pair);
                } else {
                    self.invalid.insert(i);
                }
            }
        }
        before != self.done
    }
}
#[derive(Default)]
struct Route {
    list: Vec<Star>,
    at: usize,
    token: u64,
    filter: usize,
    /// Quando a faixa começou e quantas seguidas acabaram antes da hora.
    began: Option<Instant>,
    fails: u8,
}
impl Route {
    /// Uma faixa que acaba cedo demais não tocou. Sem internet, isso evita uma rajada de pedidos.
    fn ended(&mut self) -> bool {
        let secs = self.list.get(self.at).map_or(0., |s| s.secs);
        let short = self.began.is_some_and(|t| t.elapsed().as_secs_f32() < if secs > 0. { 6f32.min(secs * 0.5) } else { 6. });
        self.fails = if short { self.fails + 1 } else { 0 };
        self.fails < 4
    }
}
/// Faixas pedidas por vez, e quantas restam na fila quando ela pede mais.
const NEAR: usize = 25;
const REFILL: usize = 5;
/// O que o núcleo conta sobre a pessoa.
#[derive(Debug, Default, PartialEq)]
struct Totals {
    worlds: usize,
    heard: f64,
    frozen: usize,
    top: Option<u64>,
}
fn span(secs: f64) -> String {
    let m = (secs / 60.) as u64;
    if m >= 60 { format!("{} h {:02} min", m / 60, m % 60) } else { format!("{m} min") }
}
#[derive(Clone, Copy)]
struct Flight {
    from: Vec2,
    zoom: f32,
    start: f64,
    target: u64,
    waiting: Option<u64>,
}
#[derive(Default)]
pub(super) struct Galaxy {
    batch: Batch,
    version: Option<u64>,
    stars: Vec<Star>,
    dirty: bool,
    refresh: Option<Instant>,
    filter: usize,
    search: String,
    selected: Option<u64>,
    /// Resumo aberto pelo núcleo.
    core: bool,
    camera: Vec2,
    zoom: f32,
    flight: Option<Flight>,
    route: Route,
    serial: u64,
    texture: Option<TextureHandle>,
    anchor: HashMap<String, [f32; 2]>,
    simulated: bool,
    entered: bool,
    direct: Option<Star>,
    snapshot: bool,
    approved: Arc<AtomicBool>,
    notices: Option<Receiver<bool>>,
}
impl Galaxy {
    pub fn close(&mut self) {
        self.batch.stop.store(true, Relaxed)
    }
    pub fn in_queue(&self) -> bool {
        !self.route.list.is_empty()
    }
    pub fn cancel_route(&mut self) {
        self.route = Route::default();
    }
    fn rebuild(&mut self, lib: &Library, a: &mut atlas::Atlas, covers: &Covers, dir: &Path) {
        self.dirty = false;
        self.refresh = Some(Instant::now());
        self.version = Some(a.version);
        let old = self.anchor.len();
        if a.net.is_empty() && old > 0 {
            self.anchor.clear()
        }
        let mut ids = HashSet::new();
        let mut artists: HashMap<String, Vec2> = HashMap::new();
        let mut tracks: HashMap<(String, String), Vec<usize>> = HashMap::new();
        self.stars.clear();
        let all = lib.songs.iter().map(|&i| (i, &lib.all[i].meta)).chain(self.batch.extra.iter().enumerate().map(|(i, m)| (lib.all.len() + i, m)));
        for (i, m) in all {
            let off = self.batch.invalid.contains(&i);
            let (world, life) = match self.batch.files.get(&i) {
                Some(&v) => v,
                None if off => (Sound { id: seed(&m.path.to_string_lossy()), ..Default::default() }, Life::default()),
                _ => continue,
            };
            if !ids.insert(world.id) {
                continue;
            }
            let center = location(world);
            let artist = plain(&m.artist);
            if !artist.is_empty() {
                artists.entry(artist.clone()).or_insert(center);
            }
            let mut star = Star { world, life, off, title: m.title.clone(), artist: m.artist.clone(), secs: m.secs, path: Some(m.path.clone()), center, ..Default::default() };
            star.finish();
            if !off {
                tracks.entry((artist, plain(&m.title))).or_default().push(self.stars.len());
            }
            self.stars.push(star);
        }
        if let Some(s) = self.direct.as_ref()
            && ids.insert(s.world.id)
        {
            self.stars.push(s.clone());
        }
        a.fix_all(covers);
        let mut hits = HashMap::<usize, Vec<&Entry>>::new();
        let mut found = HashSet::new();
        let mut net = a.net.values().collect::<Vec<_>>();
        net.sort_unstable_by(|a, b| a.video.cmp(&b.video));
        for &e in &net {
            if let Some(indexes) = tracks.get(&(plain(&e.artist), plain(&e.title))) {
                let mut candidates = indexes.iter().copied().filter(|&i| {
                    let m = &self.stars[i];
                    e.confirms(&m.title, &m.artist, m.secs)
                });
                if let Some(i) = candidates.next()
                    && candidates.next().is_none()
                {
                    hits.entry(i).or_default().push(e)
                }
            }
        }
        for (i, matched) in hits {
            if let [e] = matched.as_slice() {
                let m = &mut self.stars[i];
                m.video = e.video.clone();
                m.life = atlas::together(m.life, e.life);
                found.insert(e.video.as_str());
            }
        }
        for e in net {
            if found.contains(e.video.as_str()) {
                continue;
            }
            let mut world = e.visual();
            if !ids.insert(world.id) {
                world.id = seed(&e.video);
                ids.insert(world.id);
            }
            let artist = plain(&e.artist);
            let mut base = artists.get(&artist).copied();
            if !artist.is_empty() {
                if self.batch.done == self.batch.total {
                    let anchor = *self.anchor.entry(artist.clone()).or_insert_with(|| base.unwrap_or_else(|| online_location(&artist, seed(&artist), None)).into());
                    base = Some(Vec2::from(anchor));
                } else if let Some(v) = self.anchor.get(&artist) {
                    base = Some(Vec2::from(*v))
                }
            }
            let center = online_location(&artist, world.id, base);
            let mut star = Star { world, life: e.life, title: e.title.clone(), artist: e.artist.clone(), secs: e.secs, video: e.video.clone(), off: e.off, center, ..Default::default() };
            star.finish();
            self.stars.push(star);
        }
        if self.anchor.len() != old {
            let _ = library::store(&dir.join("ancoras.json"), &self.anchor);
        }
    }
    /// As mais próximas de `star`, sem repetir as que já estão em `past`.
    fn neighbors(&self, star: &Star, net: bool, filter: usize, past: &[Star]) -> Vec<Star> {
        let mut seen = past.iter().map(|s| s.world.id).collect::<HashSet<_>>();
        let mut list = self.stars.iter().filter(|s| s.matches(filter, "") && s.playable(net) && seen.insert(s.world.id)).collect::<Vec<_>>();
        list.sort_unstable_by_key(|s| ((s.center - star.center).length_sq().to_bits(), s.world.id));
        list.into_iter().take(NEAR).cloned().collect()
    }
    /// Perto do fim, a fila segue com as vizinhas da primeira música que ainda não entraram.
    fn refill(&self, route: &mut Route, net: bool) {
        if route.at + REFILL >= route.list.len()
            && let Some(first) = route.list.first()
        {
            let more = self.neighbors(first, net, route.filter, &route.list);
            route.list.extend(more);
        }
    }
    fn totals(&self, today: u64) -> Totals {
        let mut t = Totals::default();
        let mut best = 0.;
        for s in &self.stars {
            t.worlds += 1;
            t.heard += s.life.heard;
            t.frozen += (s.life.ice(today) >= 0.5) as usize;
            if s.life.heard > best {
                best = s.life.heard;
                t.top = Some(s.world.id);
            }
        }
        t
    }
}
impl App {
    pub(super) fn poll_galaxy(&mut self, ctx: &Context) {
        let g = &mut self.galaxy;
        if let Some(rx) = &g.notices
            && let Ok(ok) = rx.try_recv()
        {
            g.notices = None;
            self.say(ctx, if ok { tr("Imagem salva em Imagens · Lume") } else { tr("Não foi possível salvar a imagem.") });
        }
        let g = &mut self.galaxy;
        if g.in_queue() && matches!(self.sleep, Sleep::Song) && self.sleep_seen && !(if self.tube { self.web.last } else { self.now.last }) {
            g.cancel_route();
        }
        if g.in_queue() && (g.route.token == self.now.neighbor_done || g.route.token == self.web.neighbor_done) {
            if g.route.ended() {
                self.skip_neighbor(true);
            } else {
                g.cancel_route();
            }
        }
        let g = &mut self.galaxy;
        if g.simulated {
            return;
        }
        let open = self.page == Page::Galaxy;
        if !open && let Some(f) = g.flight.take() {
            g.camera = f.from;
            g.zoom = f.zoom;
        }
        if open && !g.entered {
            g.anchor = library::load(&self.dir.join("planetas/ancoras.json")).unwrap_or_default();
            g.entered = true;
        }
        if !g.entered || self.scan.is_some() && g.batch.version.is_none() {
            return;
        }
        if open && !g.batch.invalid.is_empty() {
            ctx.request_repaint_after(Duration::from_secs(10));
        }
        if g.batch.version != Some(self.lib.version) || open && !g.batch.invalid.is_empty() && g.batch.retry.is_some_and(|at| at.elapsed() > Duration::from_secs(35)) {
            g.batch.start(&self.lib, self.dir.join("planetas"), ctx, self.prefs.folders.clone());
            g.dirty = true;
        }
        if g.batch.receive() || g.version != Some(self.atlas.version) {
            g.dirty = true;
        }
        if self.local()
            && let Some(path) = self.now.path.as_ref()
            && !self.lib.by_path.contains_key(path)
            && let Some((world, life)) = self.now.listening.read().1
            && self.galaxy.direct.as_ref().is_none_or(|s| s.world.id != world.id || s.life.heard != life.heard)
        {
            let mut s = Star { title: tags::nice(&tags::stem(path)), path: Some(path.clone()), secs: self.now.secs, center: location(world), world, life, ..Default::default() };
            s.finish();
            self.galaxy.direct = Some(s);
            self.galaxy.dirty = true;
        }
        if self.local()
            && let Some((sound, life)) = self.now.listening.read().1
            && let Some(i) = self.now.path.as_ref().and_then(|p| self.lib.by_path.get(p))
            && self.galaxy.batch.files.get(i).is_some_and(|v| v.1.heard != life.heard || v.0.id != sound.id)
        {
            self.galaxy.batch.files.insert(*i, (sound, life));
            if let Some(star) = self.galaxy.stars.iter_mut().find(|s| s.world.id == sound.id) {
                star.life = self.atlas.net.get(&star.video).map_or(life, |e| atlas::together(life, e.life));
            } else {
                self.galaxy.dirty = true;
            }
        }
        let g = &mut self.galaxy;
        if open && g.dirty {
            if g.batch.done == g.batch.total || g.refresh.is_none_or(|t| t.elapsed() > Duration::from_millis(480)) {
                g.rebuild(&self.lib, &mut self.atlas, &self.covers, &self.dir.join("planetas"));
            } else {
                ctx.request_repaint_after(Duration::from_millis(200))
            }
        }
    }
    fn start_neighbor(&mut self, mut route: Route) {
        self.galaxy.refill(&mut route, self.prefs.tube);
        while let Some(s) = route.list.get(route.at) {
            self.galaxy.serial += 1;
            route.token = self.galaxy.serial;
            route.began = Some(Instant::now());
            let id = route.token;
            if let Some(path) = &s.path
                && !(route.filter == 2 && !s.video.is_empty() && self.prefs.tube)
            {
                self.remote.chosen = None;
                self.leave_remote(true);
                self.engine.send(Cmd::Neighbor(path.clone(), id));
            } else if self.prefs.tube
                && let Some(e) = self.atlas.net.get(&s.video)
                && !e.off
            {
                let item = e.item();
                self.leave_remote(false);
                self.engine.send(Cmd::Pause);
                self.tube = true;
                self.web.neighbor(item, id);
            } else {
                route.at += 1;
                continue;
            }
            self.galaxy.route = route;
            return;
        }
        self.galaxy.cancel_route();
    }
    pub(super) fn skip_neighbor(&mut self, next: bool) {
        let mut route = std::mem::take(&mut self.galaxy.route);
        self.galaxy.refill(&mut route, self.prefs.tube);
        route.at = if next { route.at + 1 } else { route.at.saturating_sub(1) };
        if route.at >= route.list.len() {
            if self.tube {
                self.web.pause()
            } else {
                self.engine.send(Cmd::Pause)
            }
            return;
        }
        self.start_neighbor(route)
    }
    pub(super) fn neighbor_queue(&mut self, ui: &mut Ui, x: f32, w: f32, b: f32) {
        self.header(ui, x, w, tr("Fila"), tr("Tocar por aqui"));
        let mut jump = None;
        let route = &self.galaxy.route;
        ui.scope_builder(UiBuilder::new().max_rect(r(x - 8., 104., w + 16., b - 104.)), |ui| {
            ScrollArea::vertical().id_salt("near").show_rows(ui, shelf::queue_h(), route.list.len(), |ui, rows| {
                for n in rows {
                    let s = &route.list[n];
                    let (q, _) = ui.allocate_exact_size(vec2(w, shelf::queue_h()), Sense::hover());
                    if self.queue_row(ui, q, n, route.at, None, &s.title, &s.artist, s.secs, self.sounding()) {
                        jump = Some(n);
                    }
                }
            });
        });
        if let Some(at) = jump {
            let mut route = std::mem::take(&mut self.galaxy.route);
            route.at = at;
            self.start_neighbor(route);
        }
    }
}
/// Raio do núcleo, em coordenadas do disco.
const CORE: f32 = 0.085;
const WHITE: Color32 = Color32::from_rgb(242, 245, 255);
const DIM: Color32 = Color32::from_rgb(167, 183, 207);
const GOLD: Color32 = Color32::from_rgb(255, 205, 135);
const INK: Color32 = Color32::from_rgba_premultiplied(10, 16, 29, 231);
fn soft(t: f32) -> f32 {
    let x = t.clamp(0., 1.);
    x * x * (3. - 2. * x)
}
fn button(ui: &Ui, q: Rect, text: &str, on: bool) -> bool {
    let resp = d::hit(ui, q, text, (q.left() as i32, q.top() as i32));
    d::fill(
        ui,
        q,
        18,
        if on {
            GOLD
        } else if resp.hovered() {
            Color32::from_rgb(44, 58, 80)
        } else {
            INK
        },
    );
    ui.painter().rect_stroke(q, 18, Stroke::new(1., Color32::from_white_alpha(35)), StrokeKind::Inside);
    d::centered(ui, q.center().x, q.center().y, q.width() - 10., text, bold(14.), if on { INK } else { WHITE });
    resp.clicked()
}
fn sprite(ctx: &Context) -> TextureHandle {
    let mut pixels = vec![];
    for y in 0..96 {
        for x in 0..96 {
            let r = vec2(x as f32 - 47.5, y as f32 - 47.5).length() / 48.;
            let lum = (1.55 * (-r * r * 145.).exp() + 0.48 * (-r * 6.).exp() + 0.15 * (-r * r * 6.).exp()) * (1. - soft((r - 0.68) / 0.32));
            pixels.push(Color32::from_white_alpha((lum * 255.) as u8));
        }
    }
    ctx.load_texture("starlight", ColorImage::new([96, 96], pixels), TextureOptions::LINEAR)
}
impl Galaxy {
    fn focus(&mut self, id: u64) {
        if let Some(s) = self.stars.iter().find(|s| s.world.id == id) {
            self.selected = Some(id);
            self.camera = s.center;
            self.zoom = self.zoom.max(10.);
        }
    }
    fn paint(&mut self, ui: &Ui, q: Rect, now: Option<u64>, low: bool) -> Option<u64> {
        let t = ui.input(|i| i.time);
        let factor = (q.width() * 0.435).min(q.height() * 0.588);
        if self.zoom == 0. {
            self.zoom = 1.
        }
        let mut flight = 0.;
        if let Some(f) = self.flight
            && let Some(star) = self.stars.iter().find(|s| s.world.id == f.target)
        {
            flight = soft(((t - f.start) / 3.35) as f32);
            self.camera = f.from + (star.center - f.from) * soft(flight * 1.45);
            self.zoom = f.zoom * (60. / f.zoom).powf(flight);
            ui.ctx().request_repaint();
        }
        let scale = factor * self.zoom;
        let mut plane = World([[0.; 4]; 22]);
        plane.0[0] = [0., 2. * scale / q.height(), self.camera.x, self.camera.y];
        plane.0[1] = [0., -1., 8.3, (!low) as u8 as f32];
        let painter = ui.painter().with_clip_rect(q);
        painter.add(egui::PaintCallback { rect: q, callback: Arc::new(plane) });
        let mut stars = Mesh::with_texture(self.texture.get_or_insert_with(|| sprite(ui.ctx())).id());
        let mouse = ui.input(|i| i.pointer.hover_pos()).map(|p| ui.ctx().layer_transform_to_global(ui.layer_id()).map_or(p, |t| t.inverse() * p));
        let query = plain(&self.search);
        let today = planet::today();
        let mut hover = None;
        let mut best = f32::INFINITY;
        let mut near = vec![];
        let mut markers = vec![];
        let sparse = soft((65. - self.stars.len() as f32) / 55.);
        let sparse_glow = soft((450. - self.stars.len() as f32) / 425.);
        let detail = (soft((self.zoom - 4.) / 7.) + sparse * 2.).min(1.);
        let top = self.totals(today).top;
        let crowd = (700. / self.stars.len().max(1) as f32).powf(0.23).clamp(0.47, 1.);
        for (index, s) in self.stars.iter().enumerate() {
            let p = q.center() + (s.center - self.camera) * scale;
            let chosen = Some(s.world.id) == self.selected;
            let current = Some(s.world.id) == now;
            let hit = s.matches(self.filter, &query);
            if !s.matches(self.filter, "") {
                continue;
            }
            let rad = (scale * 0.0059 + 22. * sparse * (1. - flight)) * (0.76 + 0.4 * unit(s.world.id.rotate_left(9)));
            if !q.expand(30. + rad * 2.).contains(p) {
                continue;
            }
            if let Some(m) = mouse
                && hit
            {
                let distance = p.distance(m);
                if distance < best && distance < rad.max(14.) {
                    best = distance;
                    hover = Some(s.world.id);
                }
            }
            let age = s.life.age();
            let ice = s.life.ice(today);
            let fade = if s.off {
                0.21
            } else if !hit {
                0.11
            } else {
                1.
            };
            let bright = (0.64 + age * 0.36 + 0.25 * sparse_glow) * (1. - ice * 0.65) * fade;
            let mut tint = d::mix(s.tint, Color32::from_rgb(112, 174, 240), ice);
            if chosen || current {
                tint = GOLD;
            }
            let radius = (8. + sparse_glow * 15. + age * 11. + unit(s.world.id) * 6.) * (crowd + self.zoom.ln() * 0.37);
            let c = tint.gamma_multiply(bright.min(1.));
            let core = Color32::from_rgb_additive(c.r(), c.g(), c.b());
            let rect = Rect::from_center_size(p, Vec2::splat(radius * 2.));
            stars.add_rect_with_uv(rect, Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)), core);
            // Coroa da mais ouvida: um halo dourado e quatro raios finos.
            if Some(s.world.id) == top && hit && !s.off {
                let size = radius.max(rad * 1.5 * detail);
                let glow = |k: f32| {
                    let c = GOLD.gamma_multiply(k * (1. - flight));
                    Color32::from_rgb_additive(c.r(), c.g(), c.b())
                };
                for (shape, k) in [(vec2(5., 5.), 0.42), (vec2(8.5, 0.55), 0.8), (vec2(0.55, 8.5), 0.8)] {
                    stars.add_rect_with_uv(Rect::from_center_size(p, shape * size), Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)), glow(k));
                }
            }
            if current || chosen {
                markers.push((p, rad, current));
            }
            if detail > 0. && hit && !s.off && (chosen || current || p.distance(q.center()) < q.height() * 0.82) {
                near.push((if chosen { 0. } else { p.distance(q.center()) }, index, p, rad));
            }
        }
        painter.add(Shape::mesh(stars));
        near.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        let mut occupied = Vec::new();
        let mut visible = vec![];
        for (_, index, p, rad) in near {
            if visible.len() >= if low { 5 } else { 10 } {
                break;
            }
            if occupied.iter().any(|&(c, r): &(Pos2, f32)| p.distance(c) < (r + rad) * 1.22) {
                continue;
            }
            occupied.push((p, rad));
            visible.push((index, p, rad));
        }
        for (index, p, rad) in visible.into_iter().rev() {
            let s = &self.stars[index];
            let chosen = Some(s.world.id) == self.selected;
            let end = if chosen { soft((flight - 0.70) / 0.30) } else { 0. };
            let mut f = s.world.frame(0., -0.17, 1., 0., [0.; 3], s.life.age(), s.life.ice(today), low || rad < 100.);
            f.0[11][3] = -detail;
            let size = Vec2::splat(rad * 5.2) * (1. - end) + q.size() * end;
            f.0[0][1] *= 0.62;
            if end > 0. {
                f.0[0][1] = (f.0[0][1] * rad * 5.2 * (1. - end) + f.0[0][1] / 0.62 * q.height() * end) / size.y;
                f.0[11][3] = -1. - soft((end - 0.62) / 0.38);
            }
            painter.add(egui::PaintCallback { rect: Rect::from_center_size(p, size), callback: Arc::new(f) });
        }
        if flight == 0. && !self.snapshot {
            if hover.is_none() && mouse.is_some_and(|m| self.heart(q, m)) {
                let c = q.center() - self.camera * scale;
                painter.circle_stroke(c, (scale * CORE).max(16.), Stroke::new(1., Color32::from_white_alpha(if self.core { 120 } else { 70 })));
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            for (p, r, playing) in markers {
                let radius = if detail > 0.5 { r * 1.16 + 9. } else { 12. };
                let color = if playing { GOLD } else { WHITE };
                painter.circle_stroke(p, radius, Stroke::new(1.4, color));
                if playing {
                    painter.circle_stroke(p, radius + 4., Stroke::new(1., GOLD.gamma_multiply(0.5)));
                }
            }
            if let Some(id) = hover
                && let Some(s) = self.stars.iter().find(|s| s.world.id == id)
            {
                let p = q.center() + (s.center - self.camera) * scale;
                painter.circle_stroke(p, 10., Stroke::new(1., WHITE));
                let x = (p.x - 110.).clamp(6., q.width() - 226.);
                let y = if p.y > 141. { p.y - 76. } else { p.y + 20. };
                let tip = r(x, y, 220., 53.);
                d::fill(ui, tip, 12, INK);
                d::centered(ui, x + 110., y + 16., 196., &s.title, bold(14.), WHITE);
                d::centered(ui, x + 110., y + 36., 196., &s.artist, font(13.), DIM);
            }
        }
        hover
    }
    /// O ponteiro está sobre o núcleo.
    fn heart(&self, q: Rect, p: Pos2) -> bool {
        let scale = (q.width() * 0.435).min(q.height() * 0.588) * self.zoom;
        p.distance(q.center() - self.camera * scale) < (scale * CORE).max(16.)
    }
    fn capture(&mut self, ui: &Ui, dir: PathBuf) {
        self.snapshot = true;
        let approved = Arc::new(AtomicBool::new(false));
        self.approved = approved.clone();
        let (tx, rx) = mpsc::channel();
        self.notices = Some(rx);
        let ctx = ui.ctx().clone();
        ui.ctx().send_viewport_cmd(ViewportCommand::Screenshot(ScreenshotCallback::new(move |im| {
            if !approved.load(Relaxed) {
                let _ = tx.send(false);
                return;
            }
            let w = im.width();
            let h = im.height();
            let bytes = im.pixels.chunks_exact(im.width()).take(h).flat_map(|line| line[..w].iter().flat_map(|p| p.to_array())).collect::<Vec<_>>();
            std::thread::spawn(move || {
                let id = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_millis();
                let ok = std::fs::create_dir_all(&dir).is_ok() && image::save_buffer(dir.join(format!("Lume-{id}.png")), &bytes, w as u32, h as u32, image::ColorType::Rgba8).is_ok();
                let _ = tx.send(ok);
                ctx.request_repaint();
            });
        })));
    }
}
fn pictures(_dir: &Path) -> PathBuf {
    #[cfg(feature = "roteiro")]
    if std::env::var_os("LUME_TESTE_FOTOS").is_some() {
        return _dir.join("fotos");
    }
    scan::env_dir("USERPROFILE").join("Pictures").join("Lume")
}

impl App {
    // O backend do Windows atende o pedido de captura no quadro seguinte.
    pub(super) fn clean_photo(&mut self, ui: &mut Ui) -> bool {
        if !self.galaxy.snapshot {
            return false;
        }
        let rect = ui.ctx().content_rect();
        let valid = if self.mini {
            false
        } else if self.page == Page::Galaxy {
            self.galaxy.paint(ui, rect, None, self.planet.low);
            true
        } else if self.page == Page::Now && self.planet.on && !self.web.song.ad && self.planet.ready() {
            self.planet.scene(ui, rect, &self.engine.loud, if self.tube { self.web.song.active } else { self.now.playing });
            true
        } else {
            false
        };
        self.galaxy.approved.store(valid, Relaxed);
        self.galaxy.snapshot = false;
        ui.ctx().request_repaint();
        valid
    }
    pub(super) fn planet_photo(&mut self, ui: &Ui, left: f32) {
        let pos = pos2(left - 26., 36.);
        if d::tool(ui, pos, ic::DOWNLOAD, tr("Salvar imagem"), false, true) {
            self.galaxy.capture(ui, pictures(&self.dir));
            ui.ctx().request_repaint()
        }
    }
    pub(super) fn galaxy_page(&mut self, ui: &mut Ui, q: Rect) {
        let w = q.width();
        let h = q.height();
        let net = self.prefs.tube;
        let current = self.galaxy.stars.iter().find(|s| if self.tube { !s.video.is_empty() && s.video == self.web.song.video } else { s.path.is_some() && s.path == self.now.path }).map(|s| s.world.id);
        let g = &mut self.galaxy;
        if g.stars.len() == 1 && g.selected.is_none() && g.search.is_empty() && g.filter == 0 {
            g.selected = Some(g.stars[0].world.id);
        }
        let hover = g.paint(ui, q, current, self.planet.low);
        let t = ui.input(|i| i.time);
        let ctx = ui.ctx().clone();
        let pressed = |k| ctx.input(|i| i.key_pressed(k));
        if let Some(f) = g.flight {
            if pressed(Key::Escape) {
                g.camera = f.from;
                g.zoom = f.zoom;
                g.flight = None;
            } else if let Some(started) = f.waiting {
                // O motor troca a faixa em outra thread. Sustenta o último quadro
                // até o primeiro quadro da tela Planeta estar pronto.
                let ready = self.tube || self.now.started != started && self.now.listening.read().0;
                if ready || !g.in_queue() || t - f.start > 12. {
                    g.camera = f.from;
                    g.zoom = f.zoom;
                    g.flight = None;
                    if g.in_queue() {
                        self.planet.on = true;
                        self.go(Page::Now);
                    }
                } else {
                    ctx.request_repaint_after(Duration::from_millis(32));
                }
            } else if t - f.start >= 3.35 {
                if let Some(s) = g.stars.iter().find(|s| s.world.id == f.target) {
                    let list = g.neighbors(s, net, g.filter, &[]);
                    let filter = g.filter;
                    g.flight = Some(Flight { waiting: Some(self.now.started), ..f });
                    self.start_neighbor(Route { list, filter, ..Default::default() });
                } else {
                    g.flight = None;
                }
            }
            return;
        }
        if pressed(Key::Escape) {
            if !std::mem::take(&mut g.core) {
                self.go_back();
            }
            ctx.request_repaint();
            return;
        }
        let canvas = ui.interact(r(0., 76., w, h - 152.), Id::unique("disc"), Sense::click_and_drag());
        if canvas.dragged() {
            g.camera -= canvas.drag_delta() / ((w * 0.435).min(h * 0.588) * g.zoom);
            ui.ctx().request_repaint();
        }
        if canvas.clicked() {
            g.selected = hover;
            g.core = hover.is_none() && !g.core && canvas.interact_pointer_pos().is_some_and(|p| g.heart(q, p));
            ui.ctx().request_repaint();
        }
        let mut fly = canvas.double_clicked() && hover.is_some();

        if fly {
            g.selected = hover
        }
        if d::hit(ui, r(12., 17., 42., 42.), tr("Voltar"), 1).clicked() {
            self.go_back();
            return;
        }
        d::icon(ui, pos2(32., 38.), ic::BACK, 19., WHITE);
        if w >= 825. {
            d::text(ui, 62., 37., 140., tr("Galáxia"), title(23.), WHITE);
        }
        let tight = w < 1080.;
        let field = r(
            if w < 825. {
                60.
            } else if tight {
                180.
            } else {
                226.
            },
            18.,
            if w < 825. {
                (w - 528.).min(220.)
            } else if tight {
                194.
            } else {
                (w * 0.26).min(430.)
            },
            38.,
        );
        d::fill(ui, field, 19, INK);
        ui.painter().rect_stroke(field, 19, Stroke::new(1., Color32::from_white_alpha(46)), StrokeKind::Inside);
        d::icon(ui, field.left_center() + vec2(21., 0.), ic::SEARCH, 15., DIM);
        let input = ui.put(
            r(field.left() + 39., field.top() + 7., field.width() - 68., 24.),
            TextEdit::singleline(&mut g.search).id(Id::unique("skysearch")).frame(Frame::NONE).margin(Margin::ZERO).hint_text(RichText::new(tr("Buscar")).color(DIM)).font(font(15.)).text_color(WHITE).char_limit(100),
        );
        if ui.input(|i| i.modifiers.command && i.key_pressed(Key::F) || i.events.iter().any(|e| matches!(e,Event::Key{key:Key::F,modifiers,pressed:true,..} if modifiers.command || modifiers.ctrl))) {
            input.request_focus();
        }
        if !g.search.is_empty() {
            let x = field.right() - 18.;
            d::icon(ui, pos2(x, 37.), ic::CLOSE, 12., WHITE);
            if d::hit(ui, r(x - 14., 22., 28., 30.), tr("Limpar busca"), 22).clicked() {
                g.search.clear();
                g.selected = None;
            }
        }
        let mut change = input.changed();
        let mut x = field.right() + 16.;
        for (i, label) in [tr("Tudo"), "PC", "YouTube"].into_iter().enumerate() {
            let width = [65., 49., 87.][i];
            if button(ui, r(x, 20., width, 34.), label, g.filter == i) {
                g.filter = i;
                change = true;
            }
            x += width + 6.;
        }
        if button(ui, r(w - 216., 20., 146., 34.), tr("Música atual"), false) {
            g.search.clear();
            g.filter = 0;
            g.core = false;
            if let Some(id) = current {
                g.focus(id)
            } else {
                g.camera = Vec2::ZERO;
                g.zoom = 1.;
            }
        }
        d::icon(ui, pos2(w - 39., 37.), ic::DOWNLOAD, 18., WHITE);
        if d::hit(ui, r(w - 61., 16., 43., 42.), tr("Salvar imagem"), 8).on_hover_text(tr("Salvar imagem")).clicked() {
            g.capture(ui, pictures(&self.dir));
            ui.ctx().request_repaint()
        }
        let query = plain(&g.search);
        let matches = g.stars.iter().filter(|s| s.matches(g.filter, &query)).collect::<Vec<_>>();
        let count = matches.len();
        if change {
            g.core = false;
            g.selected = if query.is_empty() { None } else { matches.first().map(|s| s.world.id) };
            g.camera = Vec2::ZERO;
            g.zoom = 1.;
            ui.ctx().request_repaint()
        }
        if count > 0 && (!input.has_focus() || pressed(Key::ArrowDown) || pressed(Key::ArrowUp)) {
            let back = pressed(Key::ArrowLeft) || pressed(Key::ArrowUp);
            if back || pressed(Key::ArrowRight) || pressed(Key::ArrowDown) {
                let i = matches.iter().position(|s| Some(s.world.id) == g.selected).map_or(0, |i| if back { (i + count - 1) % count } else { (i + 1) % count });
                let s = matches[i];
                g.selected = Some(s.world.id);
                g.core = false;
                if g.zoom > 1.2 {
                    g.camera = s.center;
                }
                ui.ctx().request_repaint();
            }
        }
        fly |= pressed(Key::Enter) && g.selected.is_some();
        let mut wheel = if canvas.hovered() { ui.input(|i| i.smooth_scroll_delta.y) * 0.0045 } else { 0. };
        if !input.has_focus() {
            if pressed(Key::Plus) || pressed(Key::Equals) {
                wheel = 0.54
            }
            if pressed(Key::Minus) {
                wheel = -0.54
            }
            if pressed(Key::Home) {
                g.camera = Vec2::ZERO;
                g.zoom = 1.;
                g.selected = None;
            }
        }
        if wheel != 0. {
            let before = g.zoom;
            g.zoom = (g.zoom * wheel.exp()).clamp(0.64, 85.);
            if let Some(p) = canvas.hover_pos()
                && canvas.hovered()
            {
                g.camera += (p - q.center()) / ((w * 0.435).min(h * 0.588)) * (1. / before - 1. / g.zoom);
            } else if let Some(s) = matches.iter().find(|s| Some(s.world.id) == g.selected) {
                g.camera = s.center;
            }
            ui.ctx().request_repaint();
        }
        if count == 0 {
            let text = if g.batch.done < g.batch.total {
                tr("Analisando a música…")
            } else if g.stars.is_empty() {
                tr("Adicione músicas ou abra uma playlist para formar sua galáxia.")
            } else {
                tr("Nenhuma música encontrada")
            };
            d::fill(ui, r(w * 0.5 - 310., h * 0.5 - 25., 620., 50.), 23, INK);
            d::centered(ui, w * 0.5, h * 0.5, 599., text, bold(16.), WHITE);
        }
        let bottom = h - 43.;
        if g.batch.done < g.batch.total {
            let paused = g.batch.paused.load(Relaxed);
            let text = format!("{}  ·  {} / {}", if paused { tr("Retomar análise") } else { tr("Pausar") }, g.batch.done, g.batch.total);
            if button(ui, r(24., 74., 221., 33.), &text, false) {
                g.batch.paused.store(!paused, Relaxed);
            }
        } else if !g.batch.invalid.is_empty() {
            if button(ui, r(24., 74., 233., 33.), &format!("{}  ·  {}", tr("Tentar novamente"), g.batch.invalid.len()), false) {
                g.batch.version = None;
            }
        }
        if g.core {
            let t = g.totals(planet::today());
            let best = t.top.and_then(|id| g.stars.iter().find(|s| s.world.id == id));
            let name = best.map_or("–".to_owned(), |s| s.title.clone());
            let cells = [(tr("Tempo ouvido"), span(t.heard)), (tr("Planetas"), t.worlds.to_string()), (tr("Congelados"), t.frozen.to_string()), (tr("Mais ouvida"), name)];
            d::fill(ui, r(22., h - 80., w - 44., 68.), 19, INK);
            let head = if w < 1080. { 0. } else { 190. };
            if head > 0. {
                d::text(ui, 45., bottom, head - 20., tr("Sua galáxia"), title(19.), GOLD);
            }
            let left = 45. + head;
            let room = w - 90. - head;
            let mut x = left;
            for (i, (label, value)) in cells.iter().enumerate() {
                let wide = room * [0.21, 0.16, 0.18, 0.45][i];
                d::text(ui, x, bottom - 12., wide - 16., value, bold(18.), WHITE);
                d::text(ui, x, bottom + 11., wide - 16., label, font(13.), DIM);
                if i == 3 && best.is_some() && d::hit(ui, r(x - 10., h - 76., wide, 60.), label, 31).clicked() {
                    g.core = false;
                    g.focus(t.top.unwrap());
                    ui.ctx().request_repaint();
                    return;
                }
                x += wide;
            }
        } else if let Some(s) = matches.iter().find(|s| Some(s.world.id) == g.selected) {
            let source = match (s.path.is_some(), s.video.is_empty()) {
                (true, false) => "PC + YouTube",
                (true, true) => "PC",
                _ => "YouTube Music",
            };
            d::fill(ui, r(22., h - 80., w - 44., 68.), 19, INK);
            d::text(ui, 45., bottom - 14., w - 260., &s.title, bold(18.), WHITE);
            d::text(ui, 45., bottom + 10., w - 260., &format!("{source}   ·   {}", s.artist), font(14.), DIM);
            if s.playable(net) {
                fly |= button(ui, r(w - 167., bottom - 22., 124., 37.), tr("Tocar"), true);
                if fly {
                    g.flight = Some(Flight { from: g.camera, zoom: g.zoom, start: t, target: s.world.id, waiting: None });
                    ui.ctx().request_repaint();
                }
            } else {
                d::text(ui, w - 236., bottom, 190., tr("Indisponível"), font(15.), DIM);
            }
        } else {
            d::text(ui, 32., bottom, 220., &d::plural(count, tr("música"), tr("músicas")), bold(15.), WHITE);
            d::centered(ui, w * 0.5, bottom, w - 380., tr("Arraste para mover  ·  Role para aproximar  ·  Clique duplo para tocar"), font(14.), DIM);
            if button(ui, r(w - 168., bottom - 17., 140., 34.), tr("Visão geral"), false) {
                g.camera = Vec2::ZERO;
                g.zoom = 1.;
                ui.ctx().request_repaint()
            }
        }
    }
}

#[cfg(feature = "roteiro")]
impl App {
    pub fn map_status(&self) {
        let g = &self.galaxy;
        eprintln!(
            "map n={} filtered={} selected={:?} zoom={:.3} pos={:?} queue={}/{} scan={}/{} failed={} paused={} page={:?}",
            g.stars.len(),
            g.stars.iter().filter(|s| s.matches(g.filter, &plain(&g.search))).count(),
            g.stars.iter().find(|s| Some(s.world.id) == g.selected).map(|s| &s.title),
            g.zoom,
            g.camera,
            g.route.at,
            g.route.list.len(),
            g.batch.done,
            g.batch.total,
            g.batch.invalid.len(),
            g.batch.paused.load(Relaxed),
            self.page
        );
    }
    pub fn test_map(&mut self, n: usize, zoom: f32) {
        let g = &mut self.galaxy;
        g.simulated = true;
        g.zoom = zoom;
        g.stars.clear();
        g.selected = None;
        g.camera = Vec2::ZERO;
        let path = std::env::current_dir().unwrap().join("entrega/faixas/3 - Cedro.wav");
        let cedro = lume::planet::history::cached(&self.dir.join("planetas"), &path, &Default::default()).unwrap();
        for i in 0..n {
            let net = i % 3 == 1;
            let artist = format!("{} {:03}", ["Aurora", "Litoral", "Vento", "Pomar", "Nave", "Azimute", "Solar", "Cais"][i % 8], i / 32);
            let title = if i == 0 { "Cedro".to_owned() } else { format!("{} {:03}", ["Tarde", "Vidro", "Norte", "Praia", "Trilha", "Vale", "Abril", "Terra", "Céu", "Maré"][i % 10], i) };
            let e = Entry { title: title.clone(), artist: artist.clone(), ..Default::default() };
            let mut world = e.visual();
            if i == 0 {
                world = cedro
            }
            let id = world.id;
            let secs = (unit(id.rotate_left(23))).powi(4) * 2800.;
            let center = if net { online_location(&artist, id, None) } else { location(world) };
            let life = Life { heard: secs as f64, last: planet::today(), frost: if id % 9 == 0 { 1. } else { 0. } };
            let mut s = Star { title, artist, center, life, world, secs: 32., video: if net { format!("mock-{i}") } else { String::new() }, path: (!net).then(|| path.clone()), ..Default::default() };
            s.finish();
            g.stars.push(s);
        }
        if zoom > 1. && n > 0 {
            g.camera = g.stars[0].center;
        }
        self.go(Page::Galaxy);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn test_star(id: u64, x: f32, net: bool) -> Star {
        let mut s = Star {
            world: Sound { id, ..Default::default() },
            title: "Água e céu".into(),
            artist: "Três".into(),
            center: vec2(x, 0.),
            path: (!net).then(|| PathBuf::from(format!("{id}.wav"))),
            video: if net { id.to_string() } else { String::new() },
            ..Default::default()
        };
        s.finish();
        s
    }
    #[test]
    fn mixed_order_without_repeats() {
        let mut g = Galaxy::default();
        g.stars = vec![test_star(1, 0., false), test_star(2, 0.4, true), test_star(3, 0.1, true), test_star(4, 0.2, false), test_star(3, 0.1, true)];
        let list = |g: &Galaxy, net| g.neighbors(&g.stars[0], net, g.filter, &[]).into_iter().map(|s| s.world.id).collect::<Vec<_>>();
        assert_eq!(list(&g, true), [1, 3, 4, 2]);
        assert_eq!(list(&g, false), [1, 4]);
        g.stars[3].off = true;
        assert_eq!(list(&g, false), [1]);
        g.filter = 2;
        assert_eq!(list(&g, true), [3, 2]);
        assert!(g.stars[0].matches(1, &plain("AGUA")));
        assert!(!g.stars[0].matches(2, ""));
        assert!(g.stars[1].matches(2, &plain("tres")));
    }
    #[test]
    fn fixed_catalog_coordinates() {
        let world = Sound { id: 928181, width: 0.31, air: 0.12, bass: 0.73, power: 0.3, rhythm: 1.4, ..Default::default() };
        let p = location(world);
        let artist = online_location("a", 100, Some(p));
        assert!((artist - p).length() < 0.06);
        let mut many = vec![];
        for id in 0..10000 {
            many.push(location(Sound { id, ..world }));
        }
        let loaded: Sound = serde_json::from_slice(&serde_json::to_vec(&world).unwrap()).unwrap();
        assert_eq!(location(loaded), p);
        assert_eq!(online_location("a", 100, Some(p)), artist);
        assert!((p - location(Sound { id: 42, ..world })).length() < 0.5);
    }
    #[test]
    fn queue_goes_on_without_repeats() {
        let mut g = Galaxy::default();
        g.stars = (0..60).map(|i| test_star(i + 1, i as f32 * 0.01, i % 2 == 1)).collect();
        let mut route = Route { list: g.neighbors(&g.stars[0], true, 0, &[]), ..Default::default() };
        assert_eq!(route.list.len(), 25);
        for at in 0..60 {
            route.at = at;
            g.refill(&mut route, true);
            assert!(route.list.len() > at);
        }
        assert_eq!(route.list.iter().map(|s| s.world.id).collect::<Vec<_>>(), (1..=60).collect::<Vec<_>>());
    }
    #[test]
    fn offline_stops_soon() {
        let mut route = Route { list: vec![test_star(1, 0., true)], began: Some(Instant::now()), ..Default::default() };
        assert_eq!([(); 4].map(|_| route.ended()), [true, true, true, false]);
        route.began = Instant::now().checked_sub(Duration::from_secs(30));
        assert!(route.ended());
        assert_eq!(route.fails, 0);
    }
    #[test]
    fn core_counts() {
        let mut g = Galaxy::default();
        g.stars = vec![test_star(1, 0., false), test_star(2, 0.1, true), test_star(3, 0.2, false)];
        assert_eq!(g.totals(0).top, None);
        g.stars[1].life = Life { heard: 3900., last: 1000, frost: 0. };
        g.stars[2].life = Life { heard: 60., last: 1000, frost: 1. };
        assert_eq!(g.totals(1000), Totals { worlds: 3, heard: 3960., frozen: 1, top: Some(2) });
        assert_eq!(span(3960.), "1 h 06 min");
        assert_eq!(span(59.), "0 min");
    }
    #[test]
    fn one_and_empty() {
        let mut g = Galaxy::default();
        let s = test_star(1, 0., false);
        assert!(g.neighbors(&s, true, 0, &[]).is_empty());
        assert_eq!(g.totals(0), Totals::default());
        g.stars.push(s.clone());
        assert_eq!(g.neighbors(&s, true, 0, &[]).len(), 1);
        g.focus(1);
        assert_eq!(g.selected, Some(1));
    }
}
