//! O tema na janela: fundo, menu, barra da música, medidor e troca de página.
use super::*;
use lume::{
    covers::{self, Soft},
    look::{self, Air, Back, Bar, Grain, Look, Menu, Meter, Places, Stage, Surface, Swap, Turn, look},
    scene::{self, Wall},
    theme::Hue,
};
use std::collections::VecDeque;

pub const BANDS: usize = 32;
/// O que está na tela da música.
#[derive(Clone, Default)]
pub struct Show {
    pub art: Option<Cover>,
    pub own: String,
    pub name: String,
    pub who: String,
}
impl Show {
    pub fn tex(&self) -> Option<(TextureId, Vec2)> {
        self.art.as_ref().map(|c| (c.tex.id(), c.tex.size_vec2()))
    }
}
type Photo = Option<(TextureHandle, Soft)>;
type WallKey = (Option<TextureId>, Color32, Hue, u8);
type Upcoming = (usize, String, String, Option<(TextureId, Vec2)>);
pub struct Skin {
    pub places: Places,
    page: Option<Page>,
    since: f64,
    /// Relógio do fundo: só anda quando algo pode se mexer.
    time: f32,
    /// Giro do disco, agulha no disco e os dois ponteiros.
    pub angle: f32,
    /// Embalo do giro, de 0 a 1: sobe ao tocar e desce ao pausar.
    spin: f32,
    pub down: f32,
    pub needles: [f32; 2],
    pub bands: [f32; BANDS],
    trail: VecDeque<f32>,
    /// Tempo que falta para guardar mais um volume em `trail`.
    due: f32,
    wall: Option<Wall>,
    goal: Option<(WallKey, Wall)>,
    paper: Option<((Grain, Hue), TextureHandle, Vec2)>,
    photo: (PathBuf, Photo),
    loading: Option<Receiver<Option<(ColorImage, Soft)>>>,
    pub show: Show,
    /// O que tocava antes, enquanto sai de cena.
    old: Option<Show>,
    swapped: f64,
    /// Bolhas estouradas e o que ainda está voando delas: lugar, raio e hora.
    born: scene::Born,
    bursts: Vec<(Pos2, f32, f64)>,
}
impl Default for Skin {
    fn default() -> Self {
        Self {
            places: look::places(&Look::default(), vec2(1180., 780.), false),
            page: None,
            since: -9.,
            time: 0.,
            angle: 0.,
            spin: 0.,
            down: 0.,
            needles: [0.; 2],
            bands: [0.; BANDS],
            trail: VecDeque::new(),
            due: 0.,
            wall: None,
            goal: None,
            paper: None,
            photo: Default::default(),
            loading: None,
            show: Show::default(),
            old: None,
            swapped: -9.,
            born: Default::default(),
            bursts: vec![],
        }
    }
}
impl Skin {
    /// A placa de vídeo reiniciou: as imagens precisam ser mandadas de novo.
    pub fn reload(&mut self) {
        self.paper = None;
        self.photo = Default::default();
        self.old = None
    }
}
/// Tempo de verdade desde o último quadro. O `stable_dt` do egui é um palpite fixo quando a tela não pede
/// repintura imediata: com ele, mexer o mouse acelerava o disco. Depois de uma tela parada, vale um quadro comum.
pub(super) fn passed(ctx: &Context) -> f32 {
    let dt = ctx.input(|i| i.unstable_dt);
    if (0. ..0.25).contains(&dt) { dt } else { 1. / 60. }
}
fn ease(t: f32) -> f32 {
    1. - (1. - t.clamp(0., 1.)).powi(3)
}

