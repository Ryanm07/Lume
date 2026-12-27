//! Telas do YouTube Music, desenhadas pelo Lume.
use super::*;
use lume::web::{EXPLORE, Item, Key, Kind, LIKED, Link, Play, Section, Sheet, Status};

/// Texto digitado há pouco ainda pode mudar: espera antes de pedir.
const PAUSE: Duration = Duration::from_millis(350);
pub const FILTERS: [(&str, &str); 7] = [("", mark("Tudo")), ("songs", mark("Músicas")), ("videos", mark("Clipes")), ("albums", mark("Álbuns")), ("artists", mark("Artistas")), ("playlists", mark("Playlists")), ("pc", mark("No PC"))];
const SHELVES: [(&str, &str); 5] = [("FEmusic_liked_playlists", mark("Playlists")), (LIKED, mark("Curtidas")), ("FEmusic_liked_videos", mark("Músicas")), ("FEmusic_liked_albums", mark("Álbuns")), ("FEmusic_library_corpus_track_artists", mark("Artistas"))];

fn songs_only(s: &Section) -> bool {
    s.items.iter().all(|i| i.kind == Kind::Song)
}
fn kind_name(i: &Item) -> &'static str {
    match i.kind {
        Kind::Song if i.clip => tr("Clipe"),
        Kind::Song => tr("Música"),
        Kind::Album => tr("Álbum"),
        Kind::Artist => tr("Artista"),
        Kind::Playlist => tr("Playlist"),
    }
}

impl App {
    /// Toca uma música, álbum, artista ou playlist do YouTube Music.
    pub(super) fn play_tube(&mut self, call: &Play, shown: &Item) {
        self.take_over();
        self.web.play(call, shown)
    }
    /// Toca as músicas de uma página, a partir de uma delas ou misturadas.
    fn play_page(&mut self, key: &Key, video: &str, mixed: bool) {
        self.take_over();
        self.web.play_page(key, video, mixed);
        if mixed && !self.prefs.shuffle {
            self.prefs.shuffle = true;
            self.dirty = true;
            self.engine.send(Cmd::Shuffle(true))
        }
    }
    fn take_over(&mut self) {
        self.leave_remote(false);
        self.engine.send(Cmd::Pause);
        self.tube = true
    }
    pub(super) fn thumb(&mut self, url: &str) -> Option<(TextureId, Vec2)> {
        self.covers.url(url, false).map(|c| (c.tex.id(), c.tex.size_vec2()))
    }
    fn open_link(&mut self, l: &Link) {
        self.go(Page::Sheet(l.clone()))
    }

