//! O editor de temas, em Ajustes, Aparência.
use super::settings::Form;
use super::*;
use lume::{
    look::{self, Air, Back, Bar, Button, FACES, Grain, Home, Hover, Look, Menu, Meter, OWN_FACE, Rgb, Rows, Seek, Stage, Surface, Swap, Turn},
    scene,
};

/// Cores prontas para o destaque.
const DYES: [Rgb; 10] = [[255, 178, 92], [255, 122, 107], [255, 111, 165], [217, 139, 255], [143, 155, 255], [90, 184, 255], [69, 214, 200], [125, 220, 124], [201, 220, 90], [255, 216, 77]];
const TABS: [&str; 7] = [mark("Cores"), mark("Lugares"), mark("Música|aba"), mark("Fundo"), mark("Movimento"), mark("Letras|fonte"), mark("Formas")];
/// Temas guardados pela pessoa, no máximo.
const MANY: usize = 60;

#[derive(Default)]
pub struct Edit {
    tab: usize,
    undo: Vec<Look>,
    /// Um controle está sendo arrastado: tudo conta como uma mudança só.
    held: bool,
    /// Nome escrito para salvar.
    name: Option<String>,
    /// Tema que a pessoa pediu para apagar e quando. Só o segundo clique apaga.
    doomed: Option<(String, Instant)>,
}

