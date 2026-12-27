//! O que acompanha a música: luzes, batida e letra no tempo.
use super::*;
use lume::{
    lyrics::{self, Timed},
    mood::{self, Level, Loud, Machine, Meter, Pulse},
};

type Rgb = [f32; 3];
type Answer = Result<Option<Timed>, ()>;
pub struct Live {
    pub machine: Machine,
    battery: bool,
    /// Outro programa está em tela cheia e o Lume não está em uso: nada se mexe.
    pub rest: bool,
    checked: Option<Instant>,
    pub loud: Loud,
    /// Volume medido do YouTube e intervalo entre quadros, em milésimos.
    pub raw: Option<f32>,
    pub pace: u32,
    meter: Option<Meter>,
    pub pulse: Pulse,
    drift: f32,
    /// Cor do fundo, com a precisão que a tela não tem.
    tint: Rgb,
    /// Luz do clipe: cores na tela, cores pedidas, força e hora do último aviso.
    halo: [Rgb; 16],
    goal: [Rgb; 16],
    pub lit: f32,
    seen: Option<Instant>,
    /// Letras já procuradas. Vazia: o LRCLIB não tem.
    words: HashMap<String, Option<Timed>>,
    asking: Option<(String, Receiver<Answer>)>,
    wait: Option<Instant>,
    /// A pessoa rolou a letra: o Lume espera um pouco antes de voltar a acompanhar.
    pub free: Option<Instant>,
}
impl Live {
    pub fn new(loud: Loud) -> Self {
        Self {
            machine: Machine::read(),
            battery: mood::on_battery(),
            rest: false,
            checked: None,
            loud,
            raw: None,
            pace: 28,
            meter: None,
            pulse: Pulse::default(),
            drift: 0.,
            tint: rgb(hue().ember),
            halo: Default::default(),
            goal: Default::default(),
            lit: 0.,
            seen: None,
            words: HashMap::new(),
            asking: None,
            wait: None,
            free: None,
        }
    }
    pub fn auto(&self) -> Level {
        self.machine.level(self.battery)
    }
}
fn rgb(c: Color32) -> Rgb {
    [c.r() as f32, c.g() as f32, c.b() as f32]
}
/// Situação da letra no tempo.
pub enum Sync {
    /// Falta a permissão.
    Ask,
    Looking,
    Missing,
    Found(Timed),
}

