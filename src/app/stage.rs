//! As telas da música, uma para cada jeito de ouvir.
use super::skin::Show;
use super::*;
use lume::{
    look::{Meter, Stage, look},
    scene,
};

type Lines = [(f32, String)];

impl App {
    /// De onde vem o som e com que qualidade.
    pub(super) fn detail(&self) -> String {
        if self.local() {
            return self.now.detail.clone();
        }
        let quality = if self.tube { self.web.quality_now().map(|q| format!("  ·  {q}")).unwrap_or_default() } else { String::new() };
        self.external().map(|p| trf("Tocando no {}", &[&p.label])).unwrap_or_default() + &quality
    }
    /// Botões do clipe e de baixar. `at` é o meio ou, com `left`, a beirada esquerda. Devolve se havia algo.
    pub(super) fn tube_tools(&mut self, ui: &mut Ui, at: f32, y: f32, left: bool, clip: bool) -> bool {
        if !self.tube || self.web.song.video.is_empty() {
            return false;
        }
        let s = match self.web.clip {
            Clip::On => tr("Voltar para a capa"),
            Clip::Looking => tr("Procurando o clipe…"),
            Clip::Missing => tr("Sem clipe"),
            Clip::Off => tr("Ver clipe"),
        };
        let pw = d::pill_w(ui, s);
        let left = if left { at } else { at - (pw + if clip { 112. + CLIP_TOOLS } else { 0. }) / 2. };
        if d::pill(ui, r(left, y, pw, 34.), s, false) && self.web.clip != Clip::Missing {
            self.web.toggle_clip()
        }
        if clip {
            if d::pill(ui, r(left + pw + 8., y, 96., 34.), tr("Ampliar"), false) {
                self.set_wide(ui.ctx(), true)
            }
            self.clip_tools(ui, left + pw + 112., y)
        } else if let Some(it) = self.web.queue.get(self.web.at).filter(|i| i.video == self.web.song.video).cloned()
            && d::tool(ui, pos2(left + pw + 28., y + 17.), ic::DOWNLOAD, tr("Baixar com o yt-dlp"), false, true)
        {
            self.download(ui.ctx(), &it)
        }
        true
    }
    /// Clicar na peça principal fecha a tela, como na capa.
    fn leave_on(&mut self, ui: &Ui, q: Rect) {
        if d::hit(ui, q, tr("Fechar"), "capa").on_hover_text(tr("Clique para voltar")).clicked() {
            self.go_back()
        }
    }
    pub(super) fn strip_meter(&self, ui: &Ui, w: f32, b: f32) {
        if look().meter != Meter::None {
            scene::meter(ui, r(34., b - 84., w - 68., 78.), look().meter, &self.skin.bands)
        }
    }
    /// Nome, artista, botões e a letra numa coluna. Sem letra, fica no meio da altura.
    fn column(&mut self, ui: &mut Ui, q: Rect, big: f32, lines: &Lines, sync: &live::Sync) {
        let Show { name, who, .. } = self.skin.show.clone();
        let detail = self.detail();
        let tools = if self.tube { 54. } else { 0. };
        let alone = lines.is_empty();
        let mut y = q.top();
        if alone {
            // Mede fora da tela para saber onde começar.
            let mut ghost = ui.new_child(UiBuilder::new().invisible());
            ghost.set_clip_rect(Rect::NOTHING);
            let h = d::headline(&ghost, q.left(), 0., q.width(), &name, big, 3, hue().text, false) + 66. + tools;
            y = q.top() + (q.height() - h).max(0.) / 2.
        }
        y += d::headline(ui, q.left(), y, q.width(), &name, big, if alone { 3 } else { 2 }, hue().text, false) + 20.;
        d::text(ui, q.left(), y, q.width(), &who, bold(17.), hue().ember);
        d::text(ui, q.left(), y + 26., q.width(), &detail, font(12.5), hue().sub);
        y += 46.;
        if self.tube_tools(ui, q.left(), y + 4., true, false) {
            y += tools
        }
        if !alone && q.bottom() - y > 60. {
            self.words(ui, Rect::from_min_max(pos2(q.left(), y + 10.), q.max), lines, sync, 24., look().centered)
        }
    }

