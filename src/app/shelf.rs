//! Os outros jeitos do Início e das listas.
use super::*;
use lume::look::{Home, Hover, Rows, Surface, look};

/// Uma música numa lista compacta ou em cartão.
pub struct Slip<'a> {
    pub number: usize,
    pub art: Option<(TextureId, Vec2)>,
    pub own: &'a str,
    pub name: &'a str,
    pub sub: &'a str,
    pub album: &'a str,
    pub secs: f32,
    /// É a que está na barra, e se está tocando.
    pub on: bool,
    pub live: bool,
    pub over: bool,
    pub k: f32,
    pub off: bool,
    /// Espaço reservado à direita, para os botões.
    pub keep: f32,
}
/// Altura de uma linha nas listas.
pub fn row_h() -> f32 {
    match look().rows {
        Rows::Cozy => 58.,
        Rows::Tight => 38.,
        Rows::Cards => 76.,
    }
}
/// E na fila.
pub fn queue_h() -> f32 {
    if look().rows == Rows::Cozy { 56. } else { row_h() }
}
/// Colunas de uma lista inteira.
pub fn columns(w: f32) -> usize {
    if look().rows == Rows::Cards { (w / 350.).floor().max(1.) as usize } else { 1 }
}
pub fn slip(ui: &Ui, q: Rect, s: &Slip) {
    let c = if s.off {
        hue().sub
    } else if s.on {
        hue().ember
    } else {
        hue().text
    };
    let time = if s.secs > 0. { d::time(s.secs) } else { String::new() };
    if look().rows == Rows::Tight {
        d::fill(ui, q.shrink2(vec2(0., 1.)), 6, hue().veil(if s.on { 17. } else { 12. * s.k }));
        ui.painter().hline(q.left() + 8.0..=q.right() - 8., q.bottom(), Stroke::new(1., hue().line.gamma_multiply(0.55)));
        let (cy, p) = (q.center().y, pos2(q.left() + 24., q.center().y));
        if s.on && !s.over {
            d::bars(ui, p, ui.input(|i| i.time), s.live, hue().ember)
        } else if s.over {
            d::icon(ui, p, if s.on && s.live { ic::PAUSE } else { ic::PLAY }, 13., hue().text)
        } else {
            d::centered(ui, p.x, cy, 40., &s.number.to_string(), font(12.5), hue().sub)
        }
        let x = q.left() + 48.;
        let room = q.width() - 48. - s.keep;
        let parts = if room > 620. && !s.album.is_empty() {
            [0.44, 0.28, 0.28]
        } else if s.sub.is_empty() {
            [1., 0., 0.]
        } else {
            [0.6, 0.4, 0.]
        };
        let mut at = x;
        for (k, (t, f, c)) in [(s.name, bold(14.), c), (s.sub, font(13.), hue().sub), (s.album, font(13.), hue().sub)].into_iter().enumerate() {
            if parts[k] > 0. {
                d::text(ui, at, cy - 0.5, room * parts[k] - 14., t, f, c);
            }
            at += room * parts[k]
        }
        d::text(ui, q.right() - 50., cy, 48., &time, font(12.5), hue().sub);
        return;
    }
    let card = q.shrink2(vec2(5., 5.));
    let base = if look().surface == Surface::Flat { d::mix(hue().bg, hue().card, 0.6) } else { hue().card };
    d::card(ui, card, 14, d::mix(base, hue().over(hue().card, 0.1), if s.on { 1. } else { s.k }));
    if s.on {
        d::edge(ui, card, 14, Stroke::new(2., hue().ember))
    }
    let art = Rect::from_center_size(pos2(card.left() + 37., q.center().y), vec2(50., 50.));
    d::art(ui, art, s.art, 9, s.own);
    if s.over || s.on {
        d::fill(ui, art, 9, Color32::from_black_alpha(140));
        if s.on && !s.over { d::bars(ui, art.center(), ui.input(|i| i.time), s.live, hue().spark) } else { d::icon(ui, art.center(), if s.on && s.live { ic::PAUSE } else { ic::PLAY }, 16., LIGHT) }
    }
    let x = art.right() + 14.;
    let tw = card.right() - x - s.keep;
    d::text(ui, x, q.center().y - 10., tw, s.name, bold(14.5), c);
    d::text(ui, x, q.center().y + 11., tw, s.sub, font(13.), hue().sub);
    d::text(ui, card.right() - 50., q.center().y, 46., &time, font(12.5), hue().sub);
}
/// A capa reage ao mouse do jeito do tema.
pub fn raise(ui: &Ui, art: Rect, round: u8, k: f32) -> Rect {
    match look().hover {
        Hover::Lift => art.translate(vec2(0., -3. * k)),
        Hover::Zoom => art.expand(5. * k),
        Hover::None => art,
        Hover::Glow => {
            if k > 0.01 {
                ui.painter().add(epaint::Shadow { offset: [0, 0], blur: 26, spread: 2, color: hue().ember.gamma_multiply(0.6 * k) }.as_shape(art, d::rd(round)));
            }
            art
        }
    }
}
/// Fundo e reação de um cartão com capa. Devolve onde a capa fica.
pub fn lift(ui: &Ui, q: Rect, art: Rect, k: f32) -> Rect {
    let l = look();
    if l.surface == Surface::Flat {
        d::fill(ui, q, 14, hue().veil(14. * k))
    } else {
        d::card(ui, q.shrink(2.), 14, d::mix(hue().card, hue().over(hue().card, 0.08), k))
    }
    // No acabamento de sempre a capa fica parada; é o fundo que acende.
    if l.hover == Hover::Lift { art } else { raise(ui, art, 10, k) }
}
/// Linha grande do índice: número, nome e quem canta. A capa aparece com o mouse em cima.
fn entry(ui: &Ui, q: Rect, n: usize, name: &str, sub: &str, art: Option<(TextureId, Vec2)>, key: impl std::hash::Hash) -> Response {
    let a = d::hit(ui, q, &trf("Abrir {}", &[&name]), key);
    let k = d::hover(ui, &a);
    ui.painter().hline(q.x_range(), q.bottom(), Stroke::new(1., hue().line));
    d::text(ui, q.left(), q.center().y, 34., &format!("{n:02}"), font(12.5), hue().sub);
    let right = if k > 0.02 { 58. } else { 0. };
    let sw = ui.painter().layout_no_wrap(sub.to_owned(), font(13.), hue().sub).size().x.min(q.width() * 0.36);
    d::text(ui, q.left() + 38. + 8. * k, q.center().y - 1., q.width() - 62. - sw - right, name, title(19.), d::mix(hue().text, hue().ember, k));
    d::text(ui, q.right() - sw - right, q.center().y, sw + 1., sub, font(13.), hue().sub);
    if k > 0.02 {
        d::art(ui, Rect::from_center_size(pos2(q.right() - 24., q.center().y), Vec2::splat(44. * k)), art, 6, name)
    }
    a
}

