//! Ajustes, uma seção por vez.
use super::*;
use lume::{discord, eq};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Section {
    Account,
    #[default]
    Look,
    Language,
    Sound,
    Lyrics,
    Clips,
    Content,
    Saves,
    Mini,
    Keys,
    Discord,
    Extra,
    About,
}
const SECTIONS: [(Section, &str, &str); 13] = [
    (Section::Account, ic::PERSON, mark("Conta")),
    (Section::Look, "\u{e790}", mark("Aparência")),
    (Section::Language, "\u{e774}", mark("Idioma")),
    (Section::Sound, ic::VOLUME, mark("Som")),
    (Section::Lyrics, "\u{e8d2}", mark("Letras")),
    (Section::Clips, "\u{e714}", mark("Clipes")),
    (Section::Content, ic::FOLDER, mark("Conteúdo")),
    (Section::Saves, ic::DOWNLOAD, mark("Downloads")),
    (Section::Mini, ic::MINI, mark("Mini player")),
    (Section::Keys, "\u{e765}", mark("Atalhos")),
    (Section::Discord, "\u{e8bd}", mark("Discord")),
    (Section::Extra, "\u{e90f}", mark("Avançado")),
    (Section::About, "\u{e946}", mark("Sobre")),
];
const FADES: [(&str, u8); 5] = [(mark("Sem"), 0), ("3 s", 3), ("5 s", 5), ("8 s", 8), ("12 s", 12)];

/// Coluna de ajustes: cada linha é um cartão com o texto à esquerda e o controle à direita.
pub struct Form<'a> {
    pub ui: &'a mut Ui,
    pub x: f32,
    pub y: f32,
    pub w: f32,
}
impl Form<'_> {
    /// `room`: largura do controle. `below`: altura extra embaixo do texto. Devolve o cartão e onde começa o extra.
    pub fn row(&mut self, name: &str, sub: &str, room: f32, below: f32) -> (Rect, f32) {
        let tw = self.w - 36. - if room > 0. { room + 16. } else { 0. };
        let g = self.ui.painter().layout(sub.to_owned(), font(13.), hue().sub, tw.max(80.));
        let text = if sub.is_empty() { 20. } else { 24. + g.size().y };
        let head = (text + 28.).max(62.);
        let q = r(self.x, self.y, self.w, head + below);
        d::card(self.ui, q, 14, plate());
        let top = q.top() + (head - text) / 2.;
        d::text(self.ui, q.left() + 18., top + 10., tw, name, bold(14.5), hue().text);
        if !sub.is_empty() {
            self.ui.painter().galley(pos2(q.left() + 18., top + 23.), g, hue().sub);
        }
        self.y += q.height() + 8.;
        (q, q.top() + head)
    }
    /// Meio do lado direito, para um controle de largura `w`.
    fn side(q: Rect, end: f32, w: f32) -> (f32, f32) {
        (q.right() - 18. - w, (q.top() + end) / 2.)
    }
    pub fn switch(&mut self, name: &str, sub: &str, on: bool) -> bool {
        let (q, end) = self.row(name, sub, 46., 0.);
        let (x, y) = Self::side(q, end, 46.);
        d::switch(self.ui, pos2(x + 23., y), on, name)
    }
    /// Pílulas à direita, ou embaixo quando a janela é estreita.
    fn choice(&mut self, name: &str, sub: &str, names: &[&str], now: usize) -> Option<usize> {
        let names: Vec<&str> = names.iter().map(|s| tr(s)).collect();
        let wide: f32 = names.iter().map(|s| d::pill_w(self.ui, s)).sum::<f32>() - 6.;
        let fits = wide < self.w * 0.55;
        let (q, end) = self.row(name, sub, if fits { wide } else { 0. }, if fits { 0. } else { 44. });
        let (right, y) = if fits { (q.right() - 18., (q.top() + end) / 2. - 17.) } else { (q.left() + 18. + wide, end - 4.) };
        choice(self.ui, right, y, &names, now as u8).map(|i| i as usize)
    }
    /// Um botão à direita.
    pub fn button(&mut self, name: &str, sub: &str, label: &str, strong: bool) -> bool {
        let w = d::pill_w(self.ui, label);
        let (q, end) = self.row(name, sub, w, 0.);
        let (x, y) = Self::side(q, end, w);
        d::pill(self.ui, r(x, y - 17., w, 34.), label, strong)
    }
    fn note(&mut self, s: &str) {
        self.y += d::para(self.ui, self.x + 4., self.y + 4., self.w - 8., s, 13., hue().sub) + 18.
    }
    pub fn head(&mut self, s: &str) {
        d::text(self.ui, self.x + 2., self.y + 16., self.w, s, bold(13.5), hue().sub);
        self.y += 32.
    }
}
/// Fundo dos cartões: mais discreto que o dos botões, que ficam em cima dele.
pub fn plate() -> Color32 {
    d::mix(hue().bg, hue().card, 0.5)
}
impl App {
    #[cfg(feature = "roteiro")]
    pub(super) fn nth_section(&mut self, n: usize) {
        self.section = SECTIONS[n].0
    }
    pub(super) fn open_settings(&mut self, s: Section) {
        self.section = s;
        self.go(Page::Settings)
    }
    pub(super) fn settings(&mut self, ui: &mut Ui, x: f32, w: f32, b: f32) {
        self.header(ui, x, w, tr("Ajustes"), "");
        // Do tamanho do nome mais comprido, que muda com o idioma.
        let wide = SECTIONS.iter().map(|s| ui.painter().layout_no_wrap(tr(s.2).to_owned(), bold(14.), hue().text).size().x).fold(0., f32::max) + 50.;
        let nav = if w < 640. { wide.clamp(136., 190.) } else { wide.clamp(168., 210.) };
        let step = ((b - 96.) / SECTIONS.len() as f32).min(42.);
        for (i, (s, icon, name)) in SECTIONS.into_iter().enumerate() {
            let name = tr(name);
            let q = r(x - 12., 84. + i as f32 * step, nav, step - 3.);
            let a = d::hit(ui, q, name, i);
            let (on, k) = (self.section == s, d::hover(ui, &a));
            d::fill(ui, q, 10, if on { hue().tinted(0.115) } else { hue().veil(13. * k) });
            let c = if on { hue().ember } else { d::mix(hue().sub, hue().text, k) };
            d::icon(ui, pos2(q.left() + 20., q.center().y), icon, 15., c);
            d::text(ui, q.left() + 40., q.center().y - 0.5, nav - 46., name, if on { bold(14.) } else { font(14.) }, c);
            if a.clicked() {
                self.section = s;
                self.capture = None;
                self.look_tools();
            }
        }
        let left = x + nav + 14.;
        let fw = (x + w - left).min(720.);
        Self::scroll(ui, r(left, 84., fw + 16., b - 84.), ("ajustes", self.section as u8), |ui, p| {
            let mut f = Form { ui, x: p.x, y: p.y, w: fw };
            match self.section {
                Section::Account => self.set_account(&mut f),
                Section::Look => self.set_look(&mut f),
                Section::Language => self.set_language(&mut f),
                Section::Sound => self.set_sound(&mut f),
                Section::Lyrics => self.set_lyrics(&mut f),
                Section::Clips => self.set_clips(&mut f),
                Section::Content => self.set_content(&mut f),
                Section::Saves => self.set_saves(&mut f),
                Section::Mini => self.set_mini(&mut f),
                Section::Keys => self.set_keys(&mut f),
                Section::Discord => self.set_discord(&mut f),
                Section::Extra => self.set_extra(&mut f),
                Section::About => self.set_about(&mut f),
            }
            (f.y, ())
        });
    }

