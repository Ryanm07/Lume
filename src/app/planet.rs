use super::*;
use lume::planet::{Life, Sound};

pub(super) fn today() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs()
}
#[derive(Default)]
pub(super) struct Planet {
    pub on: bool,
    pub low: bool,
    meter: Option<f32>,
    pending: bool,
    data: Option<(Sound, Life)>,
    started: u64,
    rotation: Vec2,
    zoom: f32,
    time: f32,
    levels: [f32; 3],
    baseline: [f32; 3],
    previous: [f32; 24],
    wave: f32,
    #[cfg(feature = "roteiro")]
    pub phase: Option<u8>,
    #[cfg(feature = "roteiro")]
    pub clean: bool,
    #[cfg(feature = "roteiro")]
    pub still: bool,
}
impl Planet {
    pub fn update(&mut self, now: &Now) {
        self.meter = None;
        self.reset(now.started);
        let (ready, data) = now.listening.read();
        self.pending = !ready;
        self.data = data;
    }
    pub fn include(&mut self, extra: Life) {
        if let Some((_, l)) = &mut self.data {
            *l = atlas::together(*l, extra);
        }
    }
    pub fn online(&mut self, id: u64, data: Option<(Sound, Life)>, volume: Option<f32>) {
        self.reset(id);
        self.data = data;
        self.pending = data.is_none();
        self.meter = Some(volume.unwrap_or(0.));
    }
    fn reset(&mut self, id: u64) {
        if self.started != id {
            self.started = id;
            self.time = 0.;
            self.levels = [0.; 3];
            self.rotation = Vec2::ZERO;
            self.zoom = 1.;
            self.baseline = [0.; 3];
            self.previous = [0.; 24];
            self.wave = 1.;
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
            d::centered(ui, q.center().x, q.center().y, q.width(), if self.pending { tr("Analisando a música…") } else { tr("Não foi possível criar o planeta.") }, font(16.), hue().text);
            return;
        };
        let dt = ui.input(|i| i.unstable_dt).clamp(0.001, 0.08);
        let mut target = [0.; 3];
        if playing {
            self.time += dt;
            if let Some(x) = self.meter {
                let volume = x.clamp(0., 1.).sqrt();
                self.baseline[0] += (volume - self.baseline[0]) * (1. - (-dt * 3.).exp());
                target = [0., 0., ((volume - self.baseline[0]) * 4.4).clamp(0., 1.)];
            } else {
                let mut bands = [0.; 24];
                loud.bands(&mut bands);
                let avg = |a: usize, b: usize| bands[a..b].iter().sum::<f32>() / (b - a) as f32;
                // Compara cada registro ao seu próprio nível recente. Um ataque pode
                // atravessar a superfície mesmo quando a faixa tem pouca dinâmica.
                let bass = avg(0, 6);
                let air = avg(15, 24);
                let energy = bass * 0.55 + avg(6, 15) * 0.32 + air * 0.13;
                let flux = bands.iter().zip(self.previous).map(|(now, prev)| (now - prev).max(0.)).sum::<f32>() / 24.;
                self.previous = bands;
                for (base, sample) in self.baseline.iter_mut().zip([bass, air, energy]) {
                    *base += (sample - *base) * (1. - (-dt * 2.25).exp());
                }
                let relative = |x: f32, base: f32| ((x - base) * 4.6 + 0.41).clamp(0., 1.) * (x * 6.).min(1.);
                let impact = ((energy - self.baseline[2]) * 6. + flux * 7.).clamp(0., 1.);
                target = [relative(bass, self.baseline[0]), relative(air, self.baseline[1]), impact];
            }
            let impact = target[2];
            self.wave = (self.wave + dt * 1.45).min(1.);
            if self.wave > 0.68 && impact > 0.57 && self.levels[2] < 0.51 {
                self.wave = 0.
            }
        }
        if !playing && self.meter.is_some() {
            self.baseline[0] *= (-dt * 4.).exp();
        }
        for (x, y) in self.levels.iter_mut().zip(target) {
            let speed = if y > *x { 16. } else { 5.8 };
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
        let mut frame = s.frame(self.rotation.x + self.time * 0.048, self.rotation.y - 0.17, self.zoom, self.time, self.levels, age, ice, self.low);
        if self.meter.is_some() {
            frame.0[6][2] *= 0.78 + 0.86 * self.baseline[0];
            frame.0[2][2] = (self.levels[2] + 0.33 * self.baseline[0]).min(1.);
        }
        frame.0[21][0] = self.wave;
        ui.painter().add(egui::PaintCallback { rect: q, callback: Arc::new(frame) });
    }
}
impl App {
    pub(super) fn planet_page(&mut self, ui: &mut Ui, w: f32, b: f32, esc: bool) -> bool {
        if if self.tube { self.web.song.video.is_empty() || self.web.song.ad } else { !self.local() || self.now.path.is_none() } {
            return false;
        }
        if !self.planet.on {
            return false;
        }
        let label = tr("Planeta");
        let width = d::pill_w(ui, label);

        self.planet.scene(ui, r(0., 0., w, b), &self.engine.loud, if self.tube { self.web.song.active && self.web.song.playing && !self.web.loading() } else { self.now.playing });
        let quality = if self.planet.low { tr("Qualidade baixa") } else { tr("Qualidade alta") };
        let qw = d::pill_w(ui, quality);
        let left = w - width - 36. - qw;
        self.planet_photo(ui, left);
        if self.tube {
            d::centered(ui, w * 0.5, b - 22., w - 24., tr("YouTube Music · Visual baseado nos dados da música"), font(13.), Color32::LIGHT_GRAY);
        }

        let q = r(w - width - 26., 19., width, 34.);
        if esc && self.back.last() == Some(&Page::Galaxy) {
            self.planet.on = false;
            self.go_back();
            return true;
        }
        if d::pill(ui, q, label, true) || esc {
            self.planet.on = false;
            ui.ctx().request_repaint()
        }
        let q = r(q.left() - qw - 10., 19., qw, 34.);
        d::fill(ui, q, 17, hue().bg);
        if d::pill(ui, q, quality, false) {
            self.planet.low = !self.planet.low
        }
        let title = self.skin.show.name.clone();
        d::text(ui, 72., 25., (left - 135.).max(0.), &title, bold(17.), Color32::WHITE);
        d::fill(ui, r(15., 14., 44., 44.), 22, hue().bg);
        if d::tool(ui, pos2(37., 36.), ic::DOWN, tr("Fechar"), false, true) {
            self.go_back()
        }
        true
    }
}
impl Planet {
    pub fn ready(&self) -> bool {
        self.data.is_some()
    }
}
