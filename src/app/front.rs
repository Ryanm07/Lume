//! Início, artistas e mini player.
use super::*;
use lume::look::Home;

/// Fundo de um painel tingido pela capa, com letra sempre legível. Devolve o fundo e a cor do texto menor.
fn tinted_panel(tint: Color32) -> (Color32, Color32) {
    let h = hue();
    let small = d::mix(h.sub, h.text, 0.55);
    let mut k = if h.dark { 0.36 } else { 0.3 };
    loop {
        let c = d::mix(h.bg, tint, k);
        if k < 0.05 || theme::contrast(small, c) >= 4.5 && theme::contrast(h.ember, c) >= 3. {
            return (c, small);
        }
        k -= 0.03
    }
}
pub fn greeting() -> &'static str {
    match unsafe { windows::Win32::System::SystemInformation::GetLocalTime() }.wHour {
        5..12 => tr("Bom dia"),
        12..18 => tr("Boa tarde"),
        _ => tr("Boa noite"),
    }
}

impl App {
    pub(super) fn home(&mut self, ui: &mut Ui, x: f32, w: f32, b: f32) {
        let hint = if self.prefs.tube { tr("Buscar no YouTube Music e no PC") } else { tr("O que você quer ouvir?") };
        let enter = self.search_box(ui, r(x, 26., w, 48.), hint);
        if !self.query.trim().is_empty() {
            return self.results(ui, x, w, b, enter);
        }
        if self.prefs.tube && self.filter == "pc" {
            self.filter = ""
        }
        if self.lib.songs.is_empty() && !self.prefs.tube {
            self.for_you(ui, x, 92., w);
            return self.no_music(ui, r(x, 190., w, b - 190.));
        }
        Self::scroll(ui, r(x - 10., 84., w + 26., b - 84.), "inicio", |ui, p| {
            let left = p.x + 10.;
            let kind = look().home;
            if self.lib.songs.is_empty() || matches!(kind, Home::Hero | Home::Mosaic) {
                d::text(ui, left, p.y + 26., w, greeting(), title(27.), hue().text);
            }
            let mut y = p.y + 56.;
            if self.lib.songs.is_empty() {
                return (self.for_you(ui, left, y, w), ());
            }
            let recent: Vec<usize> = self.prefs.recent.iter().filter_map(|p| self.lib.by_path.get(p).copied()).filter(|i| self.lib.is_song(*i)).collect();
            let fresh: Vec<usize> = self.lib.newest.iter().copied().take(12).collect();
            // Álbuns do que tocou por último vêm primeiro.
            let mut albums: Vec<usize> = vec![];
            for i in recent.iter().chain(&fresh) {
                if let Some(n) = self.lib.album_of(*i)
                    && !albums.contains(&n)
                {
                    albums.push(n)
                }
            }
            if kind != Home::Hero {
                let top = if kind == Home::Mosaic { y } else { p.y + 6. };
                y = self.home_other(ui, left, top, w, &recent, &fresh, &albums);
                y = self.for_you(ui, left, y, w);
                if kind == Home::Mosaic {
                    y = self.home_lists(ui, left, y, w, &recent, fresh)
                }
                return (y, ());
            }
            y = self.hero(ui, r(left, y, w, 220.), &recent, &fresh) + 18.;
            let cols = if w > 760. { 3 } else { 2 };
            let tiles: Vec<usize> = albums.iter().copied().skip(1).take(cols * 2).collect();
            if tiles.len() >= cols {
                let cw = (w + 10.) / cols as f32;
                let n = tiles.len() / cols * cols;
                for (i, al) in tiles.into_iter().take(n).enumerate() {
                    self.tile(ui, r(left + (i % cols) as f32 * cw, y + (i / cols) as f32 * 72., cw - 10., 62.), al)
                }
                y += (n / cols) as f32 * 72. + 14.
            }
            y = self.for_you(ui, left, y + 6., w);
            let cols = ((w + 18.) / 206.).floor().max(3.) as usize;
            albums.extend((0..self.lib.albums.len()).filter(|n| !albums.contains(n)).take(cols * 2).collect::<Vec<_>>());
            // Os que já estão nos atalhos de cima ficam para o fim da fila.
            if albums.len() > cols + 7 {
                albums.rotate_left(7)
            }
            albums.truncate(cols);
            if !albums.is_empty() {
                d::text(ui, left, y + 14., w, tr("Álbuns no seu PC"), title(20.), hue().text);
                if self.lib.albums.len() > cols {
                    let q = r(left + w - 92., y, 92., 30.);
                    let a = d::hit(ui, q, tr("Ver todos os álbuns"), 0);
                    d::centered(ui, q.center().x, q.center().y, 90., tr("Ver todos"), bold(13.5), if a.hovered() { hue().text } else { hue().sub });
                    if a.clicked() {
                        self.go(Page::Albums)
                    }
                }
                let cw = (w + 18.) / cols as f32;
                for (c, n) in albums.iter().enumerate() {
                    self.showcase(ui, r(left + c as f32 * cw, y + 42., cw - 18., cw - 18. + 56.), *n)
                }
                y += cw + 104.
            }
            (self.home_lists(ui, left, y, w, &recent, fresh), ())
        });
    }
    /// Listas curtas no pé do Início.
    fn home_lists(&mut self, ui: &mut Ui, left: f32, mut y: f32, w: f32, recent: &[usize], fresh: Vec<usize>) -> f32 {
        let latest: Vec<usize> = recent.iter().copied().skip(1).take(6).collect();
        for (name, ids) in [(tr("Tocadas há pouco"), latest), (tr("Novas no seu PC"), fresh)] {
            if ids.is_empty() {
                continue;
            }
            d::text(ui, left, y + 14., w, name, title(20.), hue().text);
            y += 40.;
            let cols = if w > 700. { 2 } else { 1 };
            let (rw, rh) = ((w + 8.) / cols as f32, shelf::row_h());
            let n = ids.len().min(6);
            for k in 0..n {
                self.row(ui, r(left - 8. + (k % cols) as f32 * rw, y + (k / cols) as f32 * (rh + 2.), rw - 8., rh), &ids, k, false)
            }
            y += n.div_ceil(cols) as f32 * (rh + 2.) + 24.
        }
        y
    }
    /// Destaque do Início, da cor da capa. Devolve onde termina.
    fn hero(&mut self, ui: &mut Ui, q: Rect, recent: &[usize], fresh: &[usize]) -> f32 {
        let pick = recent.first().or(fresh.first()).copied().unwrap_or(self.lib.songs[0]);
        let m = self.lib.all[pick].meta.clone();
        let own = if m.album.is_empty() { m.title.clone() } else { m.album.clone() };
        let c = self.cover(pick, true).or_else(|| self.cover(pick, false));
        let (bg, small) = tinted_panel(c.as_ref().map_or_else(|| d::own_color(&own), |c| c.tint));
        d::card(ui, q, 22, bg);
        let side = q.height() - 40.;
        // Outras capas ao fundo, à direita, quando sobra espaço.
        let mut free = q.right() - 24.;
        if q.width() > 780. {
            let mut seen = HashSet::from([own.clone()]);
            let more: Vec<usize> = recent.iter().chain(fresh).copied().filter(|i| self.lib.all[*i].meta.has_cover && seen.insert(self.lib.all[*i].meta.album.clone())).take(3).collect();
            for (k, i) in more.iter().enumerate().rev() {
                let s = side * (0.72 - 0.13 * k as f32);
                let art = Rect::from_center_size(pos2(q.right() - 100. - (more.len() - 1 - k) as f32 * 58., q.center().y), Vec2::splat(s));
                let c = self.cover(*i, false);
                d::shadow(ui, art, 12, 6, 20, hue().shade(90));
                d::art(ui, art, c.map(|c| (c.tex.id(), c.tex.size_vec2())), 12, &self.lib.all[*i].meta.title);
                // Quanto mais atrás, mais misturada ao fundo.
                d::fill(ui, art, 12, bg.gamma_multiply(0.18 + 0.24 * k as f32))
            }
            if !more.is_empty() {
                free = q.right() - 186. - (more.len() - 1) as f32 * 58.
            }
        }
        let art = r(q.left() + 20., q.top() + 20., side, side);
        d::shadow(ui, art, 14, 10, 30, hue().shade(120));
        d::art(ui, art, c.map(|c| (c.tex.id(), c.tex.size_vec2())), 14, &own);
        let tx = art.right() + 26.;
        let tw = free - tx;
        d::text(ui, tx, q.top() + 46., tw, if recent.is_empty() { tr("Chegou por último no seu PC") } else { tr("Continue ouvindo") }, bold(13.5), hue().ember);
        d::text(ui, tx, q.top() + 80., tw, &m.title, title(31.), hue().text);
        let sub = if m.album.is_empty() || m.artist.is_empty() { format!("{}{}", m.artist, m.album) } else { format!("{}  ·  {}", m.artist, m.album) };
        d::text(ui, tx, q.top() + 112., tw, &sub, font(15.), small);
        let this = self.now.path.as_ref() == Some(&m.path) && self.local();
        let y = q.bottom() - 66.;
        if d::pill(ui, r(tx, y, 112., 42.), if this && self.now.playing { tr("Pausar") } else { tr("Tocar") }, true) {
            if this {
                self.toggle()
            } else {
                let ids = self.lib.album_of(pick).map(|n| self.lib.albums[n].tracks.clone()).unwrap_or_else(|| self.lib.songs.clone());
                let at = ids.iter().position(|i| *i == pick).unwrap_or(0);
                self.play(&ids, at)
            }
        }
        if d::pill(ui, r(tx + 122., y, 150., 42.), tr("Embaralhar tudo"), false) {
            self.prefs.shuffle = true;
            self.dirty = true;
            self.web.set_shuffle(true);
            self.engine.send(Cmd::Shuffle(true));
            let ids = self.lib.songs.clone();
            let k = (ui.input(|i| i.time) * 1000.) as usize % ids.len();
            self.play(&ids, k)
        }
        q.bottom()
    }
    /// Atalho baixo para um álbum: capa, nome e o botão de tocar.
    fn tile(&mut self, ui: &mut Ui, q: Rect, n: usize) {
        if !ui.is_rect_visible(q) {
            return;
        }
        let al = self.lib.albums[n].clone();
        let a = d::hit(ui, q, &trf("Abrir álbum {}", &[&al.name]), ("atalho", n));
        let k = d::hover(ui, &a);
        d::card(ui, q, 12, d::mix(hue().card, hue().over(hue().card, 0.09), k));
        let c = self.cover(al.tracks[0], false);
        d::art(ui, r(q.left() + 7., q.top() + 7., 48., 48.), c.map(|c| (c.tex.id(), c.tex.size_vec2())), 8, &al.name);
        let over = ui.rect_contains_pointer(q);
        let tw = q.width() - if over { 120. } else { 78. };
        d::text(ui, q.left() + 66., q.center().y - 9.5, tw, &al.name, bold(14.), hue().text);
        d::text(ui, q.left() + 66., q.center().y + 10.5, tw, &al.artist, font(12.5), hue().sub);
        if over && d::play_button(ui, pos2(q.right() - 30., q.center().y), 17., false, true) {
            self.play(&al.tracks, 0)
        } else if a.clicked() {
            self.go(Page::Album(al.name, al.artist))
        }
    }
    /// Álbum em destaque no Início.
    fn showcase(&mut self, ui: &mut Ui, q: Rect, n: usize) {
        if !ui.is_rect_visible(q) {
            return;
        }
        let al = self.lib.albums[n].clone();
        let a = d::hit(ui, q, &trf("Abrir álbum {}", &[&al.name]), ("destaque", n));
        let k = d::hover(ui, &a);
        let art = shelf::raise(ui, Rect::from_min_size(q.min, Vec2::splat(q.width())), 14, k);
        d::shadow(ui, art, 14, 7, 20 + (10. * k) as u8, hue().shade(100));
        let c = self.cover(al.tracks[0], false);
        d::art(ui, art, c.map(|c| (c.tex.id(), c.tex.size_vec2())), 14, &al.name);
        d::text(ui, q.left() + 2., q.top() + q.width() + 20., q.width() - 4., &al.name, bold(15.), hue().text);
        d::text(ui, q.left() + 2., q.top() + q.width() + 41., q.width() - 4., &al.artist, font(13.), hue().sub);
        if ui.rect_contains_pointer(q) && d::play_button(ui, art.right_bottom() - vec2(32., 32.), 22., false, true) {
            self.play(&al.tracks, 0)
        } else if a.clicked() {
            self.go(Page::Album(al.name, al.artist))
        }
    }