impl App {
    fn tex(&mut self, i: usize, big: bool) -> Option<(TextureId, Vec2)> {
        self.cover(i, big).or_else(|| self.cover(i, false)).map(|c| (c.tex.id(), c.tex.size_vec2()))
    }
    /// Toca uma música do Início dentro do álbum dela.
    fn play_song(&mut self, i: usize) {
        let ids = self.lib.album_of(i).map(|n| self.lib.albums[n].tracks.clone()).unwrap_or_else(|| self.lib.songs.clone());
        let at = ids.iter().position(|x| *x == i).unwrap_or(0);
        self.play(&ids, at)
    }
    /// Fileira que rola para o lado. `room`: largura já ocupada à direita do título. Devolve onde termina.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn shelf_row(&mut self, ui: &mut Ui, x: f32, y: f32, w: f32, room: f32, name: &str, n: usize, cw: f32, draw: &mut dyn FnMut(&mut Self, &mut Ui, Rect, usize)) -> f32 {
        let ch = cw + 54.;
        let q = r(x - 10., y, w + 20., ch);
        let mut push = 0.;
        if n as f32 * cw > w + 20. && ui.is_rect_visible(q.expand(50.)) {
            for (i, (icon, hint, by)) in [(ic::FORWARD, tr("Mais à direita"), -1.), (ic::BACK, tr("Mais à esquerda"), 1.)].into_iter().enumerate() {
                if d::tool(ui, pos2(x + w - 14. - room - i as f32 * 36., y - 24.), icon, hint, false, true) {
                    push = by * w * 0.8
                }
            }
        }
        ui.scope_builder(UiBuilder::new().max_rect(q), |ui| {
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            ScrollArea::horizontal().id_salt(("prateleira", name)).auto_shrink([false, false]).scroll_bar_visibility(scroll_area::ScrollBarVisibility::AlwaysHidden).show(ui, |ui| {
                if push != 0. {
                    ui.scroll_with_delta(vec2(push, 0.))
                }
                let (line, _) = ui.allocate_exact_size(vec2(n as f32 * cw + 14., ch), Sense::hover());
                for i in 0..n {
                    let c = r(line.left() + i as f32 * cw, line.top(), cw - 4., ch);
                    if ui.is_rect_visible(c) {
                        draw(self, ui, c, i)
                    }
                }
                // A tábua, na frente do pé das capas.
                let edge = r(line.left(), line.top() + cw - 13., line.width(), 7.);
                ui.painter().rect_filled(edge.translate(vec2(0., 5.)), 2, hue().shade(26));
                ui.painter().rect_filled(edge, 1, d::mix(hue().card, hue().ember, 0.3));
                ui.painter().rect_filled(r(edge.left(), edge.top(), edge.width(), 1.5), 0, Color32::from_white_alpha(if hue().dark { 40 } else { 130 }));
            })
        });
        y + ch + 22.
    }
    /// Capa com nome embaixo, para uma música ou álbum do PC. Devolve clique no cartão e no botão de tocar.
    fn stand(&mut self, ui: &mut Ui, q: Rect, i: usize, name: &str, sub: &str, key: (&str, usize)) -> (bool, bool) {
        let a = d::hit(ui, q, &trf("Abrir {}", &[&name]), key);
        let k = d::hover(ui, &a);
        let side = q.width() - 20.;
        let art = lift(ui, q, r(q.left() + 10., q.top() + 10., side, side), k);
        let t = self.tex(i, false);
        d::shadow(ui, art, 10, 5, 16, hue().shade(90));
        d::art(ui, art, t, 10, name);
        d::text(ui, q.left() + 10., q.top() + side + 29., side, name, bold(14.), hue().text);
        d::text(ui, q.left() + 10., q.top() + side + 47., side, sub, font(12.5), hue().sub);
        let play = ui.rect_contains_pointer(q) && d::play_button(ui, art.right_bottom() - vec2(28., 32.), 19., false, true);
        (a.clicked() && !play, play)
    }
    /// Quadro do mosaico: a capa inteira, com o nome numa etiqueta.
    fn slab(&mut self, ui: &mut Ui, q: Rect, i: usize, name: &str, sub: &str, big: bool, key: (&str, usize)) -> (bool, bool) {
        let a = d::hit(ui, q, &trf("Abrir {}", &[&name]), key);
        let k = d::hover(ui, &a);
        let l = look();
        let art = raise(ui, q, 16, k);
        let t = self.tex(i, big);
        if l.surface == Surface::Hard || l.surface == Surface::Soft {
            d::shadow(ui, art, 16, 7, 18, hue().shade(100))
        }
        match t {
            Some((id, size)) => {
                let k = (q.width() / size.x).max(q.height() / size.y);
                let uv = Rect::from_center_size(pos2(0.5, 0.5), q.size() / (size * k));
                egui::Image::from_texture((id, size)).uv(uv).corner_radius(d::rd(16)).paint_at(ui, art)
            }
            None => d::art(ui, art, None, 16, name),
        }
        if l.surface == Surface::Hard || l.surface == Surface::Line || l.hover == Hover::Glow && k > 0. {
            d::edge(ui, art, 16, Stroke::new(2., if l.surface == Surface::Hard { hue().text } else { d::mix(hue().line, hue().ember, k) }))
        }
        let (h, pad) = if big { (88., 12.) } else { (46., 8.) };
        let tag = Rect::from_min_max(pos2(art.left() + pad, art.bottom() - h - pad), art.max - Vec2::splat(pad));
        d::fill(ui, tag, 12, hue().bg.gamma_multiply(0.9));
        if l.surface == Surface::Hard {
            d::edge(ui, tag, 12, Stroke::new(2., hue().text))
        }
        let (x, room) = (tag.left() + if big { 18. } else { 12. }, tag.width() - if big { 100. } else { 24. });
        if big {
            d::text(ui, x, tag.top() + 20., room, tr("Continue ouvindo"), bold(12.5), hue().ember);
            d::text(ui, x, tag.top() + 44., room, name, title(23.), hue().text);
            d::text(ui, x, tag.top() + 69., room, sub, font(13.), hue().sub);
        } else {
            d::text(ui, x, tag.top() + 15., room, name, bold(13.), hue().text);
            d::text(ui, x, tag.top() + 32., room, sub, font(11.5), hue().sub);
        }
        let p = if big { pos2(tag.right() - 44., tag.center().y) } else { art.right_top() + vec2(-28., 28.) };
        let play = (big || ui.rect_contains_pointer(q)) && d::play_button(ui, p, if big { 24. } else { 17. }, false, true);
        (a.clicked() && !play, play)
    }
    fn album_sub(&self, n: usize) -> (usize, String, String) {
        let a = &self.lib.albums[n];
        (a.tracks[0], a.name.clone(), a.artist.clone())
    }
    fn open_album(&mut self, n: usize, (open, play): (bool, bool)) {
        if play {
            let t = self.lib.albums[n].tracks.clone();
            self.play(&t, 0)
        } else if open {
            let a = &self.lib.albums[n];
            let p = Page::Album(a.name.clone(), a.artist.clone());
            self.go(p)
        }
    }
    fn song_sub(&self, i: usize) -> (String, String) {
        let m = &self.lib.all[i].meta;
        (m.title.clone(), if m.artist.is_empty() { m.album.clone() } else { m.artist.clone() })
    }

    /// Início em mosaico, prateleiras ou índice. `y`: logo abaixo da busca. Devolve onde termina.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn home_other(&mut self, ui: &mut Ui, x: f32, mut y: f32, w: f32, recent: &[usize], fresh: &[usize], albums: &[usize]) -> f32 {
        let kind = look().home;
        let pick = recent.first().or(fresh.first()).copied().unwrap_or(self.lib.songs[0]);
        match kind {
            Home::Hero => {}
            Home::Mosaic => {
                let wide = w > 740.;
                let (cols, gap) = (if wide { 4 } else { 3 }, 12.);
                let cell = (w + gap) / cols as f32;
                let tall = cell.min(230.);
                let room = (cols - 2) * 2;
                let own = self.lib.album_of(pick);
                let few: Vec<usize> = albums.iter().copied().filter(|n| Some(*n) != own).take(room).collect();
                // Com poucos álbuns, o destaque ocupa o lugar que sobra.
                let taken = few.len().div_ceil(2);
                let big = r(x, y, (cols - taken) as f32 * cell - gap, tall * 2. - gap);
                let (name, sub) = self.song_sub(pick);
                let hit = self.slab(ui, big, pick, &name, &sub, true, ("destaque", pick));
                if hit.0 || hit.1 {
                    self.play_song(pick)
                }
                for (k, n) in few.iter().enumerate() {
                    let q = r(big.right() + gap + (k / 2) as f32 * cell, y + (k % 2) as f32 * tall, cell - gap, tall - gap);
                    let q = if k + 1 == few.len() && k % 2 == 0 { q.with_max_y(big.bottom()) } else { q };
                    let (i, name, sub) = self.album_sub(*n);
                    let hit = self.slab(ui, q, i, &name, &sub, false, ("quadro", *n));
                    self.open_album(*n, hit)
                }
                y = big.bottom() + 30.
            }
            Home::Shelf => {
                d::text(ui, x, y + 14., w, front::greeting(), title(28.), hue().text);
                y += 58.;
                // Com pouca coisa ouvida, a primeira prateleira é a das novas.
                let heard = recent.len() > 3;
                let songs = if heard { &recent[..recent.len().min(16)] } else { fresh };
                let cw = (w / 5.4).clamp(150., 210.);
                d::text(ui, x, y, w - 90., if heard { tr("Tocadas há pouco") } else { tr("Novas no seu PC") }, title(20.), hue().text);
                y = self.shelf_row(ui, x, y + 22., w, 0., "tocadas", songs.len(), cw, &mut |me, ui, q, k| {
                    let (name, sub) = me.song_sub(songs[k]);
                    let hit = me.stand(ui, q, songs[k], &name, &sub, ("tocada", k));
                    if hit.0 || hit.1 {
                        me.play_song(songs[k])
                    }
                });
                let mut all = albums.to_vec();
                all.extend((0..self.lib.albums.len()).filter(|n| !albums.contains(n)).take(24));
                if !all.is_empty() {
                    d::text(ui, x, y + 14., w - 90., tr("Álbuns no seu PC"), title(20.), hue().text);
                    y = self.shelf_row(ui, x, y + 36., w, 0., "albuns", all.len(), cw, &mut |me, ui, q, k| {
                        let (i, name, sub) = me.album_sub(all[k]);
                        let hit = me.stand(ui, q, i, &name, &sub, ("disco", all[k]));
                        me.open_album(all[k], hit)
                    })
                }
            }
            Home::Index => {
                y += d::headline(ui, x - 2., y - 6., w, front::greeting(), 74., 1, hue().text, false) + 10.;
                ui.painter().hline(x..=x + w, y, Stroke::new(2., hue().text));
                y += 26.;
                let two = w > 700. && !albums.is_empty();
                let cw = if two { (w - 44.) / 2. } else { w };
                let heard = recent.len() > 3;
                let songs = if heard { recent } else { fresh };
                let (mut left, mut right) = (y, y);
                d::text(ui, x, left, cw, if heard { tr("Tocadas há pouco") } else { tr("Novas no seu PC") }, bold(14.), hue().ember);
                left += 16.;
                for (k, i) in songs.iter().take(8).enumerate() {
                    let (name, sub) = self.song_sub(*i);
                    let art = self.tex(*i, false);
                    if entry(ui, r(x, left, cw, 50.), k + 1, &name, &sub, art, ("indice", k)).clicked() {
                        self.play_song(*i)
                    }
                    left += 50.
                }
                let ax = if two { x + cw + 44. } else { x };
                if !two {
                    right = left + 30.
                }
                if !albums.is_empty() {
                    d::text(ui, ax, right, cw, tr("Álbuns no seu PC"), bold(14.), hue().ember);
                    right += 16.;
                    for (k, n) in albums.iter().take(8).enumerate() {
                        let (i, name, sub) = self.album_sub(*n);
                        let art = self.tex(i, false);
                        let a = entry(ui, r(ax, right, cw, 50.), k + 1, &name, &sub, art, ("indice-album", k));
                        self.open_album(*n, (a.clicked(), false));
                        right += 50.
                    }
                }
                y = left.max(right) + 34.
            }
        }
        y
    }
    /// Cartões de uma seção do YouTube Music no jeito do tema. `None`: usa a grade de sempre.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn section_other(&mut self, ui: &mut Ui, x: f32, y: f32, w: f32, room: f32, items: &[web::Item], salt: &str, open: bool) -> Option<f32> {
        match look().home {
            Home::Shelf if !open => Some(self.shelf_row(ui, x, y + 4., w, room, salt, items.len(), (w / 5.4).clamp(150., 210.), &mut |me, ui, q, i| me.tube_card(ui, q, &items[i], i, salt))),
            Home::Mosaic if items.len() >= 5 => {
                // O primeiro ocupa o lugar de quatro.
                let cols = ((w + 6.) / 176.).floor().max(4.) as usize;
                let (cw, rh) = ((w + 6.) / cols as f32, (w + 6.) / cols as f32 + 52.);
                let side = (cols - 2) * 2;
                let shown = if open { items.len() } else { items.len().min(side + 1) };
                self.tube_card(ui, r(x - 10., y, cw * 2. - 4., rh * 2. - 6.), &items[0], 0, salt);
                let mut end = y + rh * 2.;
                for (i, it) in items.iter().enumerate().take(shown).skip(1) {
                    let k = i - 1;
                    let (c, l) = if k < side { (2 + k % (cols - 2), k / (cols - 2)) } else { ((k - side) % cols, 2 + (k - side) / cols) };
                    let q = r(x - 10. + c as f32 * cw, y + l as f32 * rh, cw - 4., rh - 6.);
                    self.tube_card(ui, q, it, i, salt);
                    end = end.max(q.bottom() + 6.)
                }
                Some(end + 22.)
            }
            Home::Index => {
                let cols = if w > 700. { 2 } else { 1 };
                let cw = (w + 44.) / cols as f32;
                let n = if open { items.len() } else { items.len().min(8) };
                for (i, it) in items.iter().take(n).enumerate() {
                    let q = r(x + (i % cols) as f32 * cw, y + (i / cols) as f32 * 50., cw - 44., 50.);
                    if ui.is_rect_visible(q) {
                        let art = self.thumb(&it.thumb);
                        let sub = if it.artist.is_empty() { &it.sub } else { &it.artist };
                        let a = entry(ui, q, i + 1, &it.title, sub, art, ("secao", salt, i));
                        self.tube_click(&a, it);
                        self.tube_menu(&a, it)
                    }
                }
                Some(y + n.div_ceil(cols) as f32 * 50. + 26.)
            }
            _ => None,
        }
    }
}