impl App {
    pub(super) fn level(&self) -> Level {
        match self.prefs.effects {
            1 => Level::Lean,
            2 => Level::Mid,
            3 => Level::Full,
            _ => self.live.auto(),
        }
    }
    /// Com a janela minimizada, nada é medido.
    pub(super) fn unseen(&mut self) {
        self.live.meter = None;
        if self.planet.on { self.live.loud.watch(false) }
        self.web.dim()
    }
    /// Mede a música e acerta as luzes antes de desenhar. `clip`: o clipe está na tela.
    pub(super) fn ambient(&mut self, ctx: &Context, clip: bool) {
        let (dt, time, focused) = ctx.input(|i| (i.unstable_dt, i.time, i.viewport().focused != Some(false)));
        let dt = if dt < 0.25 { dt } else { 1. / 60. };
        let l = &mut self.live;
        let check = l.checked.is_none_or(|t| t.elapsed() > Duration::from_secs(2));
        if check {
            l.checked = Some(Instant::now());
            l.battery = mood::on_battery();
            l.rest = !focused && mood::fullscreen()
        }
        let (level, own) = (self.level(), self.tube || self.local());
        let playing = self.external().map_or(self.now.playing, |p| p.playing);
        let rest = self.live.rest;
        let calm = level == Level::Lean || rest;
        let moving = playing && own && self.prefs.motion && !calm;
        let local_planet = self.local() && self.page == Page::Now && !self.mini && self.now.path.is_some();
        let hears = self.hears();
        let l = &mut self.live;
        l.loud.watch((hears || (self.planet.on && local_planet)) && !self.tube);
        if !(moving || hears || self.planet.on && self.page==Page::Now && !self.mini) || !self.tube {
            l.meter = None
        } else if (check || l.meter.is_none())
            && let Some(pid) = self.web.pid()
            && l.meter.as_ref().is_none_or(|m| m.pid != pid)
        {
            l.meter = Some(Meter::new(pid))
        }
        l.raw = l.meter.as_ref().and_then(Meter::get);
        if moving {
            let x = if self.tube { l.raw } else { Some(l.loud.get()) };
            l.pulse.feed(x, dt, time);
            if level == Level::Full {
                l.drift = (l.drift + dt * 0.35) % std::f32::consts::TAU
            }
        } else {
            l.pulse.rest(dt)
        }
        // Os pauzinhos seguem fluidos mesmo com um jogo na outra tela.
        let pace = if level == Level::Full && !rest { 10 } else { 28 };
        l.pace = pace;
        d::air(l.pulse.now, 0.16 * l.drift.sin(), pace);
        // A luz do clipe.
        self.web.glow = if level == Level::Lean || rest {
            0
        } else if level == Level::Full {
            90
        } else {
            130
        };
        if let Some(h) = self.web.halo() {
            l.goal = h.map(|c| [(c >> 16 & 255) as f32, (c >> 8 & 255) as f32, (c & 255) as f32]);
            if l.lit < 0.02 {
                l.halo = l.goal
            }
            l.seen = Some(Instant::now())
        }
        // Em pausa a última cor fica; num anúncio a luz se apaga.
        let on = clip && level > Level::Lean && l.seen.is_some_and(|t| !playing || t.elapsed() < Duration::from_millis(1500));
        let k = 1. - (-dt * 5.).exp();
        l.lit += (on as u8 as f32 - l.lit) * k;
        if !clip || l.lit < 0.01 && !on {
            l.lit = 0.;
            if !clip {
                l.seen = None
            }
        }
        for (a, b) in l.halo.iter_mut().flatten().zip(l.goal.iter().flatten()) {
            *a += (b - *a) * k
        }
        // A luz do clipe corre lisa mesmo com o resto da tela parado.
        if moving || clip && playing && !calm || !rest && (l.pulse.now > 0. || l.lit > 0. && l.lit < 0.99) {
            ctx.request_repaint_after(Duration::from_millis(pace as u64))
        }
    }
    /// Leva a cor do fundo aos poucos até a da música.
    pub(super) fn lean_to(&mut self, ctx: &Context, goal: Color32) {
        if goal == self.tint {
            return;
        }
        let (c, k) = (&mut self.live.tint, 1. - (-skin::passed(ctx) * 7.5).exp());
        let mut far = false;
        for (a, b) in c.iter_mut().zip(rgb(goal)) {
            *a += (b - *a) * k;
            far |= (b - *a).abs() > 1.
        }
        if far {
            self.tint = Color32::from_rgb(c[0] as u8, c[1] as u8, c[2] as u8);
            ctx.request_repaint()
        } else {
            self.tint = goal;
            *c = rgb(goal)
        }
    }
    /// Cor média do clipe, quando ele ilumina a tela.
    pub(super) fn clip_tint(&self) -> Option<Color32> {
        let l = &self.live;
        (l.lit > 0.5).then(|| {
            let [r, g, b] = [0, 1, 2].map(|i| (l.halo.iter().map(|c| c[i]).sum::<f32>() / 16.) as u8);
            Color32::from_rgb(r, g, b)
        })
    }
    pub(super) fn draw_halo(&self, ui: &Ui, q: Rect) {
        let l = &self.live;
        if l.lit > 0. {
            let (reach, k) = if self.level() == Level::Full { (190., 0.8 + 0.2 * l.pulse.now) } else { (130., 0.7) };
            d::halo(ui, q, &l.halo.map(|c| Color32::from_rgb(c[0] as u8, c[1] as u8, c[2] as u8)), reach, k * l.lit)
        }
    }
    /// Letra no tempo da música que está na barra.
    pub(super) fn timed(&mut self, ctx: &Context) -> Sync {
        if !self.prefs.timed_lyrics {
            return Sync::Ask;
        }
        let (id, title, artist, secs) = if self.tube {
            let s = &self.web.song;
            if s.ad || self.web.loading() {
                return Sync::Looking;
            }
            (s.video.clone(), s.title.clone(), s.artist.clone(), s.secs)
        } else {
            let Some(p) = &self.now.path else { return Sync::Missing };
            let Some(m) = self.lib.get(p).map(|t| &t.meta) else { return Sync::Missing };
            (p.to_string_lossy().into_owned(), m.title.clone(), m.artist.clone(), self.now.secs)
        };
        if id.is_empty() || title.is_empty() || artist.is_empty() || !(20. ..3600.).contains(&secs) {
            return Sync::Missing;
        }
        // A duração faz parte: o som do clipe não segue os tempos da música.
        let key = format!("{id}/{}", secs.round());
        let l = &mut self.live;
        if let Some((k, rx)) = &l.asking
            && let Ok(r) = rx.try_recv()
        {
            match r {
                Ok(found) => {
                    if l.words.len() > 60 {
                        l.words.clear()
                    }
                    l.words.insert(k.clone(), found);
                }
                Err(()) => l.wait = Some(Instant::now() + Duration::from_secs(20)),
            }
            l.asking = None
        }
        if let Some(w) = l.words.get(&key) {
            return w.clone().map_or(Sync::Missing, Sync::Found);
        }
        if l.wait.is_some_and(|t| t > Instant::now()) {
            return Sync::Missing;
        }
        if l.asking.is_none() {
            let (tx, rx) = mpsc::channel();
            l.asking = Some((key, rx));
            let ctx = ctx.clone();
            std::thread::spawn(move || {
                let _ = tx.send(lyrics::find(&artist, &title, secs));
                ctx.request_repaint()
            });
        }
        Sync::Looking
    }
    /// A letra em qualquer retângulo; num baixo, vira karaokê. Tempo negativo: a linha não acompanha a música.
    pub(super) fn words(&mut self, ui: &mut Ui, q: Rect, lines: &[(f32, String)], sync: &Sync, big: f32, centered: bool) {
        let big = big * look().verse as f32 / 100.;
        // O medidor fica no pé da página: a letra para antes dele.
        let foot = self.skin.places.page.height() - 92.;
        let q = if look().meter != look::Meter::None && look().stage != Stage::Tape && q.top() < foot - 80. { q.with_max_y(q.bottom().min(foot)) } else { q };
        let timed = lines.iter().any(|l| l.0 >= 0.);
        let mut top = q.top();
        if !timed {
            // O aviso aparece inteiro: ele diz o que sai do PC.
            let note = |ui: &Ui, y: f32, s: &str| {
                let mut job = egui::text::LayoutJob::simple(s.into(), font(12.5), hue().sub, q.width());
                let mut x = q.left();
                if centered {
                    (job.halign, x) = (Align::Center, q.center().x)
                }
                let text = ui.painter().layout_job(job);
                let tall = text.size().y;
                ui.painter().galley(pos2(x, y), text, hue().sub);
                tall
            };
            match sync {
                Sync::Ask => {
                    let s = tr("Acompanhar a música");
                    let w = d::pill_w(ui, s);
                    if d::pill(ui, r(if centered { q.center().x - w / 2. } else { q.left() }, top, w, 34.), s, false) {
                        self.prefs.timed_lyrics = true;
                        self.dirty = true
                    }
                    top += 57. + note(ui, top + 41.5, tr("Procura os tempos no LRCLIB: envia artista, título e duração."))
                }
                Sync::Looking => top += 17. + note(ui, top + 3.5, tr("Procurando os tempos da letra…")),
                _ => top += 17. + note(ui, top + 3.5, tr("Esta música não tem letra com os tempos.")),
            }
        }
        let area = Rect::from_min_max(pos2(q.left(), top), q.max);
        let pos = if self.tube { self.web.pos() } else { self.now.pos };
        let at = lines.iter().rposition(|l| l.0 >= 0. && l.0 <= pos + 0.2).unwrap_or(usize::MAX);
        let id = if self.tube { self.web.song.video.clone() } else { self.now.started.to_string() };
        if timed {
            let touched = d::pointer(ui).is_some_and(|p| area.contains(p)) && ui.input(|i| i.pointer.has_pointer() && (i.smooth_scroll_delta().y != 0. || i.pointer.is_decidedly_dragging()));
            if touched {
                self.live.free = Some(Instant::now());
                // Ao voltar, a linha atual conta como nova.
                self.lyric_line = usize::MAX
            }
            if self.live.free.is_some_and(|t| t.elapsed() > Duration::from_secs(4)) {
                self.live.free = None
            }
        }
        let free = self.live.free.is_some();
        let lean = self.level() == Level::Lean;
        let mut seek = None;
        ui.scope_builder(UiBuilder::new().max_rect(area), |ui| {
            ui.spacing_mut().scroll.fade.strength = 0.;
            ScrollArea::vertical().id_salt(("letra", id, timed)).auto_shrink([false, false]).scroll_bar_visibility(scroll_area::ScrollBarVisibility::AlwaysHidden).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = if timed { 12. } else { 15. };
                // Sem os tempos, a letra começa no alto e a pessoa rola.
                ui.add_space(if !timed {
                    12.
                } else if area.height() < 220. {
                    area.height() / 2. - big * 0.6
                } else {
                    area.height() * 0.35
                });
                for (i, (t, s)) in lines.iter().enumerate() {
                    let on = i == at;
                    if *t < 0. {
                        let line = Label::new(RichText::new(s).font(title((big * 17. / 26.).clamp(15., 24.))).color(hue().text));
                        if centered {
                            ui.vertical_centered(|ui| ui.add(line));
                        } else {
                            ui.add(line);
                        }
                        continue;
                    }
                    // A linha ocupa sempre o tamanho maior; só o desenho cresce, e nada pula.
                    let mut job = egui::text::LayoutJob::simple(s.clone(), title(big), hue().text, ui.available_width());
                    if centered {
                        job.halign = Align::Center
                    }
                    let text = ui.painter().layout_job(job);
                    let (q, a) = ui.allocate_exact_size(vec2(ui.available_width(), text.size().y), Sense::click());
                    if on && !free && at != self.lyric_line {
                        self.lyric_line = at;
                        a.scroll_to_me(Some(Align::Center))
                    }
                    if ui.is_rect_visible(q) {
                        let k = ui.ctx().animate_bool_with_time(a.id.with("k"), on, if lean { 0.12 } else { 0.28 });
                        let c = hue().text.gamma_multiply(if a.hovered() { 0.68 } else { 0.4 });
                        // Some aos poucos nas beiradas, em vez de aparecer cortada.
                        let edge = ((q.center().y - area.top()).min(area.bottom() - q.center().y) / 34.).clamp(0., 1.);
                        let (at, side) = if centered { (q.center_top(), q.center()) } else { (q.min, q.left_center()) };
                        let mut x = epaint::TextShape::new(at, text, hue().text).with_override_text_color(c.lerp_to_gamma(hue().text, k).gamma_multiply(edge));
                        let size = 0.86 + 0.14 * k;
                        x.transform(emath::TSTransform::new(side.to_vec2() * (1. - size), size));
                        ui.painter().add(x);
                    }
                    if a.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                        seek = Some(*t)
                    }
                }
                ui.add_space(area.height() * 0.5)
            });
        });
        if let Some(t) = seek {
            self.live.free = None;
            if self.tube { self.web.seek(t) } else { self.engine.send(Cmd::Seek(t)) }
        }
        // Acorda na hora do próximo verso.
        let playing = self.external().map_or(self.now.playing, |p| p.playing);
        if timed && playing {
            if let Some(n) = lines.iter().find(|l| l.0 > pos + 0.2) {
                ui.ctx().request_repaint_after(Duration::from_secs_f32((n.0 - pos - 0.19).clamp(0.01, 5.)))
            }
            if free {
                ui.ctx().request_repaint_after(Duration::from_millis(500))
            }
        }
    }
}