    // ---- artistas

    /// Foto do artista ou, na falta dela, a capa de uma das músicas.
    fn portrait(&mut self, ctx: &Context, name: &str, tracks: &[usize]) -> Option<Cover> {
        self.face(ctx, name).or_else(|| {
            let i = tracks.iter().copied().find(|i| self.lib.all[*i].meta.has_cover).unwrap_or(tracks[0]);
            self.cover(i, false)
        })
    }
    fn artist_sub(&self, tracks: &[usize]) -> String {
        let albums: HashSet<usize> = tracks.iter().filter_map(|i| self.lib.album_of(*i)).collect();
        let songs = d::plural(tracks.len(), tr("música"), tr("músicas"));
        if albums.is_empty() { songs } else { format!("{songs}  ·  {}", d::plural(albums.len(), tr("álbum"), tr("álbuns"))) }
    }
    pub(super) fn artists(&mut self, ui: &mut Ui, x: f32, w: f32, b: f32) {
        let list = self.sorted_artists();
        self.header(ui, x, w, tr("Artistas"), &d::plural(list.len(), tr("artista"), tr("artistas")));
        self.search_box(ui, r(x + w - 280., 30., 280., 38.), tr("Buscar artista"));
        if self.lib.artists.is_empty() {
            self.empty(ui, r(x, 100., w, b - 100.), tr("Nenhum artista por aqui"), tr("Músicas sem essa informação ficam só na página Músicas."), None);
            return;
        }
        let mut px = x;
        for (k, s) in [(0, "A a Z"), (1, tr("Mais músicas")), (2, tr("Mais novos"))] {
            let pw = d::pill_w(ui, s);
            if d::pill(ui, r(px, 104., pw, 34.), s, self.prefs.artist_sort == k) {
                self.prefs.artist_sort = k;
                self.dirty = true
            }
            px += pw + 8.
        }
        let pw = d::pill_w(ui, tr("Só com álbum"));
        if d::pill(ui, r(x + w - pw, 104., pw, 34.), tr("Só com álbum"), self.prefs.artist_albums) {
            self.prefs.artist_albums = !self.prefs.artist_albums;
            self.dirty = true
        }
        if !self.prefs.faces {
            let fw = d::pill_w(ui, tr("Buscar fotos"));
            if x + w - pw - fw - 8. > px && d::pill(ui, r(x + w - pw - fw - 8., 104., fw, 34.), tr("Buscar fotos"), false) {
                self.open_settings(settings::Section::Content);
                self.say(ui.ctx(), tr("Ligue “Fotos dos artistas” para o Lume procurar"))
            }
        }
        if list.is_empty() {
            self.empty(ui, r(x, 150., w, b - 150.), tr("Nenhum artista assim"), tr("Tente outro nome ou desligue o filtro “Só com álbum”."), None);
            return;
        }
        let letters = self.prefs.artist_sort == 0 && list.len() > 40;
        let w = if letters { w - 26. } else { w };
        let cols = ((w + 10.) / 184.).floor().max(3.) as usize;
        let cw = (w + 10.) / cols as f32;
        let (side, rh) = (cw - 34., cw + 42.);
        let mut goto = None;
        if letters {
            // De A a Z na beirada, para pular direto.
            let letter = |n: usize| plain(&list[n].0).chars().next().filter(|c| c.is_ascii_alphabetic()).map_or('#', |c| c.to_ascii_uppercase());
            let mut first: Vec<(char, usize)> = vec![];
            for n in 0..list.len() {
                if !first.iter().any(|f| f.0 == letter(n)) {
                    first.push((letter(n), n))
                }
            }
            let step = ((b - 176.) / first.len() as f32).min(22.);
            for (k, (c, n)) in first.into_iter().enumerate() {
                let q = r(x + w + 6., 160. + k as f32 * step, 26., step);
                let a = d::hit(ui, q, &trf("Ir para {}", &[&c]), c as u32);
                d::centered(ui, q.center().x, q.center().y, 26., &c.to_string(), bold(step.min(14.) * 0.86), if a.hovered() { hue().ember } else { hue().sub });
                if a.clicked() {
                    goto = Some((n / cols) as f32 * rh)
                }
            }
        }
        ui.scope_builder(UiBuilder::new().max_rect(r(x - 8., 152., w + 14., b - 152.)), |ui| {
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            let mut area = ScrollArea::vertical().id_salt(("artistas", self.prefs.artist_sort)).auto_shrink([false, false]);
            if let Some(y) = goto {
                area = area.vertical_scroll_offset(y)
            }
            area.show_rows(ui, rh, list.len().div_ceil(cols), |ui, range| {
                for row in range {
                    let (line, _) = ui.allocate_exact_size(vec2(w, rh), Sense::hover());
                    for c in 0..cols {
                        let Some((name, tracks)) = list.get(row * cols + c) else { break };
                        let q = r(line.left() + c as f32 * cw, line.top(), cw - 10., rh - 8.);
                        let a = d::hit(ui, q, name, row * cols + c);
                        let k = d::hover(ui, &a);
                        d::fill(ui, q, 16, hue().veil(13. * k));
                        let art = Rect::from_center_size(pos2(q.center().x, q.top() + 10. + side / 2.), Vec2::splat(side));
                        let round = (side / 2.) as u8;
                        d::shadow(ui, art, round, 6, 18, hue().shade(90));
                        let cover = self.portrait(ui.ctx(), name, tracks);
                        d::art(ui, art, cover.map(|c| (c.tex.id(), c.tex.size_vec2())), round, name);
                        d::centered(ui, q.center().x, art.bottom() + 22., q.width() - 16., name, bold(15.), hue().text);
                        d::centered(ui, q.center().x, art.bottom() + 43., q.width() - 16., &self.artist_sub(tracks), font(12.5), hue().sub);
                        let p = art.center() + vec2(side * 0.33, side * 0.33);
                        if ui.rect_contains_pointer(q) && d::play_button(ui, p, 20., false, true) {
                            self.play(tracks, 0)
                        } else if a.clicked() {
                            self.query.clear();
                            self.go(Page::Artist(plain(name)))
                        }
                    }
                }
            });
        });
    }
    pub(super) fn artist(&mut self, ui: &mut Ui, x: f32, w: f32, b: f32, key: &str) {
        let Some((name, ids)) = self.lib.artists.iter().find(|a| plain(&a.0) == key).cloned() else { return self.go_back() };
        let c = self.portrait(ui.ctx(), &name, &ids);
        if let Some(c) = &c {
            d::glow(ui, self.across(400.), c.tint, 0.5)
        }
        if d::tool(ui, pos2(x + 8., 36.), ic::BACK, tr("Voltar"), false, true) {
            self.go_back()
        }
        let art = r(x, 62., 168., 168.);
        d::shadow(ui, art, 84, 10, 34, hue().shade(130));
        d::art(ui, art, c.map(|c| (c.tex.id(), c.tex.size_vec2())), 84, &name);
        let tx = art.right() + 28.;
        d::text(ui, tx, 108., x + w - tx, &name, title(if name.chars().count() > 26 { 27. } else { 36. }), hue().text);
        d::text(ui, tx, 145., x + w - tx, &self.artist_sub(&ids), font(14.), d::mix(hue().sub, hue().text, 0.3));
        self.play_all(ui, tx, 178., &ids);
        self.list(ui, r(x - 8., 252., w + 16., b - 252.), &ids, false, key)
    }