    /// Linha de música do YouTube Music, igual à das músicas do PC.
    pub(super) fn tube_row(&mut self, ui: &mut Ui, q: Rect, it: &Item, n: usize, numbered: bool, salt: &str) {
        if !ui.is_rect_visible(q) {
            return;
        }
        let playing = self.tube && !it.video.is_empty() && self.web.song.video == it.video;
        let a = ui.interact(q, ui.scope_id().with(("tube", salt, n)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        a.widget_info(|| WidgetInfo::labeled(Role::Button, !it.off, trf("Tocar {}, {}", &[&it.title, &it.artist])));
        let over = a.hovered() || a.has_focus() || a.context_menu_opened();
        let k = ui.ctx().animate_bool_with_time(a.id, over, 0.1);
        if a.has_focus() {
            d::edge(ui, q.shrink(1.), 9, Stroke::new(1.5, hue().ember));
        }
        if look().rows != Rows::Cozy {
            let art = if look().rows == Rows::Tight { None } else { self.thumb(&it.thumb) };
            let mut sub = if it.off { tr("Indisponível").to_owned() } else { it.artist.clone() };
            for (on, s) in [(it.clip && !it.off, tr("Clipe")), (it.explicit, "E")] {
                if on {
                    sub = if sub.is_empty() { s.into() } else { format!("{sub}  ·  {s}") }
                }
            }
            let live = self.web.song.playing && !self.web.loading();
            shelf::slip(ui, q, &shelf::Slip { number: n + 1, art, own: &it.title, name: &it.title, sub: &sub, album: if numbered { "" } else { &it.album }, secs: it.secs, on: playing, live, over, k, off: it.off, keep: 60. })
        } else {
            d::fill(ui, q.shrink2(vec2(0., 1.)), 9, hue().veil(if playing { 17. } else { 12. * k }));
            let art = r(q.left() + 8., q.center().y - 21., 42., 42.);
            if numbered {
                if !over && !playing {
                    d::centered(ui, art.center().x, q.center().y, 40., &(n + 1).to_string(), font(14.), hue().sub)
                }
            } else {
                let t = self.thumb(&it.thumb);
                d::art(ui, art, t, 6, &it.title)
            }
            if over || playing {
                if !numbered {
                    d::fill(ui, art, 6, Color32::from_black_alpha(140))
                }
                let on = self.web.song.playing;
                if playing && !over {
                    d::bars(ui, art.center(), ui.input(|i| i.time), on && !self.web.loading(), if numbered { hue().ember } else { hue().spark })
                } else {
                    d::icon(ui, art.center(), if playing && on { ic::PAUSE } else { ic::PLAY }, 15., if numbered { hue().text } else { LIGHT })
                }
            }
            let x = q.left() + 64.;
            let album_w = if q.width() > 760. && !numbered { q.width() * 0.3 } else { 0. };
            let tw = q.width() - 64. - album_w - 76.;
            let c = if it.off {
                hue().sub
            } else if playing {
                hue().ember
            } else {
                hue().text
            };
            let sub = match (it.off, it.clip) {
                (true, _) => tr("Indisponível").to_owned(),
                (_, true) if !it.artist.is_empty() => trf("{}  ·  Clipe", &[&it.artist]),
                _ => it.artist.clone(),
            };
            d::text(ui, x, q.center().y - if sub.is_empty() { 0.5 } else { 9.5 }, tw, &it.title, bold(14.5), c);
            let e = if it.explicit { 20. } else { 0. };
            if it.explicit {
                let b = r(x, q.center().y + 4., 14., 14.);
                d::fill(ui, b, 3, hue().sub);
                d::centered(ui, b.center().x, b.center().y - 0.5, 14., "E", bold(9.5), hue().bg)
            }
            d::text(ui, x + e, q.center().y + 10.5, tw - e, &sub, font(13.), hue().sub);
            if album_w > 0. {
                d::text(ui, x + tw + 14., q.center().y, album_w - 30., &it.album, font(13.), hue().sub);
            }
            if it.secs > 0. {
                d::text(ui, q.right() - 56., q.center().y, 50., &d::time(it.secs), font(13.), hue().sub);
            }
        }
        if a.clicked() && !it.off {
            if playing {
                self.toggle()
            } else if let Some(k) = self.source.clone() {
                self.play_page(&k, &it.video, false)
            } else if let Some(p) = &it.play {
                self.play_tube(p, it)
            }
        }
        self.tube_menu(&a, it)
    }
    pub(super) fn tube_menu(&mut self, a: &Response, it: &Item) {
        a.context_menu(|ui| {
            ui.set_min_width(210.);
            if !it.video.is_empty() && !it.off {
                if self.tube {
                    for (next, s, done) in [(true, tr("Tocar a seguir"), tr("Vai tocar a seguir")), (false, tr("Colocar no fim da fila"), tr("Adicionada à fila"))] {
                        if ui.button(s).clicked() {
                            self.web.add(it, next);
                            self.say(ui.ctx(), done)
                        }
                    }
                } else if let Some(p) = &it.play
                    && ui.button(tr("Tocar")).clicked()
                {
                    self.play_tube(p, it)
                }
            }
            if !it.video.is_empty() && !it.off && ui.button(tr("Baixar")).clicked() {
                self.download(ui.ctx(), it)
            }
            for (l, s) in [(&it.browse, tr("Abrir")), (&it.by, tr("Ir para o artista")), (&it.on, tr("Ir para o álbum"))] {
                if let Some(l) = l
                    && ui.button(s).clicked()
                {
                    self.open_link(l)
                }
            }
        });
    }
    /// Cartão de álbum, artista, playlist ou música.
    pub(super) fn tube_card(&mut self, ui: &mut Ui, q: Rect, it: &Item, n: usize, salt: &str) {
        if !ui.is_rect_visible(q) {
            return;
        }
        let side = q.width() - 20.;
        let a = d::hit(ui, q, &trf("Abrir {}", &[&it.title]), (n, salt));
        let k = d::hover(ui, &a);
        let art = r(q.left() + 10., q.top() + 10., side, side);
        let pic = shelf::lift(ui, q, art, k);
        let round = if it.kind == Kind::Artist { (side / 2.).min(255.) as u8 } else { 10 };
        d::shadow(ui, pic, round, 5, 16, hue().shade(90));
        let t = self.thumb(&it.thumb);
        d::art(ui, pic, t, round, &it.title);
        let sub = if it.kind == Kind::Song { if it.artist.is_empty() { &it.sub } else { &it.artist } } else { &it.sub };
        if it.kind == Kind::Artist {
            d::centered(ui, art.center().x, art.bottom() + 19., side, &it.title, bold(14.5), hue().text);
            d::centered(ui, art.center().x, art.bottom() + 39., side, if sub.is_empty() { tr("Artista") } else { sub }, font(13.), hue().sub);
        } else {
            d::text(ui, art.left(), art.bottom() + 19., side, &it.title, bold(14.5), hue().text);
            d::text(ui, art.left(), art.bottom() + 39., side, sub, font(13.), hue().sub);
        }
        let p = art.right_bottom() - vec2(28., 28.);
        if let Some(call) = &it.play
            && (k > 0.05 || ui.rect_contains_pointer(q))
            && d::play_button(ui, p, 20., false, true)
        {
            self.play_tube(call, it)
        } else {
            self.tube_click(&a, it)
        }
        self.tube_menu(&a, it)
    }
    /// Clique em algo do YouTube Music: abre a página dele ou toca.
    pub(super) fn tube_click(&mut self, a: &Response, it: &Item) {
        if a.clicked() {
            match (&it.browse, &it.play) {
                (Some(l), _) if it.kind != Kind::Song => self.open_link(l),
                (_, Some(call)) => self.play_tube(call, it),
                _ => {}
            }
        }
    }
    /// Desenha as seções a partir de `y` e devolve onde terminou.
    #[allow(clippy::too_many_arguments)]
    fn sections(&mut self, ui: &mut Ui, x: f32, mut y: f32, w: f32, list: &[Section], salt: &str, numbered: bool) -> f32 {
        // Com o filtro de explícitas, elas nem aparecem.
        let hide = self.prefs.clean && list.iter().flat_map(|s| &s.items).any(|i| !self.web.fits(i));
        let kept: Vec<Section> = if hide { list.iter().map(|s| Section { items: s.items.iter().filter(|i| self.web.fits(i)).cloned().collect(), ..s.clone() }).collect() } else { vec![] };
        let list = if hide { &kept[..] } else { list };
        let columns = ((w + 6.) / 176.).floor().max(3.) as usize;
        for (at, s) in list.iter().enumerate() {
            let name = format!("{salt}{at}{}", s.title);
            let rows = songs_only(s);
            // Uma lista só é a página inteira; várias aparecem resumidas.
            let whole = list.len() == 1 || s.title.is_empty() || self.open.contains(&name);
            let (cols, few) = if rows {
                if s.title.is_empty() {
                    (shelf::columns(w), 6)
                } else if w <= 700. {
                    (1, 6)
                } else {
                    (2, 6)
                }
            } else {
                (columns, columns)
            };
            let n = if whole { s.items.len() } else { s.items.len().min(few) };
            // Lugar do "Ver mais", que muda de tamanho com o idioma e a letra do tema.
            let more = tr("Ver mais");
            let mut room = 0.;
            if !s.title.is_empty() {
                if n < s.items.len() || s.more.is_some() {
                    room = d::pill_w(ui, more) - 10.
                }
                d::text(ui, x, y + 14., w - room - 86., &s.title, title(20.), hue().text);
                if room > 0. {
                    let q = r(x + w - room, y, room, 30.);
                    if ui.is_rect_visible(q) {
                        let a = d::hit(ui, q, more, &name);
                        d::centered(ui, q.center().x, q.center().y, room, more, bold(13.5), if a.hovered() { hue().text } else { hue().sub });
                        if a.clicked() {
                            match &s.more {
                                Some(l) => self.open_link(l),
                                None => {
                                    self.open.insert(name.clone());
                                }
                            }
                        }
                    }
                }
                y += 38.
            }
            if !rows && let Some(end) = self.section_other(ui, x, y, w, if room > 0. { room + 6. } else { 0. }, &s.items, &name, whole) {
                y = end;
                continue;
            }
            let (cw, rh) = if rows { ((w + 8.) / cols as f32, shelf::row_h()) } else { ((w + 6.) / cols as f32, (w + 6.) / cols as f32 + 58.) };
            for (i, it) in s.items.iter().take(n).enumerate() {
                let (c, l) = ((i % cols) as f32, (i / cols) as f32);
                if rows { self.tube_row(ui, r(x - 8. + c * cw, y + l * rh, cw - if cols > 1 { 8. } else { 0. }, rh), it, i, numbered && s.title.is_empty(), &name) } else { self.tube_card(ui, r(x - 10. + c * cw, y + l * rh, cw - 4., rh - 6.), it, i, &name) }
            }
            y += n.div_ceil(cols) as f32 * rh + 22.
        }
        y
    }
    /// Aviso no lugar do conteúdo que não veio.
    fn trouble(&mut self, ui: &mut Ui, q: Rect, s: &Status) {
        let (head, body) = match s {
            Status::Loading => {
                d::bars(ui, q.center() - vec2(0., 20.), ui.input(|i| i.time), true, hue().ember);
                return;
            }
            Status::Offline => (tr("O YouTube Music não respondeu"), tr("Confira a internet e tente de novo. As músicas do PC continuam funcionando.").to_owned()),
            Status::Broken => (tr("O YouTube Music não abriu esta página"), tr("O site respondeu com erro. Tente de novo daqui a pouco; a busca e as músicas do PC continuam funcionando.").to_owned()),
            Status::Busy => (tr("O YouTube pediu uma pausa"), tr("Foram muitos pedidos seguidos desta internet. Espere um pouco e tente de novo; as músicas do PC continuam funcionando.").to_owned()),
            _ => (tr("O YouTube Music mudou alguma coisa"), tr("O site respondeu de um jeito que esta versão do Lume não conhece. Tente de novo; se continuar, é preciso atualizar o Lume.").to_owned()),
        };
        if self.empty(ui, q, head, &body, Some(tr("Tentar de novo"))) {
            self.web.retry()
        }
    }
    pub(super) fn scroll<R>(ui: &mut Ui, q: Rect, salt: impl std::hash::Hash + std::fmt::Debug, add: impl FnOnce(&mut Ui, Pos2) -> (f32, R)) -> (bool, R) {
        ui.scope_builder(UiBuilder::new().max_rect(q), |ui| {
            let out = ScrollArea::vertical().id_salt(salt).auto_shrink([false, false]).show(ui, |ui| {
                ui.spacing_mut().item_spacing = Vec2::ZERO;
                let start = ui.cursor().min;
                let (end, value) = add(ui, start);
                ui.allocate_space(vec2(q.width() - 14., end - start.y + 16.));
                value
            });
            let near = out.state.clamped_offset().y + out.inner_rect.height() + 900. > out.content_size.y;
            (near, out.inner)
        })
        .inner
    }

    // ---- busca

    /// O que foi digitado, depois de uma pausa curta.
    fn settled(&mut self, ctx: &Context, now: bool) -> String {
        let q = self.query.trim().to_owned();
        if self.typed.0 != q {
            self.typed = (q.clone(), Instant::now())
        }
        let wait = PAUSE.saturating_sub(self.typed.1.elapsed());
        if now || wait.is_zero() {
            self.asked = q
        } else {
            ctx.request_repaint_after(wait)
        }
        self.asked.clone()
    }
    /// Resultados do YouTube Music e do PC na mesma tela.
    pub(super) fn results(&mut self, ui: &mut Ui, x: f32, w: f32, b: f32, enter: bool) {
        let words: Vec<String> = plain(&self.query).split_whitespace().map(str::to_owned).collect();
        let local: Vec<usize> = self.lib.songs.iter().copied().filter(|i| self.lib.matches(*i, &words)).collect();
        let q = self.settled(ui.ctx(), enter);
        if !self.prefs.tube {
            self.filter = "pc"
        }
        if self.prefs.tube {
            let mut row: Vec<(&str, String)> = FILTERS.map(|(f, s)| (f, tr(s).to_owned())).into();
            let wide = |row: &[(&str, String)]| row.iter().map(|(_, s)| d::pill_w(ui, s)).sum::<f32>();
            // Em janela estreita as pílulas apertam, para a última não sair da tela em nenhum idioma.
            let room = w - 5. * (row.len() - 1) as f32;
            if !local.is_empty() {
                let short = row.clone();
                if let Some(pc) = row.last_mut() {
                    pc.1 = format!("{} ({})", pc.1, local.len())
                }
                if wide(&row) - room > 18. * row.len() as f32 {
                    row = short
                }
            }
            let cut = ((wide(&row) - room) / row.len() as f32).clamp(0., 22.);
            let gap = if cut > 0. { 5. } else { ((w - wide(&row)) / (row.len() - 1) as f32).min(8.) };
            let mut px = x;
            for (f, label) in row {
                let pw = d::pill_w(ui, &label) - cut;
                if d::pill(ui, r(px, 88., pw, 34.), &label, self.filter == f) {
                    self.filter = f
                }
                px += pw + gap
            }
        }
        let top = if self.prefs.tube { 136. } else { 92. };
        let area = r(x - 10., top, w + 26., b - top);
        if self.filter == "pc" {
            return self.local_results(ui, r(x, top, w, b - top), &local, &words);
        }
        if q.is_empty() {
            return self.trouble(ui, area, &Status::Loading);
        }
        let main = self.web.sheet(&Key::Search(q.clone(), self.filter));
        if !self.filter.is_empty() {
            let Status::Ready(s) = main else { return self.trouble(ui, area, &main) };
            if s.sections.is_empty() {
                self.empty(ui, area, tr("Nada com esse nome"), tr("Tente outro filtro ou outras palavras."), None);
                return;
            }
            let list = vec![Section { items: s.sections.iter().flat_map(|s| s.items.clone()).collect(), ..Default::default() }];
            let (near, _) = Self::scroll(ui, area, ("busca", &q, self.filter), |ui, p| (self.sections(ui, p.x + 10., p.y, w, &list, self.filter, false), ()));
            if near {
                self.web.more(&Key::Search(q, self.filter))
            }
            return;
        }
        // Tudo: o melhor resultado, as músicas e depois o resto por tipo.
        let songs = self.web.sheet(&Key::Search(q.clone(), "songs"));
        let Status::Ready(s) = main else {
            if local.is_empty() || !matches!(main, Status::Loading) {
                return self.trouble(ui, area, &main);
            }
            let few: Vec<usize> = local.iter().copied().take(5).collect();
            d::text(ui, x, top + 14., w, tr("No seu PC"), title(20.), hue().text);
            let rh = shelf::row_h();
            for n in 0..few.len() {
                self.row(ui, r(x - 8., top + 38. + n as f32 * rh, w + 8., rh), &few, n, false)
            }
            return self.trouble(ui, r(x, top + 40. + few.len() as f32 * rh, w, 140.), &main);
        };
        let all: Vec<&Item> = s.sections.iter().flat_map(|s| &s.items).collect();
        let of = |f: &dyn Fn(&Item) -> bool| all.iter().filter(|i| !i.top && f(i)).map(|i| (*i).clone()).collect::<Vec<_>>();
        let mut found = match &songs {
            Status::Ready(s) => s.sections.iter().flat_map(|s| s.items.clone()).collect(),
            _ => vec![],
        };
        let top = all.first().filter(|i| i.top).copied();
        let best = lume::tube::best(&q, top, &found).filter(|i| !self.prefs.clean || self.web.fits(i));
        if let Some(n) = best.as_ref().and_then(|b| found.iter().position(|i| i.kind == Kind::Song && i.video == b.video)) {
            // A que o Lume sugere no alto também abre a lista.
            found[..=n].rotate_right(1)
        }
        if found.is_empty() {
            found = of(&|i| i.kind == Kind::Song && !i.clip)
        }
        let list: Vec<(&'static str, Section)> = [
            ("songs", tr("Músicas"), found),
            ("artists", tr("Artistas"), of(&|i| i.kind == Kind::Artist)),
            ("albums", tr("Álbuns"), of(&|i| i.kind == Kind::Album)),
            ("playlists", tr("Playlists"), of(&|i| i.kind == Kind::Playlist)),
            ("videos", tr("Clipes"), of(&|i| i.kind == Kind::Song && i.clip)),
        ]
        .into_iter()
        .filter(|x| !x.2.is_empty())
        .map(|(f, t, items)| (f, Section { title: t.into(), items, more: None }))
        .collect();
        if list.is_empty() && best.is_none() && local.is_empty() {
            self.empty(ui, area, tr("Nada com esse nome"), tr("Tente parte do título, do artista ou do álbum."), None);
            return;
        }
        Self::scroll(ui, area, ("busca", &q), |ui, p| {
            let (left, mut y) = (p.x + 10., p.y);
            if let Some(it) = &best {
                self.best(ui, r(left, y + 2., w, 116.), it);
                y += 138.
            }
            if !local.is_empty() {
                d::text(ui, left, y + 14., w, tr("No seu PC"), title(20.), hue().text);
                y += 38.;
                let cols = if w > 700. { 2 } else { 1 };
                let (cw, rh) = ((w + 8.) / cols as f32, shelf::row_h());
                let few: Vec<usize> = local.iter().copied().take(4).collect();
                for n in 0..few.len() {
                    self.row(ui, r(left - 8. + (n % cols) as f32 * cw, y + (n / cols) as f32 * rh, cw - 8., rh), &few, n, false)
                }
                y += few.len().div_ceil(cols) as f32 * rh + 22.
            }
            for (f, s) in &list {
                let start = y;
                y = self.sections(ui, left, y, w, &[s.clone(), Section::default()], f, false) - 22.;
                // "Ver mais" da busca abre o filtro, que traz a lista completa.
                if self.open.remove(&format!("{f}0{}", s.title)) {
                    self.filter = f
                }
                debug_assert!(y > start)
            }
            (y, ())
        });
    }
    fn best(&mut self, ui: &mut Ui, q: Rect, it: &Item) {
        if !ui.is_rect_visible(q) {
            return;
        }
        let a = d::hit(ui, q, &trf("Abrir {}", &[&it.title]), "melhor");
        d::card(ui, q, 16, d::mix(hue().card, hue().over(hue().card, 0.075), d::hover(ui, &a)));
        let art = r(q.left() + 14., q.top() + 14., 88., 88.);
        let t = self.thumb(&it.thumb);
        d::art(ui, art, t, if it.kind == Kind::Artist { 44 } else { 10 }, &it.title);
        let tw = q.width() - 290.;
        d::text(ui, art.right() + 20., q.top() + 38., tw, &it.title, title(24.), hue().text);
        let sub = if it.sub.is_empty() { kind_name(it).to_owned() } else { format!("{}  ·  {}", kind_name(it), it.sub) };
        d::text(ui, art.right() + 20., q.top() + 70., tw, &sub, font(14.), hue().sub);
        if let Some(call) = &it.play
            && d::pill(ui, r(q.right() - 134., q.center().y - 20., 110., 40.), tr("Tocar"), true)
        {
            self.play_tube(call, it)
        } else if a.clicked() {
            match (&it.browse, &it.play) {
                (Some(l), _) => self.open_link(l),
                (_, Some(call)) => self.play_tube(call, it),
                _ => {}
            }
        }
    }
    fn local_results(&mut self, ui: &mut Ui, q: Rect, ids: &[usize], words: &[String]) {
        if !ids.is_empty() {
            return self.list(ui, r(q.left() - 8., q.top(), q.width() + 16., q.height()), ids, false, "resultados");
        }
        let maybe = self.lib.maybe.iter().filter(|i| self.lib.matches(**i, words)).count();
        if maybe > 0 {
            let s = if maybe == 1 { tr("Mas tem 1 arquivo em Talvez com esse nome.").to_owned() } else { trf("Mas tem {} arquivos em Talvez com esse nome.", &[&maybe]) };
            if self.empty(ui, q, tr("Nada na biblioteca"), &s, Some(tr("Ver em Talvez"))) {
                self.review_ignored = false;
                self.go(Page::Review)
            }
        } else if self.prefs.tube {
            self.empty(ui, q, tr("Nada no PC com esse nome"), tr("Os outros filtros buscam no YouTube Music."), None);
        } else if self.empty(ui, q, tr("Nada no PC com esse nome"), tr("Conecte o YouTube Music para buscar lá também, daqui mesmo."), Some(tr("Conectar YouTube Music"))) {
            self.go(Page::Music)
        }
    }

    // ---- páginas

    /// Seções do início do YouTube Music, dentro do Início do Lume.
    pub(super) fn for_you(&mut self, ui: &mut Ui, x: f32, y: f32, w: f32) -> f32 {
        if !self.prefs.tube {
            let q = r(x, y, w, 76.);
            d::card(ui, q, 14, hue().card);
            d::icon(ui, pos2(q.left() + 34., q.center().y), ic::STREAM, 20., hue().ember);
            d::text(ui, q.left() + 66., q.center().y - 10., w - 250., tr("Traga o YouTube Music para cá"), bold(15.), hue().text);
            d::text(ui, q.left() + 66., q.center().y + 12., w - 250., tr("Busca, playlists e curtidas junto com as músicas do PC."), font(13.), hue().sub);
            if d::pill(ui, r(q.right() - 126., q.center().y - 18., 110., 36.), tr("Conectar"), true) {
                self.go(Page::Music)
            }
            return y + 100.;
        }
        match self.web.peek(&Key::page(EXPLORE)) {
            Status::Ready(s) => self.sections(ui, x, y, w, &s.sections.iter().take(3).cloned().collect::<Vec<_>>(), "inicio", false),
            Status::Loading => {
                self.trouble(ui, r(x, y, w, 90.), &Status::Loading);
                y + 100.
            }
            _ => {
                let q = r(x, y, w, 52.);
                d::card(ui, q, 14, hue().card);
                d::text(ui, q.left() + 20., q.center().y, w - 190., tr("O YouTube Music não respondeu."), font(14.), hue().sub);
                if d::pill(ui, r(q.right() - 152., q.center().y - 17., 140., 34.), tr("Tentar de novo"), false) {
                    self.web.retry()
                }
                y + 74.
            }
        }
    }
    /// Sua parte do YouTube Music: playlists, curtidas, músicas, álbuns e artistas.
    pub(super) fn music(&mut self, ui: &mut Ui, x: f32, w: f32, b: f32) {
        if !self.prefs.tube {
            return self.connect(ui, x, w, b);
        }
        self.header(ui, x, w, "YouTube Music", "");
        if self.web.logged() {
            ui.scope_builder(UiBuilder::new().max_rect(r(x + w - 392., 31., 100., 36.)).layout(Layout::right_to_left(Align::Center)), |ui| {
                ui.menu_button(RichText::new(tr("Conta  ⏷")).font(font(14.)), |ui| {
                    ui.set_min_width(180.);
                    if ui.button(tr("Trocar de conta")).clicked() {
                        self.leave_account(ui.ctx(), true)
                    }
                    if ui.button(tr("Sair da conta")).clicked() {
                        self.leave_account(ui.ctx(), false)
                    }
                })
            });
        }
        if self.search_box(ui, r(x + w - 280., 30., 280., 38.), tr("Buscar no YouTube Music")) || !self.query.trim().is_empty() {
            // A busca é uma só, no Início.
            self.filter = "";
            self.go(Page::Home);
            return;
        }
        let logged = self.web.logged();
        let tabs: Vec<(&str, &str)> = if logged { std::iter::once((EXPLORE, tr("Para você"))).chain(SHELVES).collect() } else { vec![(EXPLORE, tr("Para você"))] };
        if !tabs.iter().any(|t| t.0 == self.shelf) {
            self.shelf = EXPLORE
        }
        let mut px = x;
        for (id, s) in tabs {
            let s = tr(s);
            let pw = d::pill_w(ui, s);
            if d::pill(ui, r(px, 88., pw, 34.), s, self.shelf == id) {
                self.shelf = id
            }
            px += pw + 8.
        }
        if !logged {
            if d::pill(ui, r(x + w - 140., 88., 140., 34.), tr("Entrar na conta"), false) {
                self.sign_in()
            }
        } else if self.web.syncing() {
            d::bars(ui, pos2(x + w - 20., 105.), ui.input(|i| i.time), true, hue().ember)
        } else if d::tool(ui, pos2(x + w - 20., 105.), ic::REFRESH, tr("Atualizar com a sua conta"), false, true) {
            self.web.reload(&Key::page(self.shelf));
        }
        self.sheet_list(ui, r(x, 136., w, b - 136.), &Key::page(self.shelf))
    }
    /// Página simples: só as seções, com continuação automática.
    fn sheet_list(&mut self, ui: &mut Ui, q: Rect, key: &Key) {
        let s = self.web.sheet(key);
        let Status::Ready(s) = s else { return self.trouble(ui, q, &s) };
        if self.shelf==LIKED || self.shelf=="FEmusic_liked_videos" {self.atlas.opened(&s);}
        if s.sections.is_empty() {
            self.empty(ui, q, tr("Nada por aqui ainda"), tr("O que você salvar no YouTube Music aparece nesta página."), None);
            return;
        }
        // Uma lista só de músicas toca inteira a partir da escolhida.
        self.source = (s.sections.len() == 1 && songs_only(&s.sections[0])).then(|| key.clone());
        let (near, _) = Self::scroll(ui, q.expand2(vec2(10., 0.)).with_max_x(q.right() + 16.), key, |ui, p| (self.sections(ui, p.x + 10., p.y, q.width(), &s.sections, "pagina", false), ()));
        self.source = None;
        if near {
            self.web.more(key)
        }
    }
    /// Álbum, artista ou playlist.
    pub(super) fn sheet_page(&mut self, ui: &mut Ui, x: f32, w: f32, b: f32, link: &Link) {
        let key = Key::Browse(link.clone());
        let status = self.web.sheet(&key);
        let ready = if let Status::Ready(s) = &status { s.clone() } else { Arc::new(Sheet::default()) };
        if link.id.starts_with("VL") || link.id.starts_with("MPREb") {
            self.atlas.opened(&ready);
        }
        let cover = self.covers.url(&ready.thumb, true).or_else(|| self.covers.url(&ready.thumb, false));
        if let Some(c) = &cover {
            d::glow(ui, self.across(440.), c.tint, 0.5)
        }
        if d::tool(ui, pos2(x + 8., 36.), ic::BACK, tr("Voltar"), false, true) {
            return self.go_back();
        }
        if !matches!(status, Status::Ready(_)) {
            return self.trouble(ui, r(x, 80., w, b - 80.), &status);
        }
        // Álbum ou playlist: a primeira seção são as faixas.
        let tracks = (link.id.starts_with("VL") || link.id.starts_with("MPREb")) && ready.sections.first().is_some_and(songs_only);
        let artist = link.id.starts_with("UC") || link.id.starts_with("MPLA");
        let (near, _) = Self::scroll(ui, r(x - 10., 62., w + 26., b - 62.), link, |ui, p| {
            let (left, mut y) = (p.x + 10., p.y);
            if !ready.title.is_empty() {
                let art = r(left, y + 4., 190., 190.);
                let round = if artist { 95 } else { 12 };
                d::shadow(ui, art, round, 10, 34, hue().shade(130));
                d::art(ui, art, cover.map(|c| (c.tex.id(), c.tex.size_vec2())), round, &ready.title);
                let tx = art.right() + 28.;
                let tw = left + w - tx;
                d::text(ui, tx, y + 60., tw, &ready.title, title(if ready.title.chars().count() > 30 { 25. } else { 32. }), hue().text);
                d::text(ui, tx, y + 98., tw, &ready.sub, font(14.), hue().sub);
                let shown = Item { title: ready.title.clone(), thumb: ready.thumb.clone(), ..Default::default() };
                let mut bx = tx;
                for (call, s, main) in [(&ready.play, tr("Tocar"), true), (&ready.shuffle, tr("Embaralhar"), false)] {
                    if tracks || call.is_some() {
                        if d::pill(ui, r(bx, y + 126., if main { 104. } else { 128. }, 38.), s, main) {
                            if tracks {
                                self.play_page(&key, "", !main)
                            } else if let Some(call) = call {
                                self.play_tube(call, &shown)
                            }
                        }
                        bx += 114.
                    }
                }
                y += 218.
            }
            // Num álbum a capa é a mesma: no lugar dela vai o número.
            let numbered = ready.sections.first().is_some_and(|s| s.items.iter().all(|i| i.thumb.is_empty()));
            self.source = tracks.then(|| key.clone());
            let (first, rest) = ready.sections.split_at(tracks as usize);
            if tracks {
                y = self.sections(ui, left, y, w, first, "folha", numbered);
                self.source = None
            }
            (self.sections(ui, left, y, w, rest, "resto", false), ())
        });
        if near {
            self.web.more(&key)
        }
    }

    // ---- conta

    fn connect(&mut self, ui: &mut Ui, x: f32, w: f32, b: f32) {
        self.header(ui, x, w, "YouTube Music", "");
        let q = r(x, 90., w, b - 90.);
        let c = q.center();
        let y = c.y - 170.;
        d::mark(ui, pos2(c.x - 26., y), 52., hue().ember);
        d::centered(ui, c.x, y + 58., w, tr("Suas músicas do YouTube Music, aqui no Lume"), title(22.), hue().text);
        let tw = w.min(500.);
        let left = c.x - tw / 2.;
        let mut ty = y + 86.;
        for (i, s) in [
            (ic::SEARCH, tr("Busca, playlists e curtidas aparecem na tela do Lume. A página do Google abre uma vez, só para você entrar.")),
            ("\u{e72e}", tr("O Lume não vê sua senha. O login fica guardado só neste PC e dá para apagar em Ajustes.")),
            (ic::HELP, tr("O Lume é um cliente não oficial. Mudanças no YouTube Music podem afetar esta parte, e o uso da conta é por sua conta e risco.")),
        ] {
            d::icon(ui, pos2(left + 10., ty + 10.), i, 15., hue().ember);
            ty += d::para(ui, left + 34., ty, tw - 34., s, 14., hue().sub) + 14.
        }
        if d::pill(ui, r(c.x - 176., ty + 10., 168., 42.), tr("Entrar na conta"), true) {
            self.start_tube();
            self.sign_in()
        }
        if d::pill(ui, r(c.x + 8., ty + 10., 168., 42.), tr("Usar sem conta"), false) {
            self.start_tube()
        }
    }
    fn start_tube(&mut self) {
        self.prefs.tube = true;
        self.dirty = true;
        self.web.on = true
    }
    /// Apaga o login deste PC. Com `swap`, a entrada do Google abre assim que tudo estiver apagado.
    pub(super) fn leave_account(&mut self, ctx: &Context, swap: bool) {
        self.leave_remote(true);
        self.web.forget(ctx);
        self.swap = swap;
        self.prefs.tube = swap;
        self.dirty = true;
        self.say(ctx, if swap { tr("Saindo desta conta para você entrar em outra…") } else { tr("Apagando os dados do YouTube Music…") })
    }
    pub(super) fn sign_in(&mut self) {
        self.start_tube();
        self.web.login();
        self.signing = Instant::now();
        self.calm = Instant::now();
        self.go(Page::Login)
    }
    /// A única tela em que a página aparece, e só no endereço do Google.
    pub(super) fn login(&mut self, ui: &mut Ui, x: f32, w: f32, b: f32) -> Option<Rect> {
        if self.web.logged() {
            self.say(ui.ctx(), tr("YouTube Music conectado"));
            self.shelf = SHELVES[0].0;
            self.page = Page::Music;
            return None;
        }
        if !self.web.gave_up() {
            self.calm = Instant::now()
        } else if self.calm.elapsed() > Duration::from_secs(8) {
            // Voltou ao YouTube Music sem entrar na conta.
            self.web.cancel_login();
            self.page = Page::Music;
            return None;
        }
        if d::pill(ui, r(x + w - 104., 13., 104., 34.), tr("Cancelar"), false) {
            self.web.cancel_login();
            self.go_back();
            return None;
        }
        let Some(host) = self.web.login_host() else {
            let q = r(x, 80., w, b - 80.);
            if self.signing.elapsed() > Duration::from_secs(30) || !self.web.error.is_empty() {
                let why = if self.web.error.is_empty() { tr("Confira a internet e tente de novo.").to_owned() } else { self.web.error.clone() };
                if self.empty(ui, q, tr("A página do Google não abriu"), &why, Some(tr("Tentar de novo"))) {
                    self.web.login();
                    self.signing = Instant::now()
                }
            } else {
                d::centered(ui, q.center().x, q.center().y, w, tr("Abrindo a página do Google"), font(15.), hue().sub);
                self.trouble(ui, q.translate(vec2(0., 50.)), &Status::Loading)
            }
            return None;
        };
        // Digitar senha e código leva tempo: a espera só conta depois que o Google devolve.
        self.signing = Instant::now();
        d::icon(ui, pos2(x + 8., 30.), "\u{e72e}", 14., hue().ember);
        d::text(ui, x + 26., 30., w - 150., &trf("Você está em {}", &[&host]), bold(14.), hue().text);
        Some(Rect::from_min_max(pos2(x - 34., 60.), pos2(x + w + 34., b)))
    }
    pub(super) fn tube_queue(&mut self, ui: &mut Ui, x: f32, w: f32, b: f32) {
        let (list, at) = (self.web.queue.clone(), self.web.at);
        self.header(ui, x, w, tr("Fila"), &d::plural(list.len(), tr("música"), tr("músicas")));
        if list.is_empty() {
            self.empty(ui, r(x, 100., w, b - 100.), tr("A fila está vazia"), tr("Toque uma música e as próximas entram aqui."), None);
            return;
        }
        ui.scope_builder(UiBuilder::new().max_rect(r(x - 8., 104., w + 16., b - 104.)), |ui| {
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            ScrollArea::vertical().id_salt("fila").auto_shrink([false, false]).show_rows(ui, shelf::queue_h(), list.len(), |ui, range| {
                for n in range {
                    let (q, _) = ui.allocate_exact_size(vec2(w + 2., shelf::queue_h()), Sense::hover());
                    let art = self.thumb(&list[n].thumb);
                    if self.queue_row(ui, q, n, at, art, &list[n].title, &list[n].artist, list[n].secs, self.web.song.playing && !self.web.loading()) {
                        self.web.jump(n)
                    }
                    if n != at && ui.rect_contains_pointer(q) && d::tool(ui, pos2(q.right() - 82., q.center().y), ic::CLOSE, tr("Tirar da fila"), false, true) {
                        self.web.remove(n)
                    }
                }
            });
        });
    }
}