    fn set_account(&mut self, f: &mut Form) {
        let (logged, on) = (self.web.logged(), self.prefs.tube);
        if !on {
            if f.button("YouTube Music", tr("Desligado. Conecte para buscar e ouvir por aqui, com ou sem conta."), tr("Conectar"), true) {
                self.go(Page::Music)
            }
        } else {
            let sub = match (logged, self.web.member) {
                (true, Some(true)) => tr("Conectada, com Premium."),
                (true, _) => tr("Conectada."),
                _ => tr("Ligado, sem conta. Busca e rádio já funcionam; playlists e curtidas precisam de conta."),
            };
            if f.button("YouTube Music", sub, if logged { tr("Trocar de conta") } else { tr("Entrar na conta") }, !logged) {
                if logged { self.leave_account(f.ui.ctx(), true) } else { self.sign_in() }
            }
            let (name, sub, label) =
                if logged { (tr("Sair da conta"), tr("Apaga o login e os dados do YouTube Music deste PC. Nada muda na sua conta."), tr("Sair")) } else { (tr("Desligar o YouTube Music"), tr("O Lume volta a tocar só o que está no PC."), tr("Desligar")) };
            if f.button(name, sub, label, false) {
                self.leave_account(f.ui.ctx(), false)
            }
        }
        f.note(tr("A senha é digitada na página do próprio Google. O Lume não vê a senha nem os cookies, e o login fica só neste PC."))
    }