    // ---- mini player

    pub(super) fn mini_size(&self) -> Vec2 {
        if self.prefs.mini == 1 { vec2(400., 68.) } else { vec2(430., 148.) }
    }
    pub(super) fn mini_view(&mut self, ui: &mut Ui, w: f32, h: f32) {
        let slim = self.prefs.mini == 1;
        let ctx = ui.ctx().clone();
        if self.mini_menu {
            d::glow(ui, r(0., 0., w, h), self.tint, 0.4);
            d::edge(ui, r(0., 0., w, h), 0, Stroke::new(1., hue().line));
            return self.mini_options(ui, w, h);
        }
        // O fundo todo arrasta a janela; os botões, desenhados depois, têm preferência.
        let back = ui.interact(r(0., 0., w, h), ui.scope_id().with("mini"), Sense::click_and_drag());
        if back.drag_started_by(PointerButton::Primary) {
            ctx.send_viewport_cmd(ViewportCommand::StartDrag)
        }
        if back.double_clicked() {
            return self.compact(&ctx);
        }
        let roll = ctx.input(|i| i.events.iter().map(|e| if let Event::MouseWheel { delta, .. } = e { delta.y.signum() } else { 0. }).sum::<f32>());
        if roll != 0. && self.remote.chosen.is_none() {
            self.nudge(roll * 0.05);
            self.mini_volume = Some(Instant::now())
        }
        let (name, who, art, own) = self.current(false);
        d::glow(ui, r(0., 0., w, h), self.tint, if slim { 0.5 } else { 0.62 });
        d::edge(ui, r(0., 0., w, h), 0, Stroke::new(1., hue().line));
        let pad = if slim { 9. } else { 16. };
        let q = r(pad, pad, h - pad * 2., h - pad * 2.);
        let round = if slim { 8 } else { 12 };
        if name.is_empty() {
            d::fill(ui, q, round, hue().card);
            let s = q.height() * 0.44;
            d::mark(ui, q.center() - vec2(s / 2., 0.), s, hue().ember)
        } else {
            d::art(ui, q, art.map(|c| (c.tex.id(), c.tex.size_vec2())), round, &own)
        }
        let over = ctx.input(|i| i.pointer.hover_pos().is_some()) || Popup::is_any_open(&ctx);
        let ext = self.external().cloned();
        let any = !name.is_empty();
        let can = ext.as_ref().map_or([any, any || !self.lib.songs.is_empty(), any, any], |p| p.can);
        let playing = ext.as_ref().map_or(self.now.playing, |p| p.playing);
        let (pos, secs) = ext.as_ref().map_or((self.now.pos, self.now.secs), |p| (p.pos, p.secs));
        let shown = self.mini_volume.filter(|t| t.elapsed() < Duration::from_millis(1200));
        if shown.is_some() {
            ctx.request_repaint_after(Duration::from_millis(300))
        }
        let sub = if shown.is_some() {
            trf("Volume {}%", &[&((self.prefs.volume * 100.).round())])
        } else if self.tube && self.web.song.ad {
            tr("Anúncio").into()
        } else {
            who
        };
        let head = if any { name.as_str() } else { "Lume" };
        let x = q.right() + if slim { 12. } else { 18. };
        let seek = |me: &mut Self, k: f32| if ext.is_some() { me.act(Act::Seek(k * secs)) } else { me.engine.send(Cmd::Seek(k * secs)) };
        if slim {
            let tw = w - x - if over { 170. } else { 58. };
            d::text(ui, x, h / 2. - 10., tw, head, bold(14.), hue().text);
            d::text(ui, x, h / 2. + 10., tw, &sub, font(12.5), hue().sub);
            if over {
                if d::tool(ui, pos2(w - 146., h / 2.), ic::PREV, tr("Anterior"), false, can[0]) {
                    self.skip(false)
                }
                if d::tool(ui, pos2(w - 66., h / 2.), ic::NEXT, tr("Próxima"), false, can[2]) {
                    self.skip(true)
                }
                if d::tool(ui, pos2(w - 26., h / 2.), ic::MINI, tr("Voltar ao tamanho normal"), false, true) {
                    self.compact(&ctx)
                }
            }
            if d::play_button(ui, pos2(if over { w - 106. } else { w - 32. }, h / 2.), 17., playing, can[1]) {
                self.toggle()
            }
            if secs > 0. {
                // Um filete na beirada de baixo mostra quanto já tocou.
                d::fill(ui, r(1., h - 3., (w - 2.) * (pos / secs).clamp(0., 1.), 2.), 0, hue().ember)
            }
        } else {
            d::text(ui, x, 32., w - x - 54., head, bold(16.), hue().text);
            d::text(ui, x, 54., w - x - 54., &sub, font(13.), d::mix(hue().sub, hue().text, 0.25));
            if d::tool(ui, pos2(w - 28., 30.), ic::MINI, tr("Voltar ao tamanho normal"), false, true) {
                self.compact(&ctx)
            }
            let y = h - 56.;
            if d::tool(ui, pos2(x + 16., y), ic::PREV, tr("Anterior"), false, can[0]) {
                self.skip(false)
            }
            if d::play_button(ui, pos2(x + 62., y), 20., playing, can[1]) {
                self.toggle()
            }
            if d::tool(ui, pos2(x + 108., y), ic::NEXT, tr("Próxima"), false, can[2]) {
                self.skip(true)
            }
            if let Some(on) = self.liked_now()
                && d::tool(ui, pos2(w - 28., y), if on { ic::HEART_ON } else { ic::HEART }, if on { tr("Descurtir") } else { tr("Curtir") }, false, true)
            {
                self.like_now()
            }
            if secs > 0. {
                d::text(ui, x, h - 21., 40., &d::time(pos), font(11.5), hue().sub);
                d::text(ui, w - 48., h - 21., 40., &d::time(secs), font(11.5), hue().sub);
                if let Some(k) = d::slider(ui, r(x + 42., h - 23., w - x - 100., 4.), pos / secs, tr("Posição"), false)
                    && can[3]
                {
                    seek(self, k)
                }
            }
        }
        if back.secondary_clicked() {
            self.mini_menu = true
        }
    }
    /// Opções do mini player, no lugar dele: um menu solto não caberia numa janela tão baixa.
    fn mini_options(&mut self, ui: &mut Ui, w: f32, h: f32) {
        let ctx = ui.ctx().clone();
        let back = ui.interact(r(0., 0., w, h), ui.scope_id().with("opcoes"), Sense::click());
        let slim = self.prefs.mini == 1;
        let all = [
            (if slim { "\u{e8a9}" } else { "\u{e8a4}" }, if slim { tr("Cartão") } else { tr("Fininho") }, false),
            ("\u{e718}", tr("Por cima"), self.prefs.mini_top),
            ("\u{e921}", tr("Minimizar"), false),
            (ic::MINI, tr("Abrir o Lume"), false),
            (ic::CLOSE, tr("Fechar"), false),
        ];
        let step = (w - 16.) / all.len() as f32;
        for (i, (icon, name, on)) in all.into_iter().enumerate() {
            let q = Rect::from_center_size(pos2(8. + step * (i as f32 + 0.5), h / 2.), vec2(step - 4., 54.));
            let a = d::hit(ui, q, name, i);
            let k = d::hover(ui, &a);
            d::fill(ui, q, 10, hue().veil(20. * k));
            let c = if on { hue().ember } else { d::mix(hue().sub, hue().text, 0.4 + 0.6 * k) };
            d::icon(ui, q.center() - vec2(0., 9.), icon, 15., c);
            d::centered(ui, q.center().x, q.center().y + 15., step, name, font(11.5), c);
            if a.clicked() {
                self.mini_menu = false;
                match i {
                    0 => {
                        self.prefs.mini = u8::from(!slim);
                        self.dirty = true;
                        self.mini_shape(&ctx)
                    }
                    1 => {
                        self.prefs.mini_top = !self.prefs.mini_top;
                        self.dirty = true;
                        self.mini_shape(&ctx)
                    }
                    2 => ctx.send_viewport_cmd(ViewportCommand::Minimized(true)),
                    3 => self.compact(&ctx),
                    // O mesmo caminho do X da janela.
                    _ => ctx.send_viewport_cmd(ViewportCommand::Close),
                }
            }
        }
        if back.clicked() || back.secondary_clicked() || ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.mini_menu = false
        }
    }
    /// Tamanho e lugar do mini player, conforme os ajustes.
    fn mini_shape(&self, ctx: &Context) {
        let size = self.mini_size();
        ctx.send_viewport_cmd(ViewportCommand::MinInnerSize(size));
        ctx.send_viewport_cmd(ViewportCommand::InnerSize(size));
        ctx.send_viewport_cmd(ViewportCommand::WindowLevel(if self.prefs.mini_top { WindowLevel::AlwaysOnTop } else { WindowLevel::Normal }))
    }
    pub(super) fn compact(&mut self, ctx: &Context) {
        self.mini = !self.mini;
        self.mini_menu = false;
        // Numa janela tão pequena, a dica taparia os botões.
        let delay = if self.mini { f32::INFINITY } else { d::TIP };
        ctx.all_styles_mut(|s| s.interaction.tooltip_delay = delay);
        // Sem a moldura do Windows, o mini player é só ele; a janela volta com a dela.
        if self.mini {
            self.was_max = ctx.input(|i| i.viewport().maximized == Some(true));
            if !self.was_max {
                self.full = self.before.unwrap_or_else(|| ctx.content_rect().size())
            }
            if self.wide {
                self.set_wide(ctx, false)
            }
            ctx.send_viewport_cmd(ViewportCommand::Maximized(false));
            ctx.send_viewport_cmd(ViewportCommand::Decorations(false));
            self.mini_shape(ctx)
        } else {
            ctx.send_viewport_cmd(ViewportCommand::Decorations(true));
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(self.full));
            ctx.send_viewport_cmd(ViewportCommand::MinInnerSize(vec2(860., 580.)));
            if self.was_max {
                ctx.send_viewport_cmd(ViewportCommand::Maximized(true))
            }
            ctx.send_viewport_cmd(ViewportCommand::WindowLevel(WindowLevel::Normal))
        }
    }
}