impl App {
    /// Veste o tema escolhido e a cor da capa, se ele pedir.
    pub(super) fn dress_up(&mut self, ctx: &Context) {
        let l = &self.prefs.look;
        let (new, faces) = look::wear(l);
        let recolored = theme::wear(l.hue(l.from_cover.then_some(self.tint)));
        if new {
            d::shape(l);
            if faces {
                d::letters(ctx, l)
            }
        }
        if new || recolored {
            d::dress(ctx);
            ctx.request_repaint()
        }
    }
    pub(super) fn sounding(&self) -> bool {
        self.external().map_or(self.now.playing, |p| p.playing)
    }
    /// Algo na tela pode se mexer sozinho agora.
    fn lively(&self) -> bool {
        let showing = self.page == Page::Settings && self.section == settings::Section::Look;
        self.level() > Level::Lean && !self.live.rest && (self.sounding() || showing)
    }
    /// A tela da música precisa ouvir o som para desenhar.
    pub(super) fn hears(&self) -> bool {
        let l = &self.prefs.look;
        let clip = self.tube && self.web.clip == Clip::On;
        self.page == Page::Now && !self.mini && !clip && !self.wide && self.sounding() && (self.tube || self.local()) && self.lively() && (l.meter != Meter::None || matches!(l.stage, Stage::Orbit | Stage::Rack | Stage::Hole))
    }
    /// Anda com o que se mexe: fundo, disco, ponteiros e medidor.
    pub(super) fn tick_skin(&mut self, ctx: &Context) {
        let (l, dt) = (look(), passed(ctx));
        let (lively, hears, playing) = (self.lively(), self.hears(), self.sounding());
        let (lean, resting, local) = (self.level() == Level::Lean, self.live.rest, self.local());
        let pace = self.live.pace as u64;
        let on_stage = self.page == Page::Now && !self.mini;
        // Atrás do clipe o fundo não precisa andar.
        let covered = on_stage && self.tube && self.web.clip == Clip::On;
        let s = &mut self.skin;
        if lively && !covered {
            s.time += dt * l.speed();
            if l.air != Air::None || matches!(l.back, Back::Cover | Back::Aurora | Back::Grid | Back::Rays | Back::Space) {
                ctx.request_repaint_after(Duration::from_millis(33))
            }
        }
        if on_stage && matches!(l.stage, Stage::Vinyl | Stage::Tape | Stage::Orbit | Stage::Hole) {
            // Voltas por minuto. Um disco de verdade faz 33, mas numa capa deste tamanho isso cansa a vista.
            let rpm = if l.stage == Stage::Hole { 12. } else { 20. };
            let go = (playing && lively) as u8 as f32;
            s.spin = if lean || resting { 0. } else { go + (s.spin - go) * (-dt * 3.).exp() };
            if go > 0. || s.spin > 0.01 {
                s.angle = (s.angle + s.spin * dt * rpm / 60. * std::f32::consts::TAU) % (std::f32::consts::TAU * 1000.);
                ctx.request_repaint_after(Duration::from_millis(pace.min(20)))
            }
            let goal = playing as u8 as f32;
            if lean {
                s.down = goal
            } else if (s.down - goal).abs() > 0.001 {
                s.down += (goal - s.down).clamp(-dt * 1.8, dt * 1.8);
                ctx.request_repaint()
            }
        }
        if hears {
            if local {
                let mut fresh = [0f32; BANDS];
                self.live.loud.bands(&mut fresh);
                s.trail.clear();
                for (a, b) in s.bands.iter_mut().zip(fresh) {
                    *a = if b > *a { *a + (b - *a) * (1. - (-dt * 34.).exp()) } else { (*a - dt * 1.7).max(b) }
                }
            } else {
                // Do YouTube só se sabe o volume: o desenho é o dos últimos instantes, sem inventar faixas.
                // Um por vez, no mesmo ritmo com a tela rápida ou lenta.
                s.due -= dt;
                while s.due <= 0. {
                    s.due += 0.02;
                    s.trail.push_front((self.live.raw.unwrap_or(0.) * 1.15).min(1.))
                }
                s.trail.truncate(BANDS);
                for (a, b) in s.bands.iter_mut().zip(s.trail.iter().chain(std::iter::repeat(&0.))) {
                    *a = *b
                }
            }
            let loud = if s.trail.is_empty() { s.bands.iter().sum::<f32>() / BANDS as f32 * 1.35 } else { s.bands[0] };
            for (n, (up, down)) in s.needles.iter_mut().zip([(16., 5.), (5., 2.6)]) {
                *n += (loud.min(1.) - *n) * (1. - (-dt * if loud > *n { up } else { down }).exp())
            }
            ctx.request_repaint_after(Duration::from_millis(pace.min(28)))
        } else {
            s.trail.clear();
            let mut left = 0f32;
            for x in s.bands.iter_mut().chain(&mut s.needles) {
                *x = if lean { 0. } else { (*x - dt * 1.6).max(0.) };
                left = left.max(*x)
            }
            if on_stage && left > 0. {
                ctx.request_repaint()
            }
        }
    }

    /// Fundo da janela inteira, atrás de tudo.
    pub(super) fn backdrop(&mut self, ui: &Ui, q: Rect, art: Option<&Cover>) {
        let l = look();
        if !l.own_back() {
            return;
        }
        let (ctx, tint) = (ui.ctx(), art.map_or(self.tint, |c| c.tint));
        let force = l.force as f32 / 100.;
        let beat = self.live.pulse.now;
        let lean = self.level() == Level::Lean;
        if l.back == Back::Cover {
            let key = (art.map(|c| c.tex.id()), tint, hue(), l.force);
            if self.skin.goal.as_ref().is_none_or(|g| g.0 != key) {
                self.skin.goal = Some((key, scene::wall(art.map(|c| &c.soft[..]), tint, force)))
            }
        }
        // De uma capa para a outra o fundo escorre, sem pular.
        let goal = self.skin.goal.as_ref().map_or([hue().bg; scene::WALL * scene::WALL], |g| g.1);
        let now = self.skin.wall.get_or_insert(goal);
        if *now != goal {
            let k = (1. - (-passed(ctx) * 5.).exp()).max(0.06);
            for (a, b) in now.iter_mut().zip(goal) {
                let near = |x: u8, y: u8| x.abs_diff(y) < 9;
                *a = if lean || near(a.r(), b.r()) && near(a.g(), b.g()) && near(a.b(), b.b()) { b } else { d::mix(*a, b, k) }
            }
            ctx.request_repaint()
        }
        let wall = *now;
        if l.back == Back::Glow {
            d::shine(ui, q, self.tint, force)
        }
        if l.back == Back::Picture {
            self.load_photo(ctx, &l.picture)
        }
        let picture = self.skin.photo.1.as_ref().map(|(t, soft)| (t.id(), t.size_vec2(), scene::veil(soft, force)));
        scene::back(ui, q, &l, &scene::View { wall: &wall, tint: self.tint, time: self.skin.time, beat, stars: if self.page == Page::Now || self.mini { 1. } else { 0.5 }, picture });
        // Clicar numa bolha estoura; no tema dos cometas, o clique solta um. Botões e cartões têm a vez.
        let (time, clicked, at) = ctx.input(|i| (i.time, i.pointer.primary_clicked(), i.pointer.latest_pos()));
        let free = clicked && ctx.interaction_snapshot(|s| s.clicked.is_none()) && !Popup::is_any_open(ctx);
        let s = &mut self.skin;
        let near = at.filter(|_| l.air == Air::Bubbles).and_then(|p| scene::touched(q, &l, s.time, &s.born, p));
        if let (true, Some((i, p, rad))) = (free, near) {
            s.born.insert(i, s.time);
            s.bursts.push((p, rad, time))
        } else if let (true, Air::Comets, Some(p)) = (free, l.air, at.filter(|p| s.places.page.contains(*p))) {
            s.bursts.push((p, 0., time))
        }
        scene::air(ui, q, &l, s.time, beat, &s.born, near.map(|n| n.0));
        s.bursts.retain(|b| time - b.2 < if b.1 > 0. { 0.5 } else { 0.8 });
        for (p, rad, since) in &s.bursts {
            scene::burst(ui, *p, *rad, *rad == 0., (time - since) as f32 / if *rad > 0. { 0.5 } else { 0.8 })
        }
        if !s.bursts.is_empty() {
            ctx.request_repaint()
        }
    }
    fn load_photo(&mut self, ctx: &Context, p: &Path) {
        let s = &mut self.skin;
        if s.photo.0 != *p {
            s.photo = (p.to_path_buf(), None);
            s.loading = None;
            if !p.as_os_str().is_empty() {
                let (tx, rx) = mpsc::channel();
                let (p, ctx) = (p.to_path_buf(), ctx.clone());
                std::thread::spawn(move || {
                    let _ = tx.send(covers::wallpaper(&p));
                    ctx.request_repaint()
                });
                s.loading = Some(rx)
            }
        }
        if let Some(done) = s.loading.as_ref().and_then(|rx| rx.try_recv().ok()) {
            s.loading = None;
            s.photo.1 = done.map(|(im, soft)| (ctx.load_texture("fundo", im, TextureOptions::LINEAR), soft))
        }
    }
    /// A textura do tema, por cima de tudo.
    pub(super) fn grain(&mut self, ctx: &Context) {
        let g = look().grain;
        if g == Grain::None {
            self.skin.paper = None;
            return;
        }
        let key = (g, hue());
        if self.skin.paper.as_ref().is_none_or(|p| p.0 != key) {
            let (im, side) = scene::grain(g);
            let tex = ctx.load_texture("textura", im, TextureOptions { wrap_mode: TextureWrapMode::Repeat, ..TextureOptions::NEAREST });
            self.skin.paper = Some((key, tex, side))
        }
        if let Some((_, tex, side)) = &self.skin.paper {
            // Um ponto do desenho por ponto do monitor.
            scene::cover_with(&ctx.layer_painter(LayerId::new(Order::Foreground, Id::unique("textura"))), ctx.content_rect(), tex.id(), *side / ctx.pixels_per_point())
        }
    }

