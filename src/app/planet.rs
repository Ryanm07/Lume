use super::*;
use lume::planet::{self, Life, Sound};
use std::sync::atomic::AtomicBool;

fn today() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs()
}
fn file(dir: &Path, id: u64) -> PathBuf {
    dir.join("planetas").join(format!("{id:016x}.json"))
}
struct Pending(Receiver<Option<(Sound, Life)>>, Arc<AtomicBool>);
impl Drop for Pending {
    fn drop(&mut self) {
        self.1.store(true, Relaxed)
    }
}

#[derive(Default)]
pub(super) struct Planet {
    pub on: bool,
    pub low: bool,
    path: Option<PathBuf>,
    pending: Option<Pending>,
    data: Option<(Sound, Life)>,
    started: u64,
    progress: f32,
    credited: f32,
    previous: f32,
    tick: Option<Instant>,
    dirty: f32,
    rotation: Vec2,
    zoom: f32,
    time: f32,
    levels: [f32; 3],
    baseline: f32,
    #[cfg(feature = "roteiro")]
    pub phase: Option<u8>,
    #[cfg(feature = "roteiro")]
    pub clean: bool,
}
impl Planet {
    fn simulation(&self) -> bool {
        #[cfg(feature = "roteiro")]
        {
            self.phase.is_some()
        }
        #[cfg(not(feature = "roteiro"))]
        {
            false
        }
    }
    pub fn save(&mut self, dir: &Path) {
        if !self.simulation()
            && self.dirty > 0.
            && let Some((s, l)) = self.data
            && library::store(&file(dir, s.id), &l).is_ok()
        {
            self.dirty = 0.
        }
    }
    pub fn update(&mut self, dir: &Path, local: bool, now: &Now, ctx: &Context) {
        let path = now.path.as_ref().filter(|_| self.on && local);
        if path != self.path.as_ref() {
            self.save(dir);
            self.pending = None;
            self.path = path.cloned();
            self.data = None;
            self.started = now.started;
            self.progress = 0.;
            self.credited = 0.;
            self.tick = None;
            self.previous = now.pos;
            self.dirty = 0.;
            self.time = 0.;
            self.levels = [0.; 3];
            self.rotation = Vec2::ZERO;
            self.zoom = 1.;
            self.baseline = 0.;
            if let Some(p) = path.cloned() {
                let (tx, rx) = mpsc::channel();
                let stop = Arc::new(AtomicBool::new(false));
                self.pending = Some(Pending(rx, stop.clone()));
                let wake = ctx.clone();
                let dir = dir.to_owned();
                let sim = self.simulation();
                let _ = std::thread::Builder::new().name("planeta".into()).spawn(move || {
                    use windows::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_LOWEST};
                    unsafe {
                        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_LOWEST);
                    }
                    let result = std::panic::catch_unwind(|| planet::analyze(&p, &stop)).ok().flatten().map(|s| {
                        let l = if sim { Life::default() } else { library::load(&file(&dir, s.id)).unwrap_or_default() };
                        (s, l)
                    });
                    if tx.send(result).is_ok() {
                        wake.request_repaint()
                    }
                });
            }
        }
        if path.is_none() {
            return;
        }
        if let Some(pending) = &self.pending {
            match pending.0.try_recv() {
                Ok(x) => {
                    self.data = x;
                    self.pending = None;
                }
                Err(mpsc::TryRecvError::Disconnected) => self.pending = None,
                _ => {}
            }
        }
        if self.started != now.started {
            self.started = now.started;
            self.progress = 0.;
            self.credited = 0.;
            self.previous = now.pos;
        }
        let t = Instant::now();
        let dt = self.tick.replace(t).map_or(0., |v| t.duration_since(v).as_secs_f32());
        let change = now.pos - self.previous;
        self.previous = now.pos;
        if now.playing && !self.simulation() && change > 0. && change <= dt + 0.18 {
            self.progress += change;
            let threshold = if now.secs > 0. { (now.secs * 0.65).min(20.) } else { 20. };
            if self.progress >= threshold
                && let Some((_, l)) = &mut self.data
            {
                let amount = self.progress - self.credited;
                self.credited = self.progress;
                l.grow(today(), amount);
                self.dirty += amount;
                if self.dirty > 20. {
                    self.save(dir)
                }
            }
        }
    }
    pub(super) fn scene(&mut self, ui: &mut Ui, q: Rect, loud: &lume::mood::Loud, playing: bool) {
        let response = ui.interact(q, ui.scope_id().with("planet"), Sense::drag());
        if response.dragged() {
            self.rotation += response.drag_delta() * vec2(-1., 1.) * (3. / q.height());
            self.rotation.y = self.rotation.y.clamp(-1.55, 1.55);
        }
        if response.hovered() {
            self.zoom = (self.zoom * (ui.input(|i| i.smooth_scroll_delta.y) * 0.002).exp()).clamp(0.55, 2.6)
        }
        let Some((s, l)) = self.data else {
            d::centered(ui, q.center().x, q.center().y, q.width(), if self.pending.is_some() { tr("Analisando a música…") } else { tr("Não foi possível criar o planeta.") }, font(16.), hue().text);
            return;
        };
        let dt = ui.input(|i| i.unstable_dt).clamp(0.001, 0.08);
        let mut target = [0.; 3];
        if playing {
            self.time += dt;
            let mut bands = [0.; 24];
            loud.bands(&mut bands);
            let avg = |a: usize, b: usize| bands[a..b].iter().sum::<f32>() / (b - a) as f32;
            let energy = avg(0, 7) + avg(7, 17) * 0.6;
            self.baseline += (energy - self.baseline) * (1. - (-dt * 3.).exp());
            target = [((avg(0, 7) - 0.21) * 1.7).clamp(0., 1.), (avg(15, 24) * 2.).min(1.), ((energy - self.baseline) * 5.).clamp(0., 1.)];
        }
        for (x, y) in self.levels.iter_mut().zip(target) {
            let speed = if y > *x { 12. } else { 4.5 };
            *x += (y - *x) * (1. - (-dt * speed).exp())
        }
        if playing || self.levels.iter().any(|&x| x > 0.001) {
            ui.ctx().request_repaint()
        }
        let (age, ice) = (l.age(), l.ice(today()));
        #[cfg(feature = "roteiro")]
        let (age, ice) = match self.phase {
            Some(0) => (0., 0.),
            Some(1) => (1., 0.),
            Some(2) => (1., 1.),
            Some(3) => (1., 0.46),
            _ => (age, ice),
        };
        let scale = match s.biome() {
            1 => 0.65,
            2 | 3 => 0.71,
            _ => 0.74,
        };
        let frame = planet::Frame([
            [0., scale * self.zoom, self.rotation.x + self.time * 0.048, self.rotation.y - 0.17],
            [self.time, s.biome() as f32, (s.id % 64001) as f32 / 1000., (!self.low) as u8 as f32],
            [self.levels[0], self.levels[1], self.levels[2], age],
            [ice, s.power, s.rhythm, s.tone],
            [s.bass, s.air, s.change, ((s.id >> 32) % 64001) as f32 / 1000.],
        ]);
        ui.painter().add(egui::PaintCallback { rect: q, callback: Arc::new(frame) });
    }
}
impl App {
    pub(super) fn planet_page(&mut self, ui: &mut Ui, w: f32, b: f32, esc: bool) -> bool {
        if !self.local() || self.now.path.is_none() {
            return false;
        }
        let label = tr("Planeta");
        let width = d::pill_w(ui, label);
        if !self.planet.on {
            return false;
        }

        self.planet.scene(ui, r(0., 0., w, b), &self.engine.loud, self.now.playing);

        let q = r(w - width - 26., 19., width, 34.);
        if d::pill(ui, q, label, true) || esc {
            self.planet.on = false;
            ui.ctx().request_repaint()
        }
        let quality = if self.planet.low { tr("Qualidade baixa") } else { tr("Qualidade alta") };
        let qw = d::pill_w(ui, quality);
        let q = r(q.left() - qw - 10., 19., qw, 34.);
        d::fill(ui, q, 17, hue().bg);
        if d::pill(ui, q, quality, false) {
            self.planet.low = !self.planet.low
        }
        let title = self.skin.show.name.clone();
        d::text(ui, 72., 25., (q.left() - 90.).max(0.), &title, bold(17.), Color32::WHITE);
        d::fill(ui, r(15., 14., 44., 44.), 22, hue().bg);
        if d::tool(ui, pos2(37., 36.), ic::DOWN, tr("Fechar"), false, true) {
            self.go_back()
        }
        true
    }
}
impl Planet {
    pub fn active(&self) -> bool {
        self.path.is_some()
    }
}