    /// Quanto o Lume se mexe neste PC: vale para todos os temas.
    pub(super) fn set_motion(&mut self, f: &mut Form) {
        let sub = match self.prefs.effects {
            0 => trf("{} neste PC: {}.", &[&(self.live.auto().name()), &(self.live.machine.describe())]),
            1 => tr("Só o essencial. É o que menos gasta.").into(),
            2 => tr("Com a luz em volta do clipe.").into(),
            _ => tr("A luz do clipe vai mais longe e tudo fica mais fluido.").into(),
        };
        if let Some(i) = f.choice(tr("Efeitos visuais"), &sub, &[tr("Automático"), tr("Leve"), tr("Médio"), tr("Completo")], self.prefs.effects as usize) {
            self.prefs.effects = i as u8;
            self.dirty = true
        }
        let sub = if self.level() == Level::Lean { tr("Precisa dos efeitos no Médio ou no Completo.") } else { tr("A luz do fundo mexe com a música. No Completo, a capa também.") };
        if f.switch(tr("Fundo e capa na batida"), sub, self.prefs.motion) {
            self.prefs.motion = !self.prefs.motion;
            self.dirty = true
        }
    }

    /// Manda o equalizador para quem toca: o Lume e, se a pessoa ligou, o player do YouTube.
    pub(super) fn tune(&mut self) {
        let g = eq::gains(&self.prefs.bands);
        self.engine.eq.set(self.prefs.eq, &g);
        self.web.set_eq((self.prefs.eq && self.prefs.eq_tube && g.iter().any(|x| *x != 0.)).then(|| (eq::guard(&g), g)))
    }
    pub(super) fn analyze(&self) {
        if self.prefs.normalize {
            self.engine.send(Cmd::Analyze(self.paths(&self.lib.songs)))
        }
    }
    fn set_sound(&mut self, f: &mut Form) {
        if f.switch(tr("Igualar volume"), tr("Só nas músicas do PC. Usa ReplayGain ou analisa em segundo plano. O resultado vale na próxima reprodução."), self.prefs.normalize) {
            self.prefs.normalize = !self.prefs.normalize;
            self.dirty = true;
            self.engine.send(Cmd::Normalize(self.prefs.normalize));
            self.analyze();
        }
        let on = self.prefs.eq;
        if f.switch(tr("Equalizador"), if on { tr("Arraste as faixas. Dois cliques numa faixa voltam ao meio.") } else { tr("Mais grave, mais voz ou do seu jeito. Desligado, o som passa intacto.") }, on) {
            self.prefs.eq = !on;
            self.dirty = true;
            self.tune()
        }
        if on {
            self.bands(f);
            if f.switch(tr("Usar também no YouTube"), tr("Experimental. O som do player oficial passa pelo equalizador dentro da página. O YouTube não prevê esse uso: se algo falhar, desligue."), self.prefs.eq_tube) {
                self.prefs.eq_tube = !self.prefs.eq_tube;
                self.dirty = true;
                self.tune()
            }
        }
        let at = FADES.iter().position(|x| x.1 == self.prefs.fade).unwrap_or(0);
        if let Some(i) = f.choice(tr("Transição entre músicas"), tr("No PC, uma termina enquanto a outra começa. No YouTube, que não deixa tocar duas juntas, uma some e a outra aparece."), &FADES.map(|x| x.0), at) {
            self.prefs.fade = FADES[i].1;
            self.engine.send(Cmd::Fade(self.prefs.fade as f32));
            self.web.fade = self.prefs.fade as f32;
            self.dirty = true
        }
        let now = if self.tube {
            self.web.quality_now().filter(|_| !self.web.song.video.is_empty())
        } else if self.local() && self.now.path.is_some() {
            Some(self.now.detail.clone())
        } else {
            None
        };
        let sub = match &now {
            Some(n) if self.tube => format!("{n}.  {}", tr(self.web.sound_note())),
            Some(n) => trf("Tocando agora:  {}", &[&n]),
            None if self.prefs.best_sound => tr("A melhor que a sua conta libera. A alta do Premium gasta mais memória e internet.").into(),
            None => tr("Cerca de 130 kbps. Gasta menos memória e internet.").into(),
        };
        if let Some(i) = f.choice(tr("Qualidade no YouTube"), &sub, &[tr("Máxima"), tr("Leve")], usize::from(!self.prefs.best_sound)) {
            self.prefs.best_sound = i == 0;
            self.web.set_best(i == 0);
            self.dirty = true
        }
        let name = if self.prefs.device.is_empty() { tr("Padrão do Windows").to_owned() } else { self.prefs.device.clone() };
        let name = format!("{}  ⏷", name.chars().take(32).collect::<String>());
        let room = f.ui.painter().layout_no_wrap(name.clone(), font(14.), hue().text).size().x + 34.;
        let (q, end) = f.row(tr("Saída de som"), tr("Onde as músicas do PC tocam."), room.min(270.), 0.);
        f.ui.scope_builder(UiBuilder::new().max_rect(r(q.right() - 288., (q.top() + end) / 2. - 18., 276., 36.)).layout(Layout::right_to_left(Align::Center)), |ui| {
            ui.menu_button(RichText::new(name).font(font(14.)), |ui| {
                ui.set_min_width(260.);
                for dev in std::iter::once(String::new()).chain(self.devices.clone()) {
                    let label = if dev.is_empty() { tr("Padrão do Windows") } else { &dev };
                    if ui.button(label).clicked() {
                        self.prefs.device = dev.clone();
                        self.dirty = true;
                        self.engine.send(Cmd::Output(dev, self.prefs.original_rate))
                    }
                }
            });
        });
        if f.switch(tr("Taxa original da música"), tr("Evita conversão quando a placa de som aceita a taxa do arquivo."), self.prefs.original_rate) {
            self.prefs.original_rate = !self.prefs.original_rate;
            self.dirty = true;
            self.engine.send(Cmd::Output(self.prefs.device.clone(), self.prefs.original_rate))
        }
    }
    /// As dez faixas, com a curva por trás.
    fn bands(&mut self, f: &mut Form) {
        let mut g = eq::gains(&self.prefs.bands);
        let old = g;
        // Pílulas dos estilos prontos, em quantas linhas precisar.
        let (mut px, mut py) = (f.x + 18., 18.);
        let spots: Vec<(f32, f32, f32)> = eq::PRESETS
            .iter()
            .map(|(s, _)| {
                let pw = d::pill_w(f.ui, tr(s)) - 4.;
                if px + pw > f.x + f.w - 18. {
                    px = f.x + 18.;
                    py += 40.
                }
                let at = (px, py, pw);
                px += pw + 6.;
                at
            })
            .collect();
        let top = f.y + py + 34. + 26.;
        let q = r(f.x, f.y, f.w, py + 34. + 26. + 150. + 34.);
        d::fill(f.ui, q, 14, plate());
        for ((s, v), (px, py, pw)) in eq::PRESETS.iter().zip(spots) {
            if d::pill(f.ui, r(px, f.y + py, pw, 34.), tr(s), g == *v) {
                g = *v
            }
        }
        let area = r(f.x + 40., top, f.w - 80., 150.);
        let step = area.width() / 9.;
        let at = |v: f32| area.center().y - v / eq::REACH * (area.height() / 2. - 8.);
        for v in [-eq::REACH, 0., eq::REACH] {
            f.ui.painter().hline(area.x_range().expand(18.), at(v), Stroke::new(1., hue().line));
            d::centered(f.ui, area.left() - 28., at(v), 24., &format!("{v:+.0}").replace("+0", "0"), font(10.5), hue().sub)
        }
        let line: Vec<Pos2> = (0..=90)
            .map(|i| {
                let k = i as f32 / 10.;
                let hz = 31.25 * 2f32.powf(k);
                pos2(area.left() + k * step, at(eq::curve(&g, hz).clamp(-eq::REACH - 1., eq::REACH + 1.)))
            })
            .collect();
        f.ui.painter().add(Shape::line(line, Stroke::new(2.5, hue().ember.gamma_multiply(0.55))));
        for (i, g) in g.iter_mut().enumerate() {
            let x = area.left() + i as f32 * step;
            let hz = eq::BANDS[i];
            let label = if hz >= 1000. { trf("{} mil", &[&format!("{:.0}", hz / 1000.)]) } else { format!("{hz:.0}") };
            let a = f.ui.interact(Rect::from_center_size(pos2(x, area.center().y), vec2(step.min(44.), area.height() + 12.)), f.ui.scope_id().with(("faixa", i)), Sense::click_and_drag()).on_hover_cursor(CursorIcon::ResizeVertical);
            a.widget_info(|| WidgetInfo::slider(true, *g as f64, trf("Faixa de {} hertz", &[&label])));
            if a.double_clicked() {
                *g = 0.
            } else if (a.dragged() || a.clicked())
                && let Some(p) = a.interact_pointer_pos()
            {
                let v = (area.center().y - p.y) / (area.height() / 2. - 8.) * eq::REACH;
                // Perto do meio, gruda no zero.
                *g = if v.abs() < 0.6 { 0. } else { (v * 2.).round() / 2. }.clamp(-eq::REACH, eq::REACH)
            }
            if a.has_focus() {
                let k = f.ui.input(|i| i.key_pressed(Key::ArrowUp) as i32 - i.key_pressed(Key::ArrowDown) as i32);
                *g = (*g + k as f32 * 0.5).clamp(-eq::REACH, eq::REACH)
            }
            let live = a.hovered() || a.dragged() || a.has_focus();
            d::fill(f.ui, Rect::from_center_size(pos2(x, area.center().y), vec2(4., area.height() - 16.)), 2, hue().over(hue().card, 0.14));
            let (a0, b0) = (at(0.).min(at(*g)), at(0.).max(at(*g)));
            d::fill(f.ui, Rect::from_min_max(pos2(x - 2., a0), pos2(x + 2., b0)), 2, hue().ember);
            f.ui.painter().circle_filled(pos2(x, at(*g)), if live { 8.5 } else { 7. }, hue().ember);
            f.ui.painter().circle_filled(pos2(x, at(*g)), 3., plate());
            d::centered(f.ui, x, area.bottom() + 14., step, &if live { format!("{:+.1}", *g).replace('.', ",") } else { label }, font(11.), if live { hue().text } else { hue().sub })
        }
        f.y += q.height() + 8.;
        if g != old {
            self.prefs.bands = g.to_vec();
            self.dirty = true;
            self.tune()
        }
    }