/// Miniatura de um tema: a janela em pequeno, com o menu, a barra e a peça da música no lugar.
fn thumb(ui: &Ui, q: Rect, l: &Look) {
    let h = l.hue(None);
    let p = ui.painter().with_clip_rect(q.intersect(ui.clip_rect()));
    let size = vec2(1180., 780.);
    let k = q.width() / size.x;
    let at = |a: Rect| Rect::from_min_max(q.min + a.min.to_vec2() * k, q.min + a.max.to_vec2() * k);
    let round = (l.round as f32 / 14.) as u8;
    let s = look::places(l, size, false);
    p.rect_filled(q, 0, h.bg);
    if l.back == Back::Grid || l.back == Back::Rays || l.back == Back::Aurora || l.back == Back::Cover || l.back == Back::Fade || l.back == Back::Space {
        // Um pouco da cor do fundo, sem animar cada miniatura.
        let mut m = Mesh::default();
        let c = d::mix(h.bg, h.ember, 0.34);
        for (at, c) in [(q.left_top(), h.bg), (q.right_top(), c), (q.right_bottom(), h.bg), (q.left_bottom(), c)] {
            m.colored_vertex(at, c)
        }
        m.add_triangle(0, 1, 2);
        m.add_triangle(0, 2, 3);
        p.add(Shape::mesh(m));
    }
    let (menu, bar) = (at(s.menu), at(s.bar));
    p.rect_filled(menu, 0, h.side);
    let dots = 5;
    for i in 0..dots {
        let c = if i == 0 { h.ember } else { h.sub };
        let g = i as f32 + 1.;
        let dot = if s.menu_kind == Menu::Top { Rect::from_center_size(pos2(menu.left() + g * 18., menu.center().y), vec2(12., 3.)) } else { Rect::from_center_size(pos2(menu.center().x, menu.top() + g * 9. + 3.), vec2((menu.width() * 0.55).max(4.), 3.)) };
        p.rect_filled(dot, 1, c);
    }
    p.rect_filled(bar, if s.bar_kind == Bar::Float { round } else { 0 }, h.side);
    p.rect_stroke(bar, if s.bar_kind == Bar::Float { round } else { 0 }, Stroke::new(1., h.line), StrokeKind::Inside);
    if s.bar_kind == Bar::Side {
        p.rect_filled(Rect::from_min_size(bar.min + vec2(5., 6.), Vec2::splat(bar.width() - 10.)), round / 2, h.card);
        p.rect_filled(Rect::from_min_size(bar.min + vec2(5., bar.width() + 4.), vec2(bar.width() - 10., 2.5)), 1, h.ember);
    } else {
        p.circle_filled(bar.center() - vec2(0., 1.), (bar.height() * 0.24).max(2.), h.ember);
        p.rect_filled(Rect::from_min_size(bar.left_top() + vec2(4., bar.height() * 0.2), Vec2::splat(bar.height() * 0.6)), 1, h.card);
    }
    let page = at(s.page);
    let rad = (page.height() * 0.27).min(page.width() * 0.2);
    // À esquerda o jeito do Início, à direita a peça da tela da música.
    let left = Rect::from_min_max(page.min + vec2(7., 7.), pos2(page.center().x - 2., page.bottom() - 7.));
    let card = |a: Rect, c: Color32| {
        p.rect_filled(a, round.min(6), c);
        if l.surface == Surface::Hard || l.surface == Surface::Line {
            p.rect_stroke(a, round.min(6), Stroke::new(1., if l.surface == Surface::Hard { h.text } else { h.line }), StrokeKind::Inside);
        }
    };
    let (w, tall) = (left.width(), left.height());
    match l.home {
        Home::Hero => {
            card(Rect::from_min_size(left.min, vec2(w, tall * 0.46)), d::mix(h.card, h.ember, 0.3));
            for i in 0..3 {
                card(Rect::from_min_size(left.min + vec2(i as f32 * w / 3., tall * 0.56), vec2(w / 3. - 3., tall * 0.38)), h.card)
            }
        }
        Home::Mosaic => {
            card(Rect::from_min_size(left.min, vec2(w * 0.6, tall)), d::mix(h.card, h.ember, 0.3));
            for i in 0..2 {
                card(Rect::from_min_size(left.min + vec2(w * 0.64, i as f32 * tall / 2.), vec2(w * 0.36, tall / 2. - 3.)), h.card)
            }
        }
        Home::Shelf => {
            for i in 0..2 {
                let y = left.top() + i as f32 * tall * 0.52;
                for k in 0..3 {
                    card(Rect::from_min_size(pos2(left.left() + k as f32 * w / 3., y), vec2(w / 3. - 3., tall * 0.36)), if i + k == 0 { d::mix(h.card, h.ember, 0.4) } else { h.card })
                }
                p.rect_filled(Rect::from_min_size(pos2(left.left(), y + tall * 0.37), vec2(w - 3., 2.)), 0, h.sub);
            }
        }
        Home::Index => {
            p.rect_filled(Rect::from_min_size(left.min, vec2(w * 0.8, tall * 0.2)), 0, h.text);
            for i in 0..5 {
                let y = left.top() + tall * (0.34 + 0.15 * i as f32);
                p.rect_filled(Rect::from_min_size(pos2(left.left(), y), vec2(w * (0.75 - 0.1 * (i % 3) as f32), 2.)), 0, if i == 0 { h.ember } else { h.sub });
            }
        }
    }
    let mut part = Ui::new(ui.ctx().clone(), ui.scope_id().with(("miniatura", &l.name)), UiBuilder::new().layer_id(ui.layer_id()).max_rect(q));
    part.set_clip_rect(p.clip_rect());
    scene::emblem(&part, pos2(page.left() + page.width() * 0.75, page.center().y), rad, l, h)
}
/// Cartão de um tema. Devolve se foi escolhido e se foi apagado.
fn theme_card(ui: &Ui, q: Rect, l: &Look, on: bool, own: bool, key: usize) -> (bool, bool) {
    let name = if own { &l.name } else { tr(&l.name) };
    let a = d::hit(ui, q, &trf("Tema {}", &[&name]), ("tema", own, key));
    let k = d::hover(ui, &a);
    let pic = Rect::from_min_max(q.min, pos2(q.right(), q.bottom() - 28.));
    thumb(ui, pic, l);
    let edge = if on { Stroke::new(2.5, hue().ember) } else { Stroke::new(1. + k, d::mix(hue().line, hue().sub, k)) };
    ui.painter().rect_stroke(pic, 0, edge, StrokeKind::Outside);
    d::text(ui, q.left() + 2., q.bottom() - 11., q.width() - 34., name, if on { bold(13.5) } else { font(13.5) }, if on { hue().ember } else { hue().text });
    let gone = own && d::tool(ui, pos2(q.right() - 12., q.bottom() - 11.), ic::CLOSE, tr("Apagar este tema"), false, true);
    (a.clicked() && !gone, gone)
}
/// Escolha entre todas as opções de um enum do visual.
macro_rules! pick {
    ($f:expr, $l:expr, $field:ident, $kind:ident, $name:expr, $sub:expr) => {
        if let Some(i) = $f.options($name, $sub, $kind::NAMES, $kind::ALL.iter().position(|x| *x == $l.$field).unwrap_or(0)) {
            $l.$field = $kind::ALL[i]
        }
    };
}
macro_rules! dial {
    ($f:expr, $l:expr, $field:ident, $name:expr, $sub:expr, $lo:literal, $hi:literal) => {
        if let Some(v) = $f.dial($name, $sub, $l.$field, $lo, $hi) {
            $l.$field = v
        }
    };
}
impl Form<'_> {
    /// Pílulas embaixo do texto, em quantas linhas precisar.
    pub fn options(&mut self, name: &str, sub: &str, names: &[&str], now: usize) -> Option<usize> {
        let names: Vec<&str> = names.iter().map(|s| tr(s)).collect();
        let (mut x, mut y) = (0., 0.);
        let spots: Vec<(f32, f32, f32)> = names
            .iter()
            .map(|s| {
                let w = d::pill_w(self.ui, s) - 6.;
                if x > 0. && x + w > self.w - 36. {
                    (x, y) = (0., y + 40.)
                }
                let at = (x, y, w);
                x += w + 6.;
                at
            })
            .collect();
        let (q, end) = self.row(name, sub, 0., y + 44.);
        let mut out = None;
        for (i, (s, (x, y, w))) in names.iter().zip(spots).enumerate() {
            if d::pill(self.ui, r(q.left() + 18. + x, end - 4. + y, w, 34.), s, i == now) && i != now {
                out = Some(i)
            }
        }
        out
    }
    /// Número com barra de arrastar.
    fn dial(&mut self, name: &str, sub: &str, v: u8, lo: u8, hi: u8) -> Option<u8> {
        let (q, end) = self.row(name, sub, 240., 0.);
        let y = (q.top() + end) / 2.;
        let line = r(q.right() - 18. - 240., y - 2., 180., 4.);
        d::text(self.ui, line.right() + 16., y, 50., &format!("{v}%"), bold(13.5), hue().text);
        let span = (hi - lo) as f32;
        d::slider(self.ui, line, (v - lo) as f32 / span, name, true).map(|k| lo + (k * span / 5.).round() as u8 * 5)
    }
    /// Uma cor para trocar.
    fn dye(&mut self, name: &str, sub: &str, c: &mut Rgb) -> bool {
        let (q, end) = self.row(name, sub, 60., 0.);
        let at = r(q.right() - 18. - 52., (q.top() + end) / 2. - 13., 52., 26.);
        self.ui
            .scope_builder(UiBuilder::new().max_rect(at), |ui| {
                ui.spacing_mut().interact_size = at.size();
                ui.color_edit_button_srgb(c).on_hover_text(tr("Escolher a cor")).changed()
            })
            .inner
    }
}