    /// Desenha a página no lugar dela, com a entrada do tema. Devolve, na janela, o lugar do clipe ou do login.
    pub(super) fn stage_page(&mut self, ui: &mut Ui) -> Option<Rect> {
        let (l, ctx, p) = (look(), ui.ctx().clone(), self.skin.places.page);
        let local = Rect::from_min_size(pos2(p.left(), 0.), p.size());
        if l.turn == Turn::None && p.top() == 0. {
            self.skin.page = None;
            // Com o mesmo nome nos dois caminhos, a rolagem não se perde ao trocar de tema.
            let mut page = ui.new_child(UiBuilder::new().scope_id(Id::unique("pagina")).max_rect(local));
            return self.page_view(&mut page, local);
        }
        let time = ctx.input(|i| i.time);
        if self.skin.page.as_ref() != Some(&self.page) {
            let first = self.skin.page.replace(self.page.clone()).is_none();
            // O clipe e o login são janelas do Windows: não acompanhariam o movimento.
            let still = first || matches!(self.page,Page::Galaxy) || self.planet.on && self.page==Page::Now || self.page == Page::Login || self.page == Page::Now && self.tube && self.web.clip == Clip::On || self.level() == Level::Lean;
            self.skin.since = if still { -9. } else { time }
        }
        let t = if l.turn == Turn::None { 1. } else { ((time - self.skin.since) as f32 * l.speed() / 0.34).min(1.) };
        let k = ease(t);
        if t < 1. {
            ctx.request_repaint()
        }
        let (mut shift, mut size, mut alpha, mut clip) = (vec2(0., p.top()), 1., 1., local);
        match l.turn {
            Turn::Fade => alpha = k,
            Turn::Slide => (shift.x, alpha) = (54. * (1. - k), k),
            Turn::Rise => (shift.y, alpha) = (p.top() + 40. * (1. - k), k),
            Turn::Zoom => (size, alpha) = (0.93 + 0.07 * k, k),
            Turn::Sweep => clip.max.y = local.top() + local.height() * t,
            Turn::None | Turn::Curtain => {}
        }
        let to = emath::TSTransform::new(shift + local.center().to_vec2() * (1. - size), size);
        let layer = LayerId::new(Order::Middle, Id::unique("pagina"));
        ctx.memory_mut(|m| m.areas_mut().set_state(layer, AreaState { pivot_pos: Some(local.min), size: Some(local.size()), ..Default::default() }));
        ctx.set_transform_layer(layer, to);
        let mut page = ui.new_child(UiBuilder::new().scope_id(Id::unique("pagina")).layer_id(layer).max_rect(local));
        // Sem passar por cima do menu e da barra.
        page.set_clip_rect(clip.intersect(to.inverse() * p));
        page.set_opacity(alpha);
        let area = self.page_view(&mut page, local);
        if t < 1. {
            let paint = page.painter();
            if l.turn == Turn::Curtain {
                let half = local.width() / 2. * (1. - k);
                for (a, b, line) in [(local.left(), local.left() + half, local.left() + half - 4.), (local.right() - half, local.right(), local.right() - half)] {
                    paint.rect_filled(Rect::from_x_y_ranges(a..=b, local.y_range()), 0, hue().side);
                    paint.rect_filled(r(line, 0., 4., local.height()), 0, hue().ember);
                }
            } else if l.turn == Turn::Sweep {
                paint.rect_filled(r(local.left(), clip.bottom() - 3., local.width(), 3.), 0, hue().ember);
                paint.rect_filled(r(local.left(), clip.bottom() - 40., local.width(), 37.), 0, hue().ember.gamma_multiply(0.08));
            }
        }
        area.map(|q| q.translate(shift))
    }
    fn page_view(&mut self, ui: &mut Ui, q: Rect) -> Option<Rect> {
        let (x, w, b) = (q.left() + 34., q.width() - 68., q.height());
        let mut area = None;
        if self.page == Page::Now {
            let offer = !self.planet.on && (self.local() && self.now.path.is_some() || self.tube && !self.web.song.video.is_empty() && !self.web.song.ad);
            area = self.now_page(ui, q.width(), b);
            if offer {
                let label = tr("Planeta");
                let width = d::pill_w(ui, label);
                if d::pill(ui, r(q.width() - width - 26., 19., width, 34.), label, false) {
                    self.planet.on = true;
                    ui.ctx().request_repaint()
                }
            }
        } else {
            d::glow(ui, self.across(380.), self.tint, 0.3);
            match self.page.clone() {
                Page::Home => self.home(ui, x, w, b),
                Page::Music => self.music(ui, x, w, b),
                Page::Sheet(l) => self.sheet_page(ui, x, w, b, &l),
                Page::Login => area = self.login(ui, x, w, b),
                Page::Galaxy => self.galaxy_page(ui,q),
                Page::Songs => self.songs(ui, x, w, b),
                Page::Albums => self.albums(ui, x, w, b),
                Page::Album(n, a) => self.album(ui, x, w, b, &n, &a),
                Page::Artists => self.artists(ui, x, w, b),
                Page::Artist(k) => self.artist(ui, x, w, b, &k),
                Page::Likes => self.likes(ui, x, w, b),
                Page::Lists => self.playlists(ui, x, w, b),
                Page::Review => self.review(ui, x, w, b),
                Page::Players => self.players_page(ui, x, w, b),
                Page::Settings => self.settings(ui, x, w, b),
                Page::Queue => self.queue(ui, x, w, b),
                Page::Welcome | Page::Now => {}
            }
        }
        // Sobre a página do Google ou o clipe, o aviso não apareceria.
        self.show_toast(ui, x, w, if area.is_some() { 67. } else { b });
        area
    }
    /// Faixa no alto da página, da altura pedida.
    pub(super) fn across(&self, h: f32) -> Rect {
        let p = self.skin.places.page;
        r(p.left(), 0., p.width(), h)
    }