    fn set_lyrics(&mut self, f: &mut Form) {
        if f.switch(tr("Letra acompanhando a música"), tr("Quando faltam os tempos, procura no LRCLIB. Envia artista, título e duração."), self.prefs.timed_lyrics) {
            self.prefs.timed_lyrics = !self.prefs.timed_lyrics;
            self.dirty = true
        }
        f.note(tr("A letra aparece na tela da música. Clique num verso para ir até ele; role com o mouse para ler à frente."))
    }
    fn set_clips(&mut self, f: &mut Form) {
        if f.switch(tr("Continuar no clipe"), tr("Se você está vendo um clipe, a próxima música também abre com o dela."), self.prefs.keep_clip) {
            self.prefs.keep_clip = !self.prefs.keep_clip;
            self.web.keep = self.prefs.keep_clip;
            self.dirty = true
        }
        let sub = match self.prefs.quality {
            1 => tr("Até 1080p. Usa mais internet, memória e processador."),
            2 => tr("240p, para internet fraca ou plano limitado."),
            _ => tr("480p ou 720p, conforme a janela."),
        };
        if let Some(i) = f.choice(tr("Imagem do clipe"), sub, &[tr("Automática"), tr("Máxima"), tr("Economia")], self.prefs.quality as usize) {
            self.prefs.quality = i as u8;
            self.web.quality = i as u8;
            self.dirty = true
        }
        if f.switch(tr("Legenda"), tr("Liga sozinha nos clipes que têm legenda."), self.prefs.captions) {
            self.prefs.captions = !self.prefs.captions;
            self.web.captions = self.prefs.captions;
            self.dirty = true
        }
    }