    /// Todas as telas, menos a clássica com a capa. `w` e `b`: tamanho da página.
    pub(super) fn show_stage(&mut self, ui: &mut Ui, w: f32, b: f32, lines: &Lines, sync: &live::Sync) {
        let l = look();
        let (pos, secs, _) = self.clock();
        let at = if secs > 0. { (pos / secs).clamp(0., 1.) } else { 0. };
        let (angle, down) = (self.skin.angle, self.skin.down);
        let Show { name, who, .. } = self.skin.show.clone();
        let sung = !lines.is_empty();
        match l.stage {
            Stage::Cover => {}
            Stage::Vinyl => {
                self.strip_meter(ui, w, b);
                let dw = (w * 0.56).min((b - 110.) * 1.3);
                let q = r(48., (b - dw / 1.3) / 2. + 14., dw, dw / 1.3);
                self.piece(ui, q, &|ui, s, _| scene::vinyl(ui, q, s.tex(), &s.own, angle, at, down));
                self.leave_on(ui, q);
                let x = q.right() + 44.;
                self.column(ui, Rect::from_min_max(pos2(x, if sung { 74. } else { 30. }), pos2(w - 34., b - 20.)), 38., lines, sync)
            }
            Stage::Photo => {
                self.strip_meter(ui, w, b);
                let side = (b * 0.54).min(w * 0.34);
                let c = pos2(w * 0.05 + side * 0.68, b * 0.5 - 4.);
                // Embaixo, as fotos das próximas músicas.
                for (i, (own, tex)) in self.next_art(2).into_iter().enumerate().rev() {
                    let (dx, turn) = [(0.13, 0.16), (-0.12, -0.21)][i];
                    scene::polaroid(ui, c + vec2(side * dx, side * 0.035), side * 0.94, turn, tex, &own, "", 1.)
                }
                let q = Rect::from_center_size(c, vec2(side * 1.14, side * 1.32));
                self.piece(ui, q, &|ui, s, wide| scene::polaroid(ui, c, side, -0.045, s.tex(), &s.own, &s.name, wide));
                self.leave_on(ui, q);
                self.column(ui, Rect::from_min_max(pos2(c.x + side * 0.78, if sung { 60. } else { 24. }), pos2(w - 44., b - 20.)), 36., lines, sync)
            }
            Stage::Tape => {
                let cw = (w * 0.56).min((b - 64. - 190.) / 0.64).max(300.);
                let q = r((w - cw) / 2., 60., cw, cw * 0.64);
                if l.meter != Meter::None {
                    let side = r(34., q.top() + q.height() * 0.2, q.left() - 68., q.height() * 0.8);
                    if side.width() > 60. {
                        let n = self.skin.bands.len() / 2;
                        // Dois lados, como os canais de um gravador: graves de um, agudos do outro.
                        scene::meter(ui, side, l.meter, &self.skin.bands[..n]);
                        scene::meter(ui, side.translate(vec2(q.right(), 0.)), l.meter, &self.skin.bands[n..])
                    }
                }
                self.piece(ui, q, &|ui, s, _| scene::tape(ui, q, s.tex(), &s.name, &s.who, angle, at));
                self.leave_on(ui, q);
                let mut y = q.bottom() + 22.;
                if !sung {
                    y += d::headline(ui, q.left(), y, q.width(), &name, 30., 1, hue().text, false) + 16.;
                    d::text(ui, q.left(), y, q.width(), &who, font(16.), hue().sub);
                    y += 22.
                }
                d::centered(ui, w / 2., y + if sung { 0. } else { 6. }, w - 80., &self.detail(), font(12.5), hue().sub);
                y += 20.;
                if self.tube_tools(ui, w / 2., y, false, false) {
                    y += 44.
                }
                if sung && b - y > 50. {
                    self.words(ui, Rect::from_min_max(pos2(w * 0.14, y), pos2(w * 0.86, b - 6.)), lines, sync, 24., true)
                }
            }
            Stage::Poster => {
                let page = r(0., 0., w, b);
                self.piece(ui, page, &|ui, s, _| match s.tex() {
                    Some((id, size)) => scene::picture(ui, page, id, size, Color32::WHITE),
                    None => scene::shade(ui, page, d::mix(hue().bg, d::own_color(&s.own), 0.7), d::mix(hue().bg, d::own_color(&s.own), 0.3)),
                });
                // O escurecido é uma peça só: em pedaços, a emenda aparecia como um risco.
                let bg = hue().bg;
                let ramp = |v: f32, a: f32, b: f32| {
                    let t = ((v - a) / (b - a)).clamp(0., 1.);
                    t * t * (3. - 2. * t)
                };
                scene::cloth(ui, page, 40, 40, |x, y| {
                    let top = 0.75 * (1. - ramp(y, 0., 0.15));
                    let foot = 0.97 * ramp(y, 0.2, 0.92);
                    let side = if sung { 0.84 * ramp(x, 0.44, 0.64) } else { 0. };
                    bg.gamma_multiply(1. - (1. - top) * (1. - foot) * (1. - side))
                });
                self.strip_meter(ui, w, b);
                let tw = if sung { w * 0.54 } else { w - 100. };
                d::text(ui, 48., b - 30., tw, &self.detail(), font(12.5), d::mix(hue().sub, hue().text, 0.5));
                d::text(ui, 48., b - 60., tw, &who, bold(20.), hue().ember);
                d::headline(ui, 46., b - 82., tw, &name, (b * 0.24).min(150.), 2, hue().text, true);
                self.tube_tools(ui, 76., 21., true, false);
                if sung {
                    self.words(ui, Rect::from_min_max(pos2(w * 0.63, 60.), pos2(w - 40., b - 24.)), lines, sync, 26., l.centered)
                }
            }
            Stage::Words => {
                self.strip_meter(ui, w, b);
                // A capa num painel de vidro. Sem letra fica no meio; quando a letra chega, desliza e abre espaço.
                let lean = self.level() == Level::Lean;
                let k = ui.ctx().animate_bool_with_time(ui.scope_id().with("abre"), sung, if lean { 0. } else { 0.4 });
                let foot = if self.tube { 146. } else { 104. };
                let side = (b - foot - 78.).min(lerp(w * 0.5..=w * 0.36, k)).max(150.);
                let panel = Rect::from_center_size(pos2(lerp(w * 0.5..=w * 0.055 + side / 2. + 18., k), b / 2. + 6.), vec2(side + 36., side + foot + 18.));
                d::shadow(ui, panel, 24, 16, 50, hue().shade(90));
                d::card(ui, panel, 24, hue().card);
                let q = r(panel.left() + 18., panel.top() + 18., side, side);
                self.piece(ui, q, &|ui, s, wide| {
                    let q = narrow(q, wide);
                    d::art(ui, q, s.tex(), 14, &s.own);
                    scene::gleam(ui, q)
                });
                self.leave_on(ui, q);
                let (x, y) = (q.center().x, q.bottom());
                d::centered(ui, x, y + 28., side, &name, title(22.), hue().text);
                d::centered(ui, x, y + 56., side, &who, bold(15.), hue().ember);
                d::centered(ui, x, y + 79., side, &self.detail(), font(12.), hue().sub);
                self.tube_tools(ui, x, y + 98., false, false);
                if sung {
                    ui.scope(|ui| {
                        ui.multiply_opacity(k * k);
                        self.words(ui, Rect::from_min_max(pos2(panel.right() + 40., 34.), pos2(w - 40., b - 12.)), lines, sync, (w * 0.027).clamp(21., 36.), true)
                    });
                }
            }
            Stage::Magazine => {
                self.strip_meter(ui, w, b);
                let ink = Stroke::new(1.5, hue().text);
                d::text(ui, 74., 38., 200., tr("Tocando agora"), bold(13.), hue().text);
                let n = if self.tube { (self.web.at, self.web.queue.len()) } else { (self.now.index, self.now.queue.len()) };
                if n.1 > 0 && (self.tube || self.local()) {
                    let s = trf("{} de {}", &[&(n.0 + 1), &n.1]);
                    let sw = ui.painter().layout_no_wrap(s.clone(), font(13.), hue().sub).size().x;
                    d::text(ui, w - 48. - sw, 38., 200., &s, font(13.), hue().sub);
                }
                ui.painter().hline(48.0..=w - 48., 60., ink);
                let mut y = 66. + d::headline(ui, 44., 66., w - 92., &name, (b * 0.19).min(128.), 2, hue().text, false) + 8.;
                ui.painter().hline(48.0..=w - 48., y, ink);
                y += 24.;
                let side = (b - y - 28.).min(w * 0.42).max(120.);
                let q = r(48., y, side, side);
                self.piece(ui, q, &|ui, s, wide| d::art(ui, narrow(q, wide), s.tex(), 12, &s.own));
                self.leave_on(ui, q);
                let x = q.right() + 40.;
                d::text(ui, x, y + 12., w - 48. - x, &who, title(26.), hue().ember);
                d::text(ui, x, y + 42., w - 48. - x, &self.detail(), font(13.), hue().sub);
                let mut top = y + 62.;
                if self.tube_tools(ui, x, top, true, false) {
                    top += 50.
                }
                ui.painter().vline(x - 20., y..=q.bottom(), Stroke::new(1., hue().line));
                if sung && b - top > 60. {
                    self.words(ui, Rect::from_min_max(pos2(x, top), pos2(w - 48., b - 16.)), lines, sync, 23., l.centered)
                }
            }
            Stage::Orbit => {
                let three = sung && w >= 1040.;
                // Numa página baixa, o disco encolhe para o nome e os botões caberem embaixo.
                let foot = if self.tube { 128. } else { 90. };
                let rad = if three { (b * 0.27).min(w * 0.16) } else { (b * 0.235).min(w * 0.17).min((b * 0.59 - foot) / 1.75) };
                let c = if three { pos2(w / 2., b / 2.) } else { pos2(if sung { w * 0.31 } else { w / 2. }, b * 0.41) };
                // Sem espaço dos lados, só o anel mostra o som.
                if l.meter != Meter::None && three {
                    scene::meter(ui, Rect::from_center_size(pos2(w / 2., b - 44.), vec2(w - 68., 70.)), l.meter, &self.skin.bands)
                }
                let bands = self.skin.bands;
                let q = Rect::from_center_size(c, Vec2::splat(rad * 2.));
                self.piece(ui, q, &|ui, s, _| scene::orbit(ui, c, rad, s.tex(), &s.own, angle, at, &bands));
                self.leave_on(ui, q);
                if three {
                    let col = c.x - rad * 1.68 - 48.;
                    self.column(ui, r(48., 60., col - 20., b - 90.), 38., &[], sync);
                    self.words(ui, Rect::from_min_max(pos2(c.x + rad * 1.74, 50.), pos2(w - 36., b - 30.)), lines, sync, 23., l.centered)
                } else {
                    let tw = if sung { w * 0.5 } else { w - 160. };
                    let y = c.y + rad * 1.75;
                    d::centered(ui, c.x, y + 14., tw, &name, title(30.), hue().text);
                    d::centered(ui, c.x, y + 46., tw, &who, font(16.), hue().ember);
                    d::centered(ui, c.x, y + 70., tw, &self.detail(), font(12.5), hue().sub);
                    self.tube_tools(ui, c.x, y + 92., false, false);
                    if sung {
                        self.words(ui, r(w * 0.6, 50., w * 0.37, b - 70.), lines, sync, 24., l.centered)
                    }
                }
            }
            Stage::Hole => {
                self.strip_meter(ui, w, b);
                let foot = if self.tube { 134. } else { 88. };
                let half = if sung { w * 0.3 } else { w * 0.5 };
                let rad = (b * 0.225).min((half - 24.) / 2.45).min((b * 0.58 - foot) / 1.42);
                let c = pos2(half, b * 0.42);
                let bands = self.skin.bands;
                scene::hole(ui, c, rad, angle, &bands);
                let q = Rect::from_center_size(c, Vec2::splat(rad * 1.64));
                self.piece(ui, q, &|ui, s, _| scene::round(ui, c, rad * 0.8, s.tex(), 0., &s.own));
                scene::hole_front(ui, c, rad, angle, at, &bands);
                self.leave_on(ui, q);
                let (y, tw) = (c.y + rad * 1.42, half * 2. - 90.);
                d::centered(ui, c.x, y + 14., tw, &name, title(32.), hue().text);
                d::centered(ui, c.x, y + 46., tw, &who, font(16.), hue().ember);
                d::centered(ui, c.x, y + 70., tw, &self.detail(), font(12.5), hue().sub);
                self.tube_tools(ui, c.x, y + 92., false, false);
                if sung {
                    self.words(ui, Rect::from_min_max(pos2(w * 0.62, 40.), pos2(w - 36., b - 14.)), lines, sync, 25., l.centered)
                }
            }
            Stage::Rack => {
                self.strip_meter(ui, w, b);
                let rw = (w - 96.).min(1000.).min((b - 60. - 170.) / 0.5).max(420.);
                let q = r((w - rw) / 2., 60., rw, rw * 0.5);
                let needles = self.skin.needles;
                self.piece(ui, q, &|ui, s, _| scene::rack(ui, q, &s.name, &s.who, at, secs, needles));
                self.leave_on(ui, q);
                let y = q.bottom() + 26.;
                let side = (b - y - 22.).clamp(60., 132.);
                let art = r(q.left(), y, side, side);
                let show = self.skin.show.clone();
                d::art(ui, art, show.tex(), 8, &show.own);
                let x = art.right() + 26.;
                if sung {
                    let right = if self.tube { 200. } else { 0. };
                    self.words(ui, Rect::from_min_max(pos2(x, y - 6.), pos2(q.right() - right, b - 8.)), lines, sync, 24., l.centered);
                    self.tube_tools(ui, q.right() - 180., y, true, false);
                } else {
                    d::text(ui, x, y + 16., q.right() - x, &name, title(26.), hue().text);
                    d::text(ui, x, y + 48., q.right() - x, &who, font(16.), hue().sub);
                    d::text(ui, x, y + 72., q.right() - x, &self.detail(), font(12.5), hue().sub);
                    self.tube_tools(ui, x, y + 90., true, false);
                }
            }
            Stage::Console => {
                self.strip_meter(ui, w, b);
                let side = (b - 120.).min(w * 0.42);
                let q = r(48., (b - side) / 2. + 16., side, side);
                let lit = self.skin.bands[..4].iter().sum::<f32>() / 4.;
                self.piece(ui, q, &|ui, s, _| scene::blocks(ui, q, s.art.as_ref().map(|c| &c.soft[..]), lit));
                self.leave_on(ui, q);
                let x = q.right() + 44.;
                let tw = w - x - 34.;
                let mut y = 76.;
                let on = self.external().map_or(self.now.playing, |p| p.playing);
                d::text(ui, x, y, tw, if on { tr("> tocando") } else { tr("> em pausa") }, font(14.), hue().ember);
                y += 20.;
                y += d::headline(ui, x, y, tw, &name, 32., 2, hue().text, false) + 20.;
                for (k, s) in [(tr("artista"), who.clone()), (tr("som"), self.detail())] {
                    d::text(ui, x, y, 90., k, font(14.), hue().sub);
                    d::text(ui, x + 84., y, tw - 84., &s, font(14.), hue().text);
                    y += 24.
                }
                let n = ((tw - 130.) / 9.).clamp(8., 34.) as usize;
                let full = (at * n as f32).round() as usize;
                d::text(ui, x, y, tw, &format!("[{}{}] {}/{}", "#".repeat(full), ".".repeat(n - full), d::time(pos), d::time(secs)), font(14.), hue().ember);
                y += 22.;
                if self.tube_tools(ui, x, y, true, false) {
                    y += 46.
                }
                if sung && b - y > 60. {
                    self.words(ui, Rect::from_min_max(pos2(x, y + 6.), pos2(w - 34., b - 16.)), lines, sync, 21., l.centered)
                }
            }
        }
    }
}
/// A capa virando de lado, como uma carta.
pub fn narrow(q: Rect, wide: f32) -> Rect {
    Rect::from_center_size(q.center(), vec2(q.width() * wide, q.height()))
}