    // ---- menu

    pub(super) fn menu(&mut self, ui: &mut Ui) {
        let Places { menu: q, menu_kind, .. } = self.skin.places;
        let l = look();
        d::pane(ui, q, 0, l.own_back() && l.back != Back::Plain);
        let items = [
            (ic::HOME, tr("Início"), Page::Home, 0),
            ("\u{e734}",tr("Galáxia"), Page::Galaxy, 0),
            (ic::STREAM, "YouTube Music", Page::Music, 0),
            (ic::SONG, tr("Músicas"), Page::Songs, 0),
            (ic::ALBUM, tr("Álbuns"), Page::Albums, 0),
            (ic::PERSON, tr("Artistas"), Page::Artists, 0),
            (ic::HEART, tr("Curtidas"), Page::Likes, 0),
            ("\u{e90b}", tr("Playlists"), Page::Lists, 0),
            (ic::HELP, tr("Talvez"), Page::Review, self.lib.maybe.len()),
        ];
        match menu_kind {
            Menu::Wide | Menu::Right => {
                d::mark(ui, pos2(q.left() + 24., q.top() + 40.), 26., hue().ember);
                d::text(ui, q.left() + 60., q.top() + 39., 120., "Lume", title(23.), hue().text);
                let step = ((q.height() - 220.) / items.len() as f32).clamp(24., 43.);
                let mut y = q.top() + 82.;
                for (i, name, page, n) in items {
                    if page == Page::Songs {
                        d::text(ui, q.left() + 26., y + 18., 120., tr("No seu PC"), font(12.5), hue().sub);
                        y += 32.
                    }
                    self.nav_item(ui, r(q.left() + 12., y, q.width() - 24., step - 3.), i, name, page, n);
                    y += step
                }
                self.nav_item(ui, r(q.left() + 12., q.bottom() - 58., q.width() - 24., 40.), ic::GEAR, tr("Ajustes"), Page::Settings, 0);
                self.searching(ui, r(q.left() + 26., q.bottom() - 104., q.width() - 52., 20.), true)
            }
            Menu::Slim => {
                let cx = q.center().x;
                d::mark(ui, pos2(cx - 13., q.top() + 38.), 26., hue().ember);
                let step = ((q.height() - 146.) / items.len() as f32).min(50.);
                let mut y = q.top() + 72.;
                for (i, name, page, n) in items {
                    self.nav_item(ui, r(cx - 23., y, 46., (step - 6.).min(44.)), i, name, page, n);
                    y += step
                }
                self.nav_item(ui, r(cx - 23., q.bottom() - 58., 46., 42.), ic::GEAR, tr("Ajustes"), Page::Settings, 0);
                self.searching(ui, r(cx - 20., q.bottom() - 70., 40., 4.), false)
            }
            Menu::Top => {
                let cy = q.center().y;
                d::mark(ui, pos2(q.left() + 24., cy), 24., hue().ember);
                let widths = items.each_ref().map(|i| ui.painter().layout_no_wrap(i.1.to_owned(), bold(14.5), hue().text).size().x + if i.3 > 0 { 66. } else { 26. });
                let whole: f32 = widths.iter().sum();
                let (named, words) = (whole + 220. < q.width(), whole + 140. < q.width());
                let mut x = q.left() + 62.;
                if named {
                    d::text(ui, x - 4., cy - 1., 90., "Lume", title(21.), hue().text);
                    x += 82.
                }
                for ((i, name, page, n), w) in items.into_iter().zip(widths) {
                    let w = if words { w } else { 46. };
                    self.nav_item(ui, r(x, cy - 19., w, 38.), if words { "" } else { i }, name, page, n);
                    x += w + 2.
                }
                self.nav_item(ui, r(q.right() - 64., cy - 19., 46., 38.), ic::GEAR, tr("Ajustes"), Page::Settings, 0);
                self.searching(ui, r(q.left(), q.bottom() - 3., q.width(), 3.), false)
            }
        }
        // Só um fio separa o menu da página.
        if l.surface == Surface::Line || menu_kind == Menu::Top && l.back == Back::Plain {
            let line = Stroke::new(1., hue().line);
            match menu_kind {
                Menu::Top => ui.painter().hline(q.x_range(), q.bottom() - 0.5, line),
                Menu::Right => ui.painter().vline(q.left() + 0.5, q.y_range(), line),
                _ => ui.painter().vline(q.right() - 0.5, q.y_range(), line),
            };
        }
    }
    /// Andamento da busca por músicas.
    fn searching(&self, ui: &Ui, q: Rect, words: bool) {
        let Some(s) = &self.scan else { return };
        let (read, found) = (s.progress.read.load(Relaxed), s.progress.found.load(Relaxed));
        let line = r(q.left(), q.top() + if words { 16. } else { 0. }, q.width(), 3.);
        if words {
            d::text(ui, q.left(), q.top(), q.width() + 12., tr("Procurando músicas"), font(12.5), hue().sub);
        }
        d::fill(ui, line, 2, hue().line);
        let k = if found == 0 { 0. } else { read as f32 / found as f32 };
        d::fill(ui, r(line.left(), line.top(), line.width() * k, 3.), 2, hue().ember);
        ui.ctx().request_repaint_after(Duration::from_millis(120))
    }
    /// Item do menu: ícone e nome, só o ícone ou só o nome (sem `i`).
    fn nav_item(&mut self, ui: &Ui, q: Rect, i: &str, name: &str, page: Page, n: usize) {
        let on = self.page == page || matches!((&self.page, &page), (Page::Album(..), Page::Albums) | (Page::Artist(_), Page::Artists) | (Page::Sheet(_) | Page::Login, Page::Music));
        let a = d::hit(ui, q, name, 0);
        let k = d::hover(ui, &a);
        let small = !i.is_empty() && q.width() < 60.;
        let mut c = if on { hue().ember } else { d::mix(hue().sub, hue().text, k) };
        if look().surface == Surface::Hard && on {
            d::card(ui, q, 10, hue().ember);
            c = hue().ink
        } else if on {
            d::fill(ui, q, 10, hue().tinted(0.115))
        } else {
            d::fill(ui, q, 10, hue().veil(13. * k))
        }
        let f = if on { bold(14.5) } else { font(14.5) };
        if small {
            d::icon(ui, q.center(), i, 18., c);
        } else if i.is_empty() {
            d::text(ui, q.left() + 13., q.center().y - 0.5, q.width(), name, f, c);
        } else {
            d::icon(ui, pos2(q.left() + 22., q.center().y), i, 16., c);
            d::text(ui, q.left() + 44., q.center().y - 0.5, 120., name, f, c);
        }
        if n > 0 && small {
            d::dot(ui, q.right_top() + vec2(-9., 10.), 3.5, hue().ember)
        } else if n > 0 {
            let s = n.to_string();
            let w = ui.painter().layout_no_wrap(s.clone(), bold(11.5), hue().text).size().x + 14.;
            let b = r(q.right() - w - 8., q.center().y - 10., w, 20.);
            d::fill(ui, b, 10, hue().over(hue().card, 0.125));
            d::centered(ui, b.center().x, b.center().y - 0.5, w, &s, bold(11.5), hue().text)
        }
        let clicked = a.clicked();
        if small {
            a.on_hover_text(if n > 0 { format!("{name} ({n})") } else { name.to_owned() });
        }
        if clicked {
            self.query.clear();
            self.go(page)
        }
    }