    fn set_language(&mut self, f: &mut Form) {
        let names = LANGS.map(|l| l.1);
        let now = LANGS.iter().position(|l| l.0 == lang::code()).unwrap_or(0);
        if let Some(i) = f.options(tr("Idioma do Lume"), tr("Vale também para as páginas e legendas do YouTube Music. Nomes de músicas e artistas ficam como são."), &names, now) {
            self.speak(f.ui.ctx(), LANGS[i].0)
        }
    }

    fn set_content(&mut self, f: &mut Form) {
        f.head(tr("Pastas de música"));
        if self.choosing {
            let cols = if f.w > 560. { 2 } else { 1 };
            let cw = (f.w + 10.) / cols as f32;
            for i in 0..self.choices.len() {
                self.folder_choice(f.ui, r(f.x + (i % cols) as f32 * cw, f.y + (i / cols) as f32 * 66., cw - 10., 58.), i)
            }
            f.y += self.choices.len().div_ceil(cols) as f32 * 66.
        } else {
            let mut off = None;
            for (i, c) in self.choices.iter().enumerate().filter(|c| c.1.on) {
                let q = r(f.x, f.y, f.w, 52.);
                d::fill(f.ui, q, 12, plate());
                d::icon(f.ui, pos2(q.left() + 26., q.center().y), ic::FOLDER, 15., hue().ember);
                d::text(f.ui, q.left() + 48., q.center().y - 9., q.width() - 110., &place_name(&c.name), bold(14.), hue().text);
                d::text(f.ui, q.left() + 48., q.center().y + 9.5, q.width() - 110., &c.path.display().to_string(), font(12.), hue().sub);
                if d::tool(f.ui, pos2(q.right() - 26., q.center().y), ic::CLOSE, tr("Tirar esta pasta da busca"), false, true) {
                    off = Some(i)
                }
                f.y += 58.
            }
            if let Some(i) = off {
                self.choices[i].on = false
            }
            if !self.choices.iter().any(|c| c.on) {
                f.note(tr("Nenhuma pasta escolhida."))
            }
        }
        let mut px = f.x;
        let labels = [if self.choosing { tr("Mostrar só as escolhidas") } else { tr("Escolher pastas") }, tr("Outra pasta"), tr("PC inteiro")];
        for (i, s) in labels.into_iter().enumerate() {
            let pw = d::pill_w(f.ui, s);
            if d::pill(f.ui, r(px, f.y + 4., pw, 36.), s, false) {
                match i {
                    0 => self.choosing = !self.choosing,
                    1 => self.pick_folder(),
                    _ => self.whole_pc(),
                }
            }
            px += pw + 8.
        }
        // A lista na tela só vale depois de procurar.
        let chosen: HashSet<&PathBuf> = self.choices.iter().filter(|c| c.on).map(|c| &c.path).collect();
        let pending = chosen != self.prefs.folders.iter().collect();
        let s = if self.scan.is_some() {
            tr("Parar busca")
        } else if pending {
            tr("Aplicar e procurar")
        } else {
            tr("Procurar agora")
        };
        let pw = d::pill_w(f.ui, s);
        let right = f.x + f.w - pw;
        if right < px {
            f.y += 44.
        }
        if d::pill(f.ui, r(right, f.y + 4., pw, 36.), s, pending || self.scan.is_none()) {
            if let Some(s) = &self.scan { s.progress.cancel.store(true, Relaxed) } else { self.apply_folders(f.ui.ctx()) }
        }
        f.y += 62.;
        f.head(tr("O que aparece"));
        if f.switch(tr("Ocultar músicas explícitas"), tr("Esconde e pula as que o YouTube Music marca como explícitas. Os clipes de lá quase nunca vêm marcados, e os arquivos do PC não entram."), self.prefs.clean) {
            self.prefs.clean = !self.prefs.clean;
            self.web.set_clean(self.prefs.clean);
            self.dirty = true
        }
        if f.switch(tr("Fotos dos artistas"), tr("Envia o nome dos artistas do seu PC ao YouTube Music, sem a sua conta, para achar a foto de cada um."), self.prefs.faces) {
            self.prefs.faces = !self.prefs.faces;
            self.dirty = true
        }
        if f.switch(tr("Buscar capas na internet"), tr("Só para as que faltam. Envia artista e álbum (ou título) ao MusicBrainz."), self.prefs.online_covers) {
            self.prefs.online_covers = !self.prefs.online_covers;
            self.covers.online.store(self.prefs.online_covers, Relaxed);
            self.covers.retry();
            self.dirty = true
        }
    }

