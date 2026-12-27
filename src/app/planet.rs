use super::*;
use lume::planet::{Life, Sound};

fn today() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs()
}
#[derive(Default)]
pub(super) struct Planet {
    pub on: bool,
    pub low: bool,
    pending: bool,
    data: Option<(Sound, Life)>,
    started: u64,
    rotation: Vec2,
    zoom: f32,
    time: f32,
    levels: [f32; 3],
    baseline: f32,
    #[cfg(feature = "roteiro")]
    pub phase: Option<u8>,
    #[cfg(feature = "roteiro")]
    pub clean: bool,
    #[cfg(feature = "roteiro")]
    pub still: bool,
}
impl Planet {
    pub fn update(&mut self, now: &Now) {
        if self.started != now.started {
            self.started = now.started;
            self.time = 0.;
            self.levels = [0.; 3];
            self.rotation = Vec2::ZERO;
            self.zoom = 1.;
            self.baseline = 0.;
        }
        let (ready, data) = now.listening.read();
        self.pending = !ready;
        self.data = data;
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
            d::centered(ui, q.center().x, q.center().y, q.width(), if self.pending { tr("Analisando a música…") } else { tr("Não foi possível criar o planeta.") }, font(16.), hue().text);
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
        #[cfg(feature = "roteiro")]
        if self.still {
            self.time = 0.;
            self.levels = [0.; 3];
        }
        let frame = s.frame(self.rotation.x + self.time * 0.048, self.rotation.y - 0.17, self.zoom, self.time, self.levels, age, ice, self.low);
        ui.painter().add(egui::PaintCallback { rect: q, callback: Arc::new(frame) });
    }
}
impl App {
    pub(super) fn planet_page(&mut self, ui: &mut Ui, w: f32, b: f32, esc: bool) -> bool {
        if !self.local() || self.now.path.is_none() {
            return false;
        }
        if !self.planet.on {
            return false;
        }
        let label = tr("Planeta");
        let width = d::pill_w(ui, label);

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
#[cfg(feature = "roteiro")]
impl Planet {
    pub fn ready(&self) -> bool {
        self.data.is_some()
    }
}