    // ---- barra da música

    pub(super) fn bar(&mut self, ui: &mut Ui) {
        let Places { bar: q, bar_kind, .. } = self.skin.places;
        let l = look();
        d::pane(ui, q, if bar_kind == Bar::Float { 22 } else { 0 }, l.own_back() && l.back != Back::Plain);
        let edge = hue().over(hue().side, 0.11);
        match bar_kind {
            Bar::Side => {
                d::fill(ui, r(q.left(), q.top(), 1., q.height()), 0, edge);
                return self.panel(ui, q);
            }
            Bar::Thin => return self.strip(ui, q),
            Bar::Dock => d::fill(ui, r(q.left(), q.top(), q.width(), 1.), 0, edge),
            Bar::Top => d::fill(ui, r(q.left(), q.bottom() - 1., q.width(), 1.), 0, edge),
            Bar::Float => {}
        }
        let (w, cy) = (q.width(), q.center().y);
        let side = ((w - 480.) / 2.).clamp(180., 340.);
        self.bar_info(ui, pos2(q.left() + 18., cy), side, 62.);
        let tall = q.height() / 96.;
        self.bar_moves(ui, pos2(q.center().x, q.top() + 34. * tall), 1.);
        let bw = (w - 2. * side - 190.).clamp(180., 560.);
        self.bar_time(ui, r(q.center().x - bw / 2., q.top() + 72. * tall, bw, 4.), true);
        self.bar_tools(ui, q.right(), cy)
    }
    /// Capa, nome e curtir. `p`: beirada esquerda, no meio da altura.
    fn bar_info(&mut self, ui: &mut Ui, p: Pos2, side: f32, art_side: f32) {
        let (name, who, art, own) = self.current(false);
        let q = r(p.x, p.y - art_side / 2., art_side, art_side);
        let (tx, gap) = (q.right() + 14., (art_side * 0.178).round().max(9.));
        let a = d::hit(ui, Rect::from_min_max(q.min, pos2(p.x + side - 44., q.max.y)), if self.page == Page::Now { tr("Fechar tela da música") } else { tr("Abrir tela da música") }, 0);
        if name.is_empty() {
            d::fill(ui, q, 8, hue().card);
            d::mark(ui, pos2(q.left() + (art_side * 0.29).round(), p.y), (art_side * 0.42).round(), hue().tinted(0.33));
            d::text(ui, tx, p.y, side - 90., tr("Escolha uma música"), font(14.), hue().sub);
            return;
        }
        d::art(ui, q, art.map(|c| (c.tex.id(), c.tex.size_vec2())), 8, &own);
        d::text(ui, tx, p.y - gap, side - art_side - 62., &name, bold(14.5), hue().text);
        d::text(ui, tx, p.y + gap, side - art_side - 62., &self.bar_sub(who), font(13.), hue().sub);
        if a.clicked() {
            if self.page == Page::Now { self.go_back() } else { self.go(Page::Now) }
        }
        self.bar_heart(ui, pos2(p.x + side - 20., p.y))
    }
    fn bar_sub(&self, who: String) -> String {
        match self.external() {
            Some(_) if self.tube && self.web.song.ad => tr("Anúncio  ·  a música vem em seguida").into(),
            Some(p) if p.artist != p.label && !p.artist.is_empty() => format!("{who}  ·  {}", p.label),
            _ => who,
        }
    }
    fn bar_heart(&mut self, ui: &Ui, p: Pos2) {
        let path = if self.external().is_none() { self.now.path.clone() } else { None };
        let web = self.tube && self.web.logged() && !self.web.song.video.is_empty();
        if path.is_none() && !web {
            return;
        }
        let on = path.as_ref().map_or_else(|| self.web.liked(), |x| self.prefs.likes.contains(x));
        if d::tool(ui, p, if on { ic::HEART_ON } else { ic::HEART }, if on { tr("Descurtir") } else { tr("Curtir") }, false, true) {
            match path {
                Some(x) => self.like(&x),
                None => self.web.like(),
            }
        }
    }
    /// Embaralhar, anterior, tocar, próxima e repetir.
    fn bar_moves(&mut self, ui: &Ui, c: Pos2, k: f32) {
        let any = self.now.path.is_some();
        let can = self.external().map_or([any, any || !self.lib.songs.is_empty(), any, any], |p| p.can);
        let playing = self.sounding();
        let at = |x: f32| pos2(c.x + x * k, c.y);
        if self.external().is_none() || self.tube {
            if d::tool(ui, at(-100.), ic::SHUFFLE, tr("Embaralhar"), self.prefs.shuffle, true) {
                self.prefs.shuffle = !self.prefs.shuffle;
                self.dirty = true;
                self.web.set_shuffle(self.prefs.shuffle);
                self.engine.send(Cmd::Shuffle(self.prefs.shuffle))
            }
            let (i, hint) = match self.prefs.repeat {
                Repeat::Off => (ic::REPEAT, tr("Repetir a fila")),
                Repeat::All => (ic::REPEAT, tr("Repetir só esta")),
                Repeat::One => (ic::REPEAT_ONE, tr("Parar de repetir")),
            };
            if d::tool(ui, at(100.), i, hint, self.prefs.repeat != Repeat::Off, true) {
                self.prefs.repeat = match self.prefs.repeat {
                    Repeat::Off => Repeat::All,
                    Repeat::All => Repeat::One,
                    Repeat::One => Repeat::Off,
                };
                self.dirty = true;
                self.web.repeat = self.prefs.repeat;
                self.engine.send(Cmd::Repeat(self.prefs.repeat))
            }
        }
        if d::tool(ui, at(-52.), ic::PREV, tr("Anterior"), false, can[0]) {
            self.skip(false)
        }
        if d::play_button(ui, c, 22., playing, can[1]) {
            self.toggle()
        }
        if d::tool(ui, at(52.), ic::NEXT, tr("Próxima"), false, can[2]) {
            self.skip(true)
        }
    }
    /// Onde a música está: posição, duração e se dá para mexer.
    pub(super) fn clock(&self) -> (f32, f32, bool) {
        self.external().map_or((self.now.pos, self.now.secs, self.now.path.is_some()), |p| (p.pos, p.secs, p.can[3]))
    }
    fn bar_time(&mut self, ui: &Ui, line: Rect, words: bool) {
        let (pos, secs, can) = self.clock();
        if words {
            d::centered(ui, line.left() - 28., line.center().y, 50., &d::time(pos), font(12.), hue().sub);
            d::centered(ui, line.right() + 28., line.center().y, 50., &d::time(secs), font(12.), hue().sub)
        }
        if !can || secs <= 0. {
            d::progress(ui, line, if secs > 0. { pos / secs } else { 0. })
        } else if let Some(k) = d::slider(ui, line, pos / secs, tr("Posição"), false) {
            if self.external().is_some() { self.act(Act::Seek(k * secs)) } else { self.engine.send(Cmd::Seek(k * secs)) }
        }
    }
    fn bar_volume(&mut self, ui: &Ui, q: Rect) {
        let level = self.prefs.volume;
        let muted = level <= 0.001;
        if d::tool(ui, pos2(q.left() - 24., q.center().y), if muted { ic::MUTE } else { ic::VOLUME }, if muted { tr("Ligar som") } else { tr("Silenciar") }, false, true) {
            self.hush_toggle()
        }
        if let Some(v) = d::slider(ui, q, level, tr("Volume"), true) {
            self.set_volume(v)
        }
    }
    fn queue_button(&mut self, ui: &Ui, p: Pos2) {
        if d::tool(ui, p, ic::QUEUE, tr("Fila"), self.page == Page::Queue, true) {
            if self.page == Page::Queue { self.go_back() } else { self.go(Page::Queue) }
        }
    }
    /// Volume, fila, timer e mini player, encostados à direita.
    fn bar_tools(&mut self, ui: &mut Ui, right: f32, cy: f32) {
        if self.external().is_some() && !self.tube {
            if d::pill(ui, r(right - 196., cy - 18., 130., 36.), tr("Voltar ao PC"), false) {
                self.leave_remote(false)
            }
        } else {
            let q = r(right - 162., cy - 2., 86., 4.);
            self.bar_volume(ui, q);
            self.queue_button(ui, pos2(q.left() - 62., cy));
            self.sleep_button(ui, pos2(q.left() - 100., cy))
        }
        if d::tool(ui, pos2(right - 38., cy), ic::MINI, tr("Mini player"), false, true) {
            self.compact(ui.ctx())
        }
    }
    /// Barra fina: uma linha só, com o tempo na beirada de cima.
    fn strip(&mut self, ui: &mut Ui, q: Rect) {
        let (w, cy) = (q.width(), q.center().y + 1.);
        let side = ((w - 480.) / 2.).clamp(180., 340.);
        self.bar_info(ui, pos2(q.left() + 16., cy), side, 42.);
        self.bar_moves(ui, pos2(q.center().x, cy), 0.92);
        self.bar_tools(ui, q.right(), cy);
        let (pos, secs, _) = self.clock();
        if secs > 0. && w > 1060. {
            d::text(ui, q.center().x + 124., cy, 110., &format!("{} / {}", d::time(pos), d::time(secs)), font(12.), hue().sub);
        }
        self.bar_time(ui, r(q.left(), q.top(), w, 4.), false)
    }
    /// As próximas da fila: posição, nome, artista e capa.
    fn upcoming(&mut self, n: usize) -> Vec<Upcoming> {
        if self.tube {
            let list: Vec<_> = self.web.queue.iter().enumerate().skip(self.web.at + 1).take(n).map(|(i, x)| (i, x.title.clone(), x.artist.clone(), x.thumb.clone())).collect();
            return list.into_iter().map(|(i, t, a, u)| (i, t, a, self.thumb(&u))).collect();
        }
        if !self.local() {
            return vec![];
        }
        let list: Vec<(usize, PathBuf)> = self.now.queue.iter().enumerate().skip(self.now.index + 1).take(n).map(|(i, p)| (i, p.clone())).collect();
        list.into_iter()
            .map(|(n, p)| match self.lib.by_path.get(&p).copied() {
                Some(i) => {
                    let m = &self.lib.all[i].meta;
                    let (t, a) = (m.title.clone(), m.artist.clone());
                    (n, t, a, self.cover(i, false).map(|c| (c.tex.id(), c.tex.size_vec2())))
                }
                None => (n, tags::nice(&tags::stem(&p)), String::new(), None),
            })
            .collect()
    }
    /// Capas das próximas, para as fotos espalhadas.
    pub(super) fn next_art(&mut self, n: usize) -> Vec<(String, Option<(TextureId, Vec2)>)> {
        self.upcoming(n).into_iter().map(|x| (x.1, x.3)).collect()
    }
    /// A música num painel em pé, com as próximas embaixo.
    fn panel(&mut self, ui: &mut Ui, q: Rect) {
        let (x, w) = (q.left() + 22., q.width() - 44.);
        let mut y = q.top() + 22.;
        let (name, who, art, own) = self.current(false);
        let any = !name.is_empty();
        // Na tela da música a capa já está grande ali do lado.
        if self.page != Page::Now {
            let s = w.min(q.height() * 0.36);
            let art_q = r(x + (w - s) / 2., y, s, s);
            if any {
                let big = self.current(true).2.or(art);
                d::shadow(ui, art_q, 12, 8, 26, hue().shade(110));
                d::art(ui, art_q, big.map(|c| (c.tex.id(), c.tex.size_vec2())), 12, &own);
                if d::hit(ui, art_q, tr("Abrir tela da música"), 0).clicked() {
                    self.go(Page::Now)
                }
            } else {
                d::card(ui, art_q, 12, hue().card);
                d::mark(ui, art_q.center() - vec2(s * 0.14, 0.), s * 0.28, hue().tinted(0.33))
            }
            y += s + 24.
        } else {
            y += 8.
        }
        d::text(ui, x, y, w - 40., if any { &name } else { tr("Escolha uma música") }, title(17.5), if any { hue().text } else { hue().sub });
        if any {
            d::text(ui, x, y + 23., w - 40., &self.bar_sub(who), font(13.), hue().sub);
        }
        self.bar_heart(ui, pos2(q.right() - 36., y + 10.));
        y += 52.;
        let (pos, secs, _) = self.clock();
        self.bar_time(ui, r(x, y, w, 4.), false);
        d::text(ui, x, y + 18., 60., &d::time(pos), font(11.5), hue().sub);
        let end = d::time(secs);
        let ew = ui.painter().layout_no_wrap(end.clone(), font(11.5), hue().sub).size().x;
        d::text(ui, x + w - ew, y + 18., 60., &end, font(11.5), hue().sub);
        y += 50.;
        self.bar_moves(ui, pos2(q.center().x, y), 1.);
        y += 48.;
        if self.external().is_some() && !self.tube {
            if d::pill(ui, r(x, y - 17., 130., 34.), tr("Voltar ao PC"), false) {
                self.leave_remote(false)
            }
        } else {
            self.bar_volume(ui, r(x + 36., y - 2., w - 164., 4.));
            self.sleep_button(ui, pos2(x + w - 92., y));
            self.queue_button(ui, pos2(x + w - 52., y))
        }
        if d::tool(ui, pos2(x + w - 12., y), ic::MINI, tr("Mini player"), false, true) {
            self.compact(ui.ctx())
        }
        y += 34.;
        let rows = ((q.bottom() - y - 34.) / 48.).floor().max(0.) as usize;
        let list = self.upcoming(rows);
        if list.is_empty() {
            return;
        }
        d::text(ui, x, y + 10., w, tr("A seguir"), bold(13.), hue().sub);
        y += 26.;
        for (n, name, who, art) in list {
            let line = r(x - 8., y, w + 16., 46.);
            let a = d::hit(ui, line, &trf("Tocar {}", &[&name]), n);
            d::fill(ui, line, 8, hue().veil(13. * d::hover(ui, &a)));
            d::art(ui, r(x, y + 5., 36., 36.), art, 6, &name);
            d::text(ui, x + 48., y + if who.is_empty() { 23. } else { 15. }, w - 52., &name, bold(13.), hue().text);
            d::text(ui, x + 48., y + 32., w - 52., &who, font(12.), hue().sub);
            if a.clicked() {
                if self.tube { self.web.jump(n) } else { self.engine.send(Cmd::Jump(n)) }
            }
            y += 48.
        }
    }