    fn set_saves(&mut self, f: &mut Form) {
        let t = self.tools.clone().unwrap_or_default();
        if t.ytdlp.is_none() {
            let (q, end) = f.row(tr("Falta o yt-dlp"), tr("É o programa que baixa. O botão abre uma janela do Windows com o instalador oficial da Microsoft (winget)."), 200., 0.);
            let y = (q.top() + end) / 2. - 17.;
            if d::pill(f.ui, r(q.right() - 210., y, 88., 34.), tr("Instalar"), true) {
                lume::download::install()
            }
            if d::pill(f.ui, r(q.right() - 114., y, 96., 34.), tr("Já instalei"), false) {
                self.tools = None;
                self.look_tools();
                let ok = self.tools.as_ref().is_some_and(|t| t.ytdlp.is_some());
                self.say(f.ui.ctx(), if ok { tr("yt-dlp encontrado") } else { tr("Ainda não achei o yt-dlp") })
            }
        } else {
            let sub = if t.ffmpeg.is_some() { tr("yt-dlp e ffmpeg encontrados neste PC.") } else { tr("yt-dlp encontrado. Sem o ffmpeg, a música vem em M4A, sem capa.") };
            f.row(tr("Pronto para baixar"), sub, 0., 0.);
        }
        let to = self.saves();
        if f.button(tr("Pasta"), &to.display().to_string(), tr("Mudar"), false)
            && let Some(p) = rfd::FileDialog::new().set_title(tr("Onde guardar as músicas baixadas")).set_directory(&to).pick_folder()
        {
            self.prefs.saves = p;
            self.dirty = true
        }
        let sub = if t.ffmpeg.is_none() {
            tr("O MP3 precisa do ffmpeg.")
        } else if self.prefs.save_kind == 1 {
            tr("Toca em qualquer aparelho. É convertido, e perde um pouco.")
        } else {
            tr("O som como o YouTube entrega, sem converter de novo.")
        };
        if let Some(i) = f.choice(tr("Formato"), sub, &["M4A", "MP3"], self.prefs.save_kind as usize) {
            self.prefs.save_kind = i as u8;
            self.dirty = true
        }
        f.note(tr("Clique com o botão direito numa música do YouTube e escolha Baixar. O yt-dlp abre numa janela à vista, fora do Lume e sem usar a sua conta. O YouTube não permite baixar por fora do aplicativo dele e às vezes recusa; baixe só o que você tem direito de guardar."))
    }