impl App {
    /// Nome que ainda não é de nenhum tema.
    fn free_name(&self, s: &str) -> String {
        let taken = |n: &str| look::ready().iter().chain(&self.prefs.looks).any(|l| l.name.eq_ignore_ascii_case(n));
        let s = s.trim();
        let s = if s.is_empty() { tr("Meu tema") } else { s };
        if !taken(s) {
            return s.to_owned();
        }
        let short: String = s.chars().take(24).collect();
        (2..).map(|i| format!("{short} {i}")).find(|n| !taken(n)).unwrap()
    }
    pub(super) fn set_look(&mut self, f: &mut Form) {
        let before = self.prefs.look.clone();
        let mut l = before.clone();
        if !f.ui.input(|i| i.pointer.any_down()) {
            self.edit.held = false
        }

        f.head(tr("Temas do Lume"));
        self.gallery(f, &mut l, false);
        if !self.prefs.looks.is_empty() {
            f.head(tr("Meus temas"));
            self.gallery(f, &mut l, true)
        }
        self.look_tools_row(f, &mut l);

        f.head(tr("Deixe do seu jeito"));
        let mut x = f.x;
        for (i, s) in TABS.into_iter().map(tr).enumerate() {
            let w = d::pill_w(f.ui, s) - 6.;
            if x > f.x && x + w > f.x + f.w {
                (x, f.y) = (f.x, f.y + 40.)
            }
            if d::pill(f.ui, r(x, f.y, w, 34.), s, self.edit.tab == i) {
                self.edit.tab = i
            }
            x += w + 6.
        }
        f.y += 46.;
        match self.edit.tab {
            0 => self.edit_colors(f, &mut l),
            1 => {
                pick!(f, l, menu, Menu, tr("Menu"), tr("Onde ficam Início, Músicas e o resto."));
                pick!(f, l, bar, Bar, tr("Barra da música"), tr("Numa janela estreita, o painel ao lado vira a barra inteira."));
                pick!(f, l, home, Home, tr("Início"), tr("O jeito como as músicas aparecem na primeira tela."));
                pick!(f, l, rows, Rows, tr("Listas de músicas"), "");
            }
            2 => {
                pick!(f, l, stage, Stage, tr("Tela da música"), tr("O que aparece quando você clica na capa da barra."));
                pick!(f, l, meter, Meter, tr("Medidor de som"), if self.level() == Level::Lean { tr("Parado no nível Leve. Mude em Movimento.") } else { tr("Mostra a música tocando. No YouTube, segue o volume.") });
                if f.switch(tr("Letra no meio"), tr("Desligado, os versos ficam encostados à esquerda."), l.centered) {
                    l.centered = !l.centered
                }
                dial!(f, l, verse, tr("Tamanho da letra da música"), "", 70, 160);
            }
            3 => {
                pick!(f, l, back, Back, tr("Fundo"), "");
                if l.back == Back::Picture {
                    let name = l.picture.file_name().map(|x| x.to_string_lossy().into_owned()).unwrap_or_else(|| tr("Escolha uma imagem do seu PC. Ela não sai daqui.").into());
                    if f.button(tr("Imagem"), &name, tr("Escolher"), l.picture.as_os_str().is_empty())
                        && let Some(p) = rfd::FileDialog::new().set_title(tr("Imagem para o fundo do Lume")).add_filter(tr("Imagens"), &["jpg", "jpeg", "png", "webp"]).pick_file()
                    {
                        if lume::covers::wallpaper(&p).is_some() { l.picture = p } else { self.say(f.ui.ctx(), tr("Não consegui abrir essa imagem")) }
                    }
                }
                if l.back != Back::Plain {
                    dial!(f, l, force, tr("Força do fundo"), tr("O Lume segura o exagero para o texto continuar fácil de ler."), 0, 100);
                }
                pick!(f, l, air, Air, tr("O que flutua"), "");
                if l.air != Air::None {
                    dial!(f, l, amount, tr("Quantidade"), "", 5, 100);
                }
                pick!(f, l, grain, Grain, tr("Textura"), "");
            }
            4 => {
                pick!(f, l, turn, Turn, tr("Troca de página"), "");
                pick!(f, l, swap, Swap, tr("Troca de música"), tr("O que a capa faz quando a próxima começa."));
                pick!(f, l, hover, Hover, tr("Capa com o mouse em cima"), "");
                dial!(f, l, pace, tr("Velocidade das animações"), "", 40, 200);
                self.set_motion(f)
            }
            5 => {
                self.edit_face(f, &mut l, false);
                self.edit_face(f, &mut l, true);
                if f.switch(tr("Títulos em maiúsculas"), "", l.caps) {
                    l.caps = !l.caps
                }
                dial!(f, l, letter, tr("Tamanho das letras"), "", 85, 115);
            }
            _ => {
                pick!(f, l, surface, Surface, tr("Acabamento"), tr("De cartões, menus e botões."));
                pick!(f, l, button, Button, tr("Botão de tocar"), "");
                pick!(f, l, seek, Seek, tr("Barra de tempo e volume"), "");
                dial!(f, l, round, tr("Cantos"), tr("0 é reto. 200 é bem redondo."), 0, 200);
            }
        }
        if l != before && l != self.prefs.look {
            if !self.edit.held {
                self.edit.undo.push(before);
                if self.edit.undo.len() > 40 {
                    self.edit.undo.remove(0);
                }
            }
            self.edit.held = f.ui.input(|i| i.pointer.any_down());
            self.prefs.look = l;
            self.dirty = true
        }
    }
    /// Miniaturas dos temas prontos ou dos da pessoa.
    fn gallery(&mut self, f: &mut Form, l: &mut Look, own: bool) {
        let cols = (f.w / 176.).floor().max(2.) as usize;
        let cw = (f.w + 14.) / cols as f32;
        let rh = (cw - 14.) * 0.661 + 28. + 12.;
        let list: Vec<Look> = if own { self.prefs.looks.clone() } else { look::ready().to_vec() };
        let mut gone = None;
        for (i, t) in list.iter().enumerate() {
            let q = r(f.x + (i % cols) as f32 * cw, f.y + (i / cols) as f32 * rh, cw - 14., rh - 12.);
            if !f.ui.is_rect_visible(q) {
                continue;
            }
            let (chosen, erase) = theme_card(f.ui, q, t, l.name == t.name, own, i);
            if chosen {
                *l = t.clone();
                self.edit.name = None
            }
            if erase {
                gone = Some(i)
            }
        }
        f.y += list.len().div_ceil(cols) as f32 * rh + 4.;
        if let Some(i) = gone {
            // Se era o que está em uso, ele continua na tela até a pessoa escolher outro.
            let name = self.prefs.looks[i].name.clone();
            if !self.edit.doomed.take().is_some_and(|(n, t)| n == name && t.elapsed() < Duration::from_secs(5)) {
                self.say(f.ui.ctx(), trf("Clique de novo para apagar “{}”", &[&name]));
                self.edit.doomed = Some((name, Instant::now()));
                return;
            }
            let t = self.prefs.looks.remove(i);
            self.dirty = true;
            self.say(f.ui.ctx(), trf("Tema “{}” apagado", &[&t.name]))
        }
    }
    /// Salvar, voltar, desfazer, mandar e receber.
    fn look_tools_row(&mut self, f: &mut Form, l: &mut Look) {
        let ctx = f.ui.ctx().clone();
        let mine = self.prefs.looks.iter().position(|x| x.name == l.name);
        let first = look::ready().iter().find(|x| x.name == l.name).or(mine.map(|i| &self.prefs.looks[i])).cloned();
        let shown = if mine.is_some() { l.name.as_str() } else { tr(&l.name) }.to_owned();
        let edited = first.as_ref() != Some(&*l);
        let sub = if edited { tr("Você mudou este tema. Salve para não perder ao escolher outro.") } else { tr("Mude o que quiser aqui embaixo e salve com o seu nome.") };
        let (q, end) = f.row(&if edited { trf("{} (modificado)", &[&shown]) } else { shown.clone() }, sub, 0., 88.);
        let field = r(q.left() + 18., end - 4., 220., 36.);
        d::fill(f.ui, field, 10, hue().well());
        let mut name = self.edit.name.clone().unwrap_or_else(|| if mine.is_some() { l.name.clone() } else { self.free_name(&trf("Meu {}", &[&shown])) });
        let a = f.ui.put(field.shrink2(vec2(14., 7.)), TextEdit::singleline(&mut name).frame(Frame::NONE).margin(Margin::ZERO).hint_text(RichText::new(tr("Nome do tema")).color(hue().sub)).font(font(14.)).char_limit(28).desired_width(192.));
        if a.changed() {
            self.edit.name = Some(name.clone())
        }
        if d::pill(f.ui, r(field.right() + 8., field.top() + 1., d::pill_w(f.ui, tr("Salvar")), 34.), tr("Salvar"), edited) {
            // Com o nome de um tema da pessoa, salva por cima dele; com o de fábrica, vira outro.
            let same = self.prefs.looks.iter().position(|x| x.name.eq_ignore_ascii_case(name.trim()));
            let mut t = l.clone();
            t.name = if same.is_some() { name.trim().to_owned() } else { self.free_name(&name) };
            t.tidy();
            match same {
                Some(i) => self.prefs.looks[i] = t.clone(),
                None if self.prefs.looks.len() < MANY => self.prefs.looks.push(t.clone()),
                None => return self.say(&ctx, tr("Já são 60 temas. Apague algum antes de salvar outro")),
            }
            self.say(&ctx, trf("Tema “{}” salvo", &[&t.name]));
            *l = t;
            self.edit.name = None;
            self.dirty = true
        }
        let mut x = q.left() + 18.;
        let y = field.bottom() + 8.;
        let undo = !self.edit.undo.is_empty();
        let all = [(tr("Desfazer"), undo), (tr("Voltar ao original"), edited && first.is_some()), (tr("Sortear"), true), (tr("Exportar"), true), (tr("Importar"), true)];
        for (i, (s, on)) in all.into_iter().enumerate() {
            if !on {
                continue;
            }
            let w = d::pill_w(f.ui, s) - 6.;
            if d::pill(f.ui, r(x, y, w, 34.), s, false) {
                match i {
                    0 => {
                        if let Some(old) = self.edit.undo.pop() {
                            // Vai direto, para não contar como mudança nova.
                            self.prefs.look = old.clone();
                            *l = old;
                            self.dirty = true
                        }
                    }
                    1 => *l = first.clone().unwrap(),
                    2 => {
                        self.shuffle_look(&ctx, l);
                        self.edit.name = None
                    }
                    3 => self.send_look(&ctx, l),
                    _ => {
                        if let Some(t) = self.get_look(&ctx) {
                            *l = t;
                            self.edit.name = None
                        }
                    }
                }
            }
            x += w + 6.
        }
        f.y += 6.
    }
    /// Junta pedaços de vários temas prontos.
    fn shuffle_look(&self, ctx: &Context, l: &mut Look) {
        let mut n = ctx.input(|i| (i.time * 1000.) as usize) ^ 0x5bd1;
        let mut any = || {
            n = n.wrapping_mul(1_103_515_245).wrapping_add(12_345) & 0x7fff_ffff;
            &look::ready()[(n >> 12) % look::ready().len()]
        };
        let mut t = any().clone();
        t.name = tr("Sorteado").into();
        let x = any();
        (t.menu, t.bar) = (x.menu, x.bar);
        (t.home, t.rows) = (any().home, any().rows);
        let x = any();
        (t.stage, t.meter, t.centered) = (x.stage, x.meter, x.centered);
        let x = any();
        (t.back, t.force, t.air, t.amount) = (x.back, x.force, x.air, x.amount);
        (t.turn, t.swap) = (any().turn, any().swap);
        let x = any();
        (t.surface, t.round, t.button) = (x.surface, x.round, x.button);
        t.seek = any().seek;
        *l = t
    }
    fn send_look(&mut self, ctx: &Context, l: &Look) {
        let file: String = l.name.chars().map(|c| if c.is_alphanumeric() || c == ' ' || c == '-' { c } else { '-' }).collect();
        if let Some(p) = rfd::FileDialog::new().set_title(tr("Guardar o tema em um arquivo")).set_file_name(format!("{file}.lume.json")).add_filter(tr("Tema do Lume"), &["json"]).save_file() {
            let ok = std::fs::write(&p, l.share()).is_ok();
            self.say(ctx, if ok { tr("Tema guardado. Imagem e letra suas não vão junto") } else { tr("Não consegui gravar nessa pasta") })
        }
    }
    fn get_look(&mut self, ctx: &Context) -> Option<Look> {
        let p = rfd::FileDialog::new().set_title(tr("Abrir um tema do Lume")).add_filter(tr("Tema do Lume"), &["json"]).pick_file()?;
        let Some(mut t) = Look::read(&p) else {
            self.say(ctx, tr("Esse arquivo não é um tema do Lume"));
            return None;
        };
        if self.prefs.looks.len() >= MANY {
            self.say(ctx, tr("Já são 60 temas. Apague algum antes de importar outro"));
            return None;
        }
        t.name = self.free_name(&t.name);
        self.prefs.looks.push(t.clone());
        self.dirty = true;
        self.say(ctx, trf("Tema “{}” importado", &[&t.name]));
        Some(t)
    }
    fn edit_colors(&mut self, f: &mut Form, l: &mut Look) {
        // Paletas prontas, que servem em qualquer tema.
        let cols = (f.w / 84.).floor().max(4.);
        let cw = (f.w - 28.) / cols;
        let n = theme::THEMES.len();
        let (q, end) = f.row(tr("Paleta pronta"), tr("Troca só as cores. O resto do tema fica como está."), 0., (n as f32 / cols).ceil() * 62. + 6.);
        for (i, t) in theme::THEMES.iter().enumerate() {
            let c = r(q.left() + 18. + (i as f32 % cols) * cw, end - 6. + (i as f32 / cols).floor() * 62., cw - 8., 54.);
            let a = d::hit(f.ui, c, &trf("Paleta {}", &[&tr(t.name)]), ("paleta", i));
            let k = d::hover(f.ui, &a);
            let h = t.hue;
            d::fill(f.ui, c, 8, h.bg);
            d::text(f.ui, c.left() + 8., c.bottom() - 14., c.width() - 12., tr(t.name), font(11.5), h.text);
            for (i, x) in [h.ember, h.card, h.text].into_iter().enumerate() {
                d::dot(f.ui, pos2(c.left() + 15. + i as f32 * 17., c.top() + 17.), 6.5, x)
            }
            d::edge(f.ui, c, 8, Stroke::new(1. + k, d::mix(hue().line, hue().ember, k)));
            if a.clicked() {
                l.paint(&h);
                l.from_cover = false
            }
        }
        if f.switch(tr("Destaque da cor da capa"), tr("Muda a cada música."), l.from_cover) {
            l.from_cover = !l.from_cover
        }
        if !l.from_cover {
            let (q, _) = f.row(tr("Cor de destaque"), tr("Se ficar difícil de ler no tema, o Lume clareia ou escurece um pouco."), 0., 46.);
            let y = q.bottom() - 32.;
            for (i, c) in DYES.into_iter().enumerate() {
                let p = pos2(q.left() + 32. + i as f32 * 34., y);
                let a = d::hit(f.ui, Rect::from_center_size(p, vec2(32., 32.)), tr("Usar esta cor"), i);
                f.ui.painter().circle_filled(p, 11. + d::hover(f.ui, &a), look::color(c));
                if l.ember == c {
                    f.ui.painter().circle_stroke(p, 14.5, Stroke::new(2., hue().text));
                }
                if a.clicked() {
                    l.ember = c
                }
            }
            let at = r(q.left() + 32. + DYES.len() as f32 * 34. - 4., y - 13., 44., 26.);
            f.ui.scope_builder(UiBuilder::new().max_rect(at), |ui| ui.color_edit_button_srgb(&mut l.ember).on_hover_text(tr("Outra cor")));
        }
        let mut mixed = f.dye(tr("Fundo"), "", &mut l.bg);
        f.dye(tr("Menu e barra"), "", &mut l.side);
        mixed |= f.dye(tr("Cartões e botões"), "", &mut l.card);
        mixed |= f.dye(tr("Texto"), tr("Os textos menores saem do fundo com esta cor."), &mut l.text);
        if mixed {
            l.blend()
        }
    }
    fn edit_face(&mut self, f: &mut Form, l: &mut Look, head: bool) {
        let names: Vec<&str> = FACES.iter().map(|x| x.0).chain([OWN_FACE]).collect();
        let field = if head { &l.title } else { &l.body };
        let now = names.iter().position(|x| x == field).unwrap_or(0);
        let (name, sub) = if head { (tr("Letra dos títulos"), "") } else { (tr("Letra do texto"), tr("Todas já vêm no Windows. “Minha letra” usa um arquivo seu.")) };
        let Some(i) = f.options(name, sub, &names, now) else { return };
        if names[i] == OWN_FACE && !d::usable_font(&l.own_face) {
            let Some(p) = rfd::FileDialog::new().set_title(tr("Escolha um arquivo de letra")).add_filter(tr("Letras|fonte"), &["ttf", "otf", "ttc"]).pick_file() else { return };
            if !d::usable_font(&p) {
                return self.say(f.ui.ctx(), tr("Esse arquivo de letra não serve"));
            }
            l.own_face = p
        }
        *(if head { &mut l.title } else { &mut l.body }) = names[i].to_owned()
    }
}