    // ---- troca de música

    /// Anota o que está tocando; quando muda, o anterior fica guardado até sair de cena.
    pub(super) fn cast(&mut self, ctx: &Context, show: Show) {
        let lean = self.level() == Level::Lean;
        let s = &mut self.skin;
        if (&s.show.name, &s.show.who) != (&show.name, &show.who) {
            let old = std::mem::take(&mut s.show);
            s.old = (look().swap != Swap::None && !lean && !old.name.is_empty()).then_some(old);
            s.swapped = ctx.input(|i| i.time)
        }
        s.show = show
    }
    /// Desenha a peça principal da tela, com a troca do tema entre uma música e outra.
    /// O último número entregue a `draw` é a largura que aparece, para virar como uma carta.
    pub(super) fn piece(&mut self, ui: &mut Ui, q: Rect, draw: &dyn Fn(&Ui, &Show, f32)) {
        let l = look();
        let t = (ui.input(|i| i.time) - self.skin.swapped) as f32 * l.speed() / 0.6;
        if t >= 1. {
            self.skin.old = None
        }
        let Some(old) = &self.skin.old else { return draw(ui, &self.skin.show, 1.) };
        ui.ctx().request_repaint();
        let mut put = |show: &Show, shift: Vec2, size: f32, alpha: f32, wide: f32| {
            let mut part = ui.new_child(UiBuilder::new().max_rect(q));
            part.multiply_opacity(alpha.clamp(0., 1.));
            let layer = part.layer_id();
            let from = part.ctx().graphics_mut(|g| g.entry(layer).next_idx());
            draw(&part, show, wide);
            let to = emath::TSTransform::new(shift + q.center().to_vec2() * (1. - size), size);
            part.ctx().graphics_mut(|g| {
                let list = g.entry(layer);
                let end = list.next_idx();
                list.transform_range(from, end, to)
            })
        };
        // Primeiro sai o antigo, depois entra o novo.
        let leaving = t < 0.5;
        let k = if leaving { (t * 2.).powi(2) } else { ease(t * 2. - 1.) };
        let (show, away) = if leaving { (old, k) } else { (&self.skin.show, 1. - k) };
        let flat = matches!(l.stage, Stage::Cover | Stage::Photo | Stage::Words | Stage::Magazine);
        match l.swap {
            Swap::Slide => put(show, vec2(q.width() * 0.5 * if leaving { -away } else { away }, 0.), 1., 1. - away, 1.),
            Swap::Drop => put(show, vec2(0., q.height() * 0.4 * if leaving { away } else { -away }), 1., 1. - away, 1.),
            // Some no meio e a próxima nasce de lá.
            Swap::Swallow => put(show, Vec2::ZERO, (1. - away).max(0.01), (1. - away) * 3., 1.),
            // Só o que é plano vira como carta.
            Swap::Flip if flat => put(show, Vec2::ZERO, 1., 1., (1. - away).max(0.02)),
            Swap::Zoom | Swap::Flip => put(show, Vec2::ZERO, if leaving { 1. + 0.18 * away } else { 1. - 0.2 * away }, 1. - away, 1.),
            Swap::Fade | Swap::None => {
                put(old, Vec2::ZERO, 1., 1., 1.);
                put(&self.skin.show, Vec2::ZERO, 1., t, 1.)
            }
        }
    }
}