    fn set_mini(&mut self, f: &mut Form) {
        if let Some(i) = f.choice(tr("Formato"), if self.prefs.mini == 1 { tr("Uma faixa baixa, para deixar num canto.") } else { tr("Com a capa maior e a barra da música.") }, &[tr("Cartão"), tr("Fininho")], self.prefs.mini as usize) {
            self.prefs.mini = i as u8;
            self.dirty = true
        }
        if f.switch(tr("Sempre por cima"), tr("Fica na frente das outras janelas."), self.prefs.mini_top) {
            self.prefs.mini_top = !self.prefs.mini_top;
            self.dirty = true
        }
        if f.button(tr("Abrir o mini player"), tr("Arraste pelo fundo, role o mouse para o volume e clique duas vezes para voltar."), tr("Abrir"), true) {
            self.compact(f.ui.ctx())
        }
    }

    fn set_keys(&mut self, f: &mut Form) {
        f.note(tr("Clique numa combinação e aperte a nova. Esc desiste."));
        for (id, name, _) in keys::ACTIONS {
            let q = r(f.x, f.y, f.w, 48.);
            d::fill(f.ui, q, 12, plate());
            d::text(f.ui, q.left() + 18., q.center().y, q.width() - 220., tr(name), font(14.5), hue().text);
            let waiting = self.capture == Some(id);
            let s = if waiting { tr("Aperte as teclas…").to_owned() } else { keys::label(&self.binding(id)) };
            let pw = d::pill_w(f.ui, &s).max(92.);
            if d::pill(f.ui, r(q.right() - pw - 12., q.center().y - 16., pw, 32.), &s, waiting) {
                self.capture = if waiting { None } else { Some(id) }
            }
            if self.prefs.keys.contains_key(id) && !waiting && d::tool(f.ui, pos2(q.right() - pw - 36., q.center().y), ic::REFRESH, tr("Voltar ao de fábrica"), false, true) {
                let mut keys = self.prefs.keys.clone();
                keys.remove(id);
                // Outra ação pode estar usando a combinação de fábrica.
                match self.owner(&keys::factory(id), id) {
                    Some(o) => self.say(f.ui.ctx(), trf("Essas teclas estão com “{}”", &[&o])),
                    None => {
                        self.prefs.keys = keys;
                        self.dirty = true
                    }
                }
            }
            f.y += 54.
        }
        if !self.prefs.keys.is_empty() && d::pill(f.ui, r(f.x, f.y + 8., 200., 36.), tr("Restaurar todos"), false) {
            self.prefs.keys.clear();
            self.dirty = true
        }
        f.y += 60.
    }

    fn set_discord(&mut self, f: &mut Form) {
        if f.switch(tr("Mostrar no perfil do Discord"), tr("Quem vê o seu perfil vê a música que está tocando. Precisa do Discord aberto neste PC."), self.prefs.discord) {
            self.prefs.discord = !self.prefs.discord;
            self.dirty = true
        }
        if !self.prefs.discord {
            return;
        }
        f.note(match self.discord.state() {
            discord::State::Closed => tr("O Discord não está aberto neste PC."),
            discord::State::Refused => tr("O Discord recusou a conexão."),
            discord::State::On => tr("Conectado."),
            discord::State::Off => tr("Aparece quando uma música tocar."),
        })
    }
    fn set_extra(&mut self, f: &mut Form) {
        if f.switch(tr("Continuar tocando ao fechar"), tr("O Lume fica perto do relógio. Para encerrar, escolha Sair no menu do ícone."), self.prefs.tray) {
            self.prefs.tray = !self.prefs.tray;
            self.dirty = true
        }
        if f.switch(tr("Abrir com o Windows"), tr("Só para o seu usuário, ao entrar no Windows."), self.prefs.startup) {
            if system::startup(!self.prefs.startup, self.mute) {
                self.prefs.startup = !self.prefs.startup;
                self.save()
            } else {
                self.say(f.ui.ctx(), tr("Não foi possível atualizar o início com o Windows"))
            }
        }
        if f.switch(tr("Controlar outros players"), tr("Lê pelo Windows o que toca no Spotify e em outros players. Não pede login."), self.prefs.other_players) {
            self.prefs.other_players = !self.prefs.other_players;
            self.leave_remote(false);
            self.dirty = true
        }
        if self.prefs.other_players && f.button(tr("Outros players"), tr("Ver e controlar o que está tocando fora do Lume."), tr("Ver"), false) {
            self.go(Page::Players)
        }
        if f.button(tr("Dados do Lume"), tr("Biblioteca, ajustes e capas guardadas neste PC."), tr("Abrir pasta"), false) {
            system::open(&self.dir.to_string_lossy())
        }
        let s = &self.reset;
        let sure = s.is_some_and(|t| t.elapsed() < Duration::from_secs(5));
        if sure {
            f.ui.ctx().request_repaint_after(Duration::from_secs(1))
        }
        if f.button(tr("Voltar aos ajustes de fábrica"), tr("Tema, som, atalhos e o resto destas telas. Músicas, pastas, curtidas e conta ficam como estão."), if sure { tr("Confirmar") } else { tr("Restaurar") }, sure) {
            if sure {
                self.reset = None;
                if self.prefs.startup && !system::startup(false, self.mute) {
                    self.say(f.ui.ctx(), tr("Não foi possível atualizar o início com o Windows"));
                    return;
                }
                self.factory();
                self.say(f.ui.ctx(), tr("Ajustes de fábrica de volta"))
            } else {
                self.reset = Some(Instant::now())
            }
        }
    }
    /// Volta os ajustes, sem tocar no que é da pessoa.
    fn factory(&mut self) {
        let old = std::mem::take(&mut self.prefs);
        self.prefs = Prefs { welcomed: old.welcomed, folders: old.folders, volume: old.volume, likes: old.likes, recent: old.recent, decided: old.decided, tube: old.tube, saves: old.saves, looks: old.looks, ..Prefs::default() };
        self.apply();
        self.dirty = true
    }
    /// Entrega as preferências a quem depende delas.
    pub(super) fn apply(&mut self) {
        let p = &self.prefs;
        self.engine.send(Cmd::Normalize(p.normalize));
        self.analyze();
        self.engine.send(Cmd::Volume(p.volume));
        self.engine.send(Cmd::Shuffle(p.shuffle));
        self.engine.send(Cmd::Repeat(p.repeat));
        self.engine.send(Cmd::Fade(p.fade as f32));
        self.engine.send(Cmd::Output(p.device.clone(), p.original_rate));
        self.covers.online.store(p.online_covers, Relaxed);
        self.web.on = p.tube;
        self.web.quality = p.quality;
        self.web.set_best(p.best_sound);
        self.web.captions = p.captions;
        self.web.keep = p.keep_clip;
        self.web.fade = p.fade as f32;
        self.web.set_volume(p.volume);
        self.web.set_shuffle(p.shuffle);
        self.web.repeat = p.repeat;
        self.web.set_clean(p.clean);
        self.tune()
    }

    fn set_about(&mut self, f: &mut Form) {
        d::mark(f.ui, pos2(f.x + 6., f.y + 34.), 40., hue().ember);
        d::text(f.ui, f.x + 64., f.y + 24., f.w, "Lume", title(26.), hue().text);
        d::text(f.ui, f.x + 64., f.y + 50., f.w, &trf("Versão {}", &[&(env!("CARGO_PKG_VERSION"))]), font(13.5), hue().sub);
        f.y += 88.;
        if f.switch(tr("Avisar sobre novas versões"), tr("Consulta as versões do GitHub, inclusive betas, uma vez a cada 24 horas. Não baixa nem instala."), self.prefs.updates) {
            self.prefs.updates = !self.prefs.updates;
            self.dirty = true
        }
        if f.button(tr("Versões do Lume"), tr("O botão usa o resultado do dia se já houve uma consulta."), if self.updates.busy() { tr("Verificando…") } else { tr("Verificar agora") }, false) && !self.updates.busy() {
            self.updates.request();
            f.ui.ctx().request_repaint()
        }
        if let Some(v) = self.updates.newer()
            && f.button(&trf("Versão {}", &[&v]), "", tr("Abrir no GitHub"), true)
        {
            system::open(lume::updates::PAGE)
        }
        f.head(tr("O que sai do seu PC"));
        for (on, name, sub) in [
            (self.prefs.tube, "YouTube Music", tr("Suas buscas e o que você toca de lá, como no site.")),
            (self.prefs.timed_lyrics, tr("Letras (LRCLIB)"), tr("Artista, título e duração.")),
            (self.prefs.online_covers, tr("Capas (MusicBrainz)"), tr("Artista e álbum, só do que falta.")),
            (self.prefs.faces, tr("Fotos dos artistas (YouTube Music)"), tr("O nome dos artistas do seu PC.")),
            (self.prefs.updates, "GitHub", tr("Consulta de versões, sem dados da biblioteca.")),
            (self.prefs.discord, "Discord", tr("A música que está tocando, no seu perfil.")),
        ] {
            let (q, end) = f.row(name, sub, 90., 0.);
            d::centered(f.ui, q.right() - 52., (q.top() + end) / 2., 90., if on { tr("Ligado") } else { tr("Desligado") }, bold(13.), if on { hue().ember } else { hue().sub })
        }
        f.note(tr("Não há anúncio do Lume, conta do Lume nem coleta de uso. Seus arquivos de música nunca são enviados."))
    }
}
