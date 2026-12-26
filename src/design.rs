//! Cores, letras e peças da interface.
use crate::lang::{self, tr};
use crate::look::{self, Button, Look, OWN_FACE, Seek, Surface, look};
pub use crate::theme::{LIGHT, hue};
use egui::{self, epaint::Mesh, *};

pub mod ic {
    pub const HOME: &str = "\u{e80f}";
    pub const SONG: &str = "\u{e8d6}";
    pub const ALBUM: &str = "\u{e93c}";
    pub const PERSON: &str = "\u{e77b}";
    pub const HEART: &str = "\u{eb51}";
    pub const HEART_ON: &str = "\u{eb52}";
    pub const HELP: &str = "\u{e9ce}";
    pub const PLAYERS: &str = "\u{e7f4}";
    pub const STREAM: &str = "\u{e93e}";
    pub const GEAR: &str = "\u{e713}";
    pub const SEARCH: &str = "\u{e721}";
    pub const PLAY: &str = "\u{f5b0}";
    pub const PAUSE: &str = "\u{e769}";
    pub const PREV: &str = "\u{e892}";
    pub const NEXT: &str = "\u{e893}";
    pub const SHUFFLE: &str = "\u{e8b1}";
    pub const REPEAT: &str = "\u{e8ee}";
    pub const REPEAT_ONE: &str = "\u{e8ed}";
    pub const VOLUME: &str = "\u{e767}";
    pub const MUTE: &str = "\u{e74f}";
    pub const QUEUE: &str = "\u{e90b}";
    pub const BACK: &str = "\u{e72b}";
    pub const FORWARD: &str = "\u{e72a}";
    pub const CLOSE: &str = "\u{e711}";
    pub const FOLDER: &str = "\u{e8b7}";
    pub const REFRESH: &str = "\u{e72c}";
    pub const CHECK: &str = "\u{e73e}";
    pub const DOWN: &str = "\u{e70d}";
    pub const MINI: &str = "\u{e8a7}";
    pub const ADD: &str = "\u{e710}";
    pub const DOWNLOAD: &str = "\u{e896}";
    pub const MOON: &str = "\u{e708}";
}

/// Usa a fonte direto do arquivo do Windows, sem copiar para a memória do Lume.
fn font_file(path: &str) -> Option<&'static [u8]> {
    thread_local!(static OPEN: std::cell::RefCell<std::collections::HashMap<String, Option<&'static [u8]>>> = Default::default());
    // Trocar de tema várias vezes não abre o mesmo arquivo de novo.
    OPEN.with_borrow_mut(|m| *m.entry(path.to_owned()).or_insert_with(|| crate::system::map(path).filter(|b| skrifa::FontRef::from_index(b, 0).is_ok())))
}
fn windows_font(name: &str) -> Option<&'static [u8]> {
    font_file(&format!("C:/Windows/Fonts/{name}"))
}
/// Quanto o meio das maiúsculas fica abaixo do meio da linha, para um tamanho 1. Cada letra tem a sua medida.
fn middle(b: &[u8]) -> Option<f32> {
    use skrifa::{
        FontRef, MetadataProvider,
        instance::{LocationRef, Size},
    };
    let m = FontRef::from_index(b, 0).ok()?.metrics(Size::unscaled(), LocationRef::default());
    let caps = m.cap_height.filter(|c| *c > 0.).unwrap_or(m.units_per_em as f32 * 0.7);
    Some(((m.ascent + m.descent - m.leading) / 2. - caps / 2.) / m.units_per_em as f32)
}
/// O arquivo é uma letra que dá para usar.
pub fn usable_font(p: &std::path::Path) -> bool {
    std::fs::metadata(p).is_ok_and(|m| m.len() < 40_000_000) && font_file(&p.to_string_lossy()).is_some()
}
/// Segundos com o mouse parado até a dica aparecer.
pub const TIP: f32 = 0.4;
/// Carrega as letras do tema. As fontes são lidas do Windows; nada é redistribuído.
pub fn letters(ctx: &Context, l: &Look) {
    let mut defs = FontDefinitions::default();
    // Todas ficam na mesma altura da Segoe, para o texto alinhar com os ícones.
    let level = |b: &'static [u8]| {
        let mut d = FontData::from_static(b);
        if let (Some(a), Some(b)) = (windows_font("segoeui.ttf").and_then(middle), middle(b)) {
            d.tweak.y_offset_factor = (a - b).clamp(-0.4, 0.4)
        }
        d
    };
    // Ajustados à grade de pontos da tela, os sinais do chinês encostam uns nos outros.
    let asia = |b: &'static [u8]| {
        let mut d = level(b);
        d.tweak.hinting = Some(false);
        d
    };
    let face = |name: &str, n: usize| -> Option<(String, FontData)> {
        if name == OWN_FACE {
            let p = l.own_face.to_string_lossy().into_owned();
            return Some((p.clone(), level(font_file(&p)?)));
        }
        let files = &look::FACES.iter().find(|f| f.0 == name)?.1;
        let mut d = level(windows_font(files[n])?);
        // Algumas letras são pequenas para o tamanho que dizem ter.
        d.tweak.scale = match name {
            "Gabriola" => 1.35,
            "Segoe Script" | "Segoe Print" => 0.9,
            "Arial Black" | "Verdana" => 0.88,
            "Impact" => 1.06,
            "Candara" | "Corbel" | "Constantia" | "Palatino" | "Times" => 1.06,
            _ => 1.,
        };
        // Um arquivo só guarda todos os pesos da Bahnschrift e da Cascadia.
        if n > 0 && matches!(name, "Bahnschrift" | "Cascadia") {
            d.tweak.coords = epaint::text::VariationCoords::new([(b"wght", if n == 1 { 600. } else { 700. })])
        }
        Some((format!("{name}{n}"), d))
    };
    for (family, wanted, files) in [
        (FontFamily::Proportional, face(&l.body, 0), &["segoeui.ttf"][..]),
        (FontFamily::Name("bold".into()), face(&l.body, 1), &["seguisb.ttf", "segoeuib.ttf"][..]),
        (FontFamily::Name("title".into()), face(&l.title, 2), &["segoeuib.ttf"][..]),
        (FontFamily::Name("icons".into()), None, &["SegoeIcons.ttf", "segmdl2.ttf"][..]),
    ] {
        let mut list = FontDefinitions::default().families[&FontFamily::Proportional].clone();
        let mut at = 0;
        if let Some((name, data)) = wanted.filter(|w| !w.0.starts_with("Segoe UI")) {
            defs.font_data.insert(name.clone(), data.into());
            list.insert(0, name);
            at = 1
        }
        for (i, f) in files.iter().enumerate() {
            if let Some(b) = windows_font(f) {
                defs.font_data.insert((*f).into(), FontData::from_static(b).into());
                list.insert((at + i).min(list.len()), (*f).into())
            }
        }
        // Chinês, japonês, coreano e símbolos, comuns em nomes de músicas. Japonês e chinês escrevem alguns sinais de
        // jeitos diferentes: o do idioma em uso vem antes, e em negrito nos títulos.
        let heavy = family != FontFamily::Proportional;
        let asian: &[&str] = match (lang::code(), heavy) {
            // A letra chinesa é grande: só entra quando o Lume está em chinês.
            ("zh-CN", true) => &["msyhbd.ttc", "msyh.ttc", "YuGothM.ttc"],
            ("zh-CN", false) => &["msyh.ttc", "YuGothM.ttc"],
            ("ja", true) => &["YuGothB.ttc", "YuGothM.ttc"],
            _ => &["YuGothM.ttc"],
        };
        for f in asian.iter().copied().chain(["malgun.ttf", "seguisym.ttf"]) {
            if defs.font_data.contains_key(f) {
                list.push(f.into())
            } else if let Some(b) = windows_font(f) {
                defs.font_data.insert(f.into(), if f == "seguisym.ttf" { FontData::from_static(b) } else { asia(b) }.into());
                list.push(f.into())
            }
        }
        defs.families.insert(family, list);
    }
    ctx.set_fonts(defs)
}
pub fn setup(ctx: &Context) {
    letters(ctx, &look());
    ctx.global_style_mut(|s| {
        s.spacing.button_padding = vec2(12., 7.);
        s.spacing.scroll = style::ScrollStyle::floating();
        s.interaction.tooltip_delay = TIP;
    });
    dress(ctx)
}
/// Veste menus, campos de texto e a moldura da janela com o tema em uso.
pub fn dress(ctx: &Context) {
    let mut v = if hue().dark { Visuals::dark() } else { Visuals::light() };
    v.panel_fill = hue().bg;
    v.window_fill = hue().card;
    v.window_stroke = Stroke::new(1., hue().line);
    v.window_corner_radius = rd(12).into();
    v.menu_corner_radius = rd(12).into();
    if look().surface == Surface::Hard {
        v.window_stroke = Stroke::new(2., hue().text)
    }
    v.selection.bg_fill = hue().tinted(0.42);
    v.selection.stroke = Stroke::new(1., hue().text);
    v.override_text_color = Some(hue().text);
    v.widgets.hovered.weak_bg_fill = hue().over(hue().card, 0.11);
    v.widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
    for w in [&mut v.widgets.hovered, &mut v.widgets.inactive, &mut v.widgets.active] {
        w.corner_radius = rd(8).into();
        w.bg_stroke = Stroke::NONE
    }
    ctx.set_theme(if hue().dark { Theme::Dark } else { Theme::Light });
    ctx.set_visuals(v);
    ctx.global_style_mut(|s| {
        s.text_styles.insert(TextStyle::Button, font(14.));
        s.text_styles.insert(TextStyle::Body, font(14.));
    });
    ctx.send_viewport_cmd(ViewportCommand::SetTheme(if hue().dark { SystemTheme::Dark } else { SystemTheme::Light }))
}

fn scaled(n: f32) -> f32 {
    n * SHAPE.get().1
}
pub fn font(n: f32) -> FontId {
    FontId::proportional(scaled(n))
}
pub fn bold(n: f32) -> FontId {
    FontId::new(scaled(n), FontFamily::Name("bold".into()))
}
pub fn title(n: f32) -> FontId {
    FontId::new(scaled(n), FontFamily::Name("title".into()))
}
// Cantos, tamanho das letras e maiúsculas do tema, lidos a cada desenho.
thread_local!(static SHAPE: std::cell::Cell<(f32, f32, bool)> = const { std::cell::Cell::new((1., 1., false)) });
/// Guarda as medidas do tema que todas as peças usam.
pub fn shape(l: &Look) {
    SHAPE.set((l.round as f32 / 100., l.letter as f32 / 100., l.caps))
}
/// Canto arredondado conforme o tema.
pub fn rd(k: u8) -> u8 {
    let s = SHAPE.get().0;
    // O que nasceu redondo, como a foto de um artista, só deixa de ser nos temas de canto reto.
    if k >= 40 && s >= 0.4 { k } else { (k as f32 * s).round().min(255.) as u8 }
}
pub fn r(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(pos2(x, y), vec2(w.max(1.), h.max(1.)))
}
pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    a.lerp_to_gamma(b, t.clamp(0., 1.))
}
pub fn fill(ui: &Ui, q: Rect, k: u8, c: Color32) {
    ui.painter().rect_filled(q, rd(k), c);
}
/// Contorno por dentro, com os cantos do tema.
pub fn edge(ui: &Ui, q: Rect, k: u8, s: Stroke) {
    ui.painter().rect_stroke(q, rd(k), s, StrokeKind::Inside);
}
/// Bolinha; vira quadradinho nos temas de canto reto.
pub fn dot(ui: &Ui, p: Pos2, rad: f32, c: Color32) {
    if SHAPE.get().0 < 0.3 {
        fill(ui, Rect::from_center_size(p, Vec2::splat(rad * 2.)), rad as u8, c)
    } else {
        ui.painter().circle_filled(p, rad, c);
    }
}
pub fn shadow(ui: &Ui, q: Rect, k: u8, down: i8, blur: u8, color: Color32) {
    if look().surface == Surface::Hard {
        // Sombra chapada, como num cartaz recortado.
        let off = (down as f32 * 0.7).clamp(3., 9.);
        fill(ui, q.translate(Vec2::splat(off)), k, hue().text);
        ui.painter().rect_stroke(q, rd(k), Stroke::new(2., hue().text), StrokeKind::Outside);
        return;
    }
    ui.painter().add(epaint::Shadow { offset: [0, down], blur, spread: 0, color }.as_shape(q, rd(k)));
}
/// Cartão com o acabamento do tema.
pub fn card(ui: &Ui, q: Rect, k: u8, c: Color32) {
    let h = hue();
    match look().surface {
        Surface::Flat => fill(ui, q, k, c),
        Surface::Line => {
            fill(ui, q, k, c.gamma_multiply(0.4));
            edge(ui, q, k, Stroke::new(1., h.line))
        }
        Surface::Glass => {
            fill(ui, q, k, c.gamma_multiply(if h.dark { 0.5 } else { 0.62 }));
            edge(ui, q, k, Stroke::new(1., h.veil(if h.dark { 26. } else { 16. })))
        }
        Surface::Hard => {
            fill(ui, q.translate(vec2(3., 3.)), k, h.text);
            fill(ui, q, k, c);
            edge(ui, q, k, Stroke::new(2., h.text))
        }
        Surface::Soft => {
            relief(ui, q, k, 3);
            fill(ui, q, k, c)
        }
    }
}
/// Luz em cima e sombra embaixo, como uma peça de aparelho.
fn relief(ui: &Ui, q: Rect, k: u8, n: i8) {
    let h = hue();
    let light = if h.dark { Color32::from_white_alpha(16) } else { Color32::from_white_alpha(190) };
    let dark = Color32::from_black_alpha(if h.dark { 120 } else { 44 });
    for (o, c) in [(-n, light), (n, dark)] {
        ui.painter().add(epaint::Shadow { offset: [o / 2, o], blur: n as u8 * 2, spread: 0, color: c }.as_shape(q, rd(k)));
    }
}
/// Fundo do menu e da barra da música. `over`: o tema tem um fundo que aparece através deles.
pub fn pane(ui: &Ui, q: Rect, k: u8, over: bool) {
    let h = hue();
    match look().surface {
        Surface::Glass => {
            fill(ui, q, k, h.side.gamma_multiply(if over { 0.58 } else { 0.9 }));
            if k > 0 {
                edge(ui, q, k, Stroke::new(1., h.veil(26.)))
            }
        }
        Surface::Hard => {
            if k > 0 {
                fill(ui, q.translate(vec2(5., 5.)), k, h.text)
            }
            fill(ui, q, k, h.side);
            edge(ui, q, k, Stroke::new(2., h.text))
        }
        Surface::Line => {
            fill(ui, q, k, h.side.gamma_multiply(if over { 0.8 } else { 1. }));
            if k > 0 {
                edge(ui, q, k, Stroke::new(1.5, h.line))
            }
        }
        _ => {
            if k > 0 {
                ui.painter().add(epaint::Shadow { offset: [0, 8], blur: 28, spread: 0, color: h.shade(130) }.as_shape(q, rd(k)));
            }
            fill(ui, q, k, h.side.gamma_multiply(if over { 0.82 } else { 1. }))
        }
    }
}
fn cased(s: &str, f: &FontId) -> String {
    if SHAPE.get().2 && f.family == FontFamily::Name("title".into()) { s.to_uppercase() } else { s.to_owned() }
}
fn one_line(s: &str, f: &FontId) -> String {
    cased(s, f).replace(['\r', '\n'], " ")
}
/// Título que diminui até caber em `rows` linhas de largura `w`. Devolve a altura; com `up`, `y` é a base.
#[allow(clippy::too_many_arguments)]
pub fn headline(ui: &Ui, x: f32, y: f32, w: f32, s: &str, big: f32, rows: usize, c: Color32, up: bool) -> f32 {
    let mut n = big;
    let g = loop {
        let f = title(n);
        let mut j = egui::text::LayoutJob::simple(one_line(s, &f), f, c, w.max(60.));
        j.wrap.max_rows = rows;
        let g = ui.painter().layout_job(j);
        if n < 20. || !g.elided && g.size().x <= w {
            break g;
        }
        n *= 0.88
    };
    let h = g.size().y;
    ui.painter().galley(pos2(x, if up { y - h } else { y }), g, c);
    h
}
/// Texto em uma linha, cortado com reticências. Devolve a largura usada.
pub fn text(ui: &Ui, x: f32, y: f32, w: f32, s: &str, f: FontId, c: Color32) -> f32 {
    let mut j = egui::text::LayoutJob::simple_singleline(one_line(s, &f), f, c);
    j.wrap.max_width = w.max(1.);
    j.wrap.max_rows = 1;
    j.wrap.break_anywhere = true;
    let g = ui.painter().layout_job(j);
    let size = g.size();
    ui.painter().galley(pos2(x, y - size.y / 2.), g, c);
    size.x
}
pub fn centered(ui: &Ui, x: f32, y: f32, w: f32, s: &str, f: FontId, c: Color32) {
    let mut j = egui::text::LayoutJob::simple_singleline(one_line(s, &f), f, c);
    j.wrap.max_width = w.max(1.);
    j.wrap.max_rows = 1;
    j.wrap.break_anywhere = true;
    let g = ui.painter().layout_job(j);
    ui.painter().galley(pos2(x - g.size().x / 2., y - g.size().y / 2.), g, c);
}
/// Parágrafo com quebra de linha. Devolve a altura.
pub fn para(ui: &Ui, x: f32, y: f32, w: f32, s: &str, n: f32, c: Color32) -> f32 {
    let g = ui.painter().layout(s.to_owned(), font(n), c, w);
    let h = g.size().y;
    ui.painter().galley(pos2(x, y), g, c);
    h
}
pub fn icon(ui: &Ui, p: Pos2, s: &str, n: f32, c: Color32) {
    if s == ic::PAUSE {
        let (w, h) = (n * 0.26, n * 0.84);
        for x in [-0.24, 0.24] {
            ui.painter().rect_filled(Rect::from_center_size(p + vec2(n * x, 0.), vec2(w, h)), (w * 0.3) as u8, c);
        }
        return;
    }
    ui.painter().text(p, Align2::CENTER_CENTER, s, FontId::new(n, FontFamily::Name("icons".into())), c);
}
/// Área clicável com foco de teclado e nome para leitores de tela.
pub fn hit(ui: &Ui, q: Rect, name: &str, key: impl std::hash::Hash) -> Response {
    let a = ui.interact(q, ui.scope_id().with(Id::unique((name, egui::util::hash(key)))), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
    a.widget_info(|| WidgetInfo::labeled(Role::Button, true, name));
    if a.has_focus() {
        ui.painter().rect_stroke(q.expand(1.), rd(10), Stroke::new(2., hue().ember), StrokeKind::Outside);
    }
    a
}
pub fn hover(ui: &Ui, a: &Response) -> f32 {
    ui.ctx().animate_bool_with_time(a.id.with("h"), a.hovered(), 0.12)
}
pub fn pill(ui: &Ui, q: Rect, s: &str, on: bool) -> bool {
    let a = hit(ui, q, s, (q.left() as i32, q.top() as i32));
    let k = hover(ui, &a);
    let (bg, fg) = if on { (mix(hue().ember, Color32::WHITE, 0.2 * k), hue().ink) } else { (mix(hue().card, hue().over(hue().card, 0.153), k), hue().text) };
    let round = (q.height() / 2.) as u8;
    match look().surface {
        Surface::Flat => fill(ui, q, round, bg),
        Surface::Soft => {
            relief(ui, q, round, 2);
            fill(ui, q, round, bg)
        }
        Surface::Line if !on => {
            fill(ui, q, round, hue().veil(16. * k));
            edge(ui, q, round, Stroke::new(1., mix(hue().line, hue().sub, 0.35 + 0.65 * k)))
        }
        Surface::Glass if !on => {
            fill(ui, q, round, bg.gamma_multiply(0.55));
            edge(ui, q, round, Stroke::new(1., hue().veil(24.)))
        }
        Surface::Hard => {
            fill(ui, q, round, bg);
            edge(ui, q, round, Stroke::new(2., hue().text))
        }
        _ => fill(ui, q, round, bg),
    }
    centered(ui, q.center().x, q.center().y - 0.5, q.width() - 12., s, bold(13.5), fg);
    a.clicked()
}
/// Largura confortável para uma pílula com este texto.
pub fn pill_w(ui: &Ui, s: &str) -> f32 {
    ui.painter().layout_no_wrap(s.to_owned(), bold(13.5), hue().text).size().x + 32.
}
/// Sinal pequeno dentro de uma pílula.
pub fn step(ui: &Ui, p: Pos2, s: &str, hint: &str, enabled: bool) -> bool {
    if !enabled {
        centered(ui, p.x, p.y - 1., 30., s, bold(16.), hue().off());
        return false;
    }
    let a = hit(ui, Rect::from_center_size(p, vec2(34., 34.)), hint, (p.x as i32, p.y as i32)).on_hover_text(hint);
    let k = hover(ui, &a);
    dot(ui, p, 14., hue().veil(26. * k));
    centered(ui, p.x, p.y - 1., 30., s, bold(16.), mix(hue().sub, hue().text, 0.35 + 0.65 * k));
    a.clicked()
}
pub fn tool(ui: &Ui, p: Pos2, i: &str, hint: &str, on: bool, enabled: bool) -> bool {
    if !enabled {
        icon(ui, p, i, 16., hue().off());
        return false;
    }
    tool_hit(ui, p, i, hint, on).clicked()
}
/// O botão redondo, para quem precisa da resposta inteira.
pub fn tool_hit(ui: &Ui, p: Pos2, i: &str, hint: &str, on: bool) -> Response {
    let q = Rect::from_center_size(p, vec2(38., 38.));
    // O nome pode mudar com o tempo; o lugar, não.
    let a = hit(ui, q, hint, (p.x as i32, p.y as i32)).on_hover_text(hint);
    let k = hover(ui, &a);
    dot(ui, p, 19., hue().veil(20. * k));
    icon(ui, p, i, 16. + k, if on { hue().ember } else { mix(hue().sub, hue().text, 0.35 + 0.65 * k) });
    if on {
        ui.painter().circle_filled(p + vec2(0., 15.), 1.8, hue().ember);
    }
    a
}
pub fn play_button(ui: &Ui, p: Pos2, rad: f32, playing: bool, enabled: bool) -> bool {
    let q = Rect::from_center_size(p, Vec2::splat(rad * 2.));
    let name = if playing { tr("Pausar") } else { tr("Tocar") };
    if !enabled {
        ui.painter().circle_filled(p, rad, hue().card);
        icon(ui, p, ic::PLAY, rad * 0.75, hue().sub);
        return false;
    }
    let a = hit(ui, q, name, (p.x as i32, p.y as i32)).on_hover_text(name);
    let k = hover(ui, &a);
    let press = if a.is_pointer_button_down_on() { 0.94 } else { 1. };
    let (size, c) = (rad * (1. + 0.05 * k) * press, mix(hue().ember, Color32::WHITE, 0.25 * k));
    let mut ink = hue().ink;
    let mut big = 0.78;
    match look().button {
        Button::Round => {
            if look().surface == Surface::Soft {
                relief(ui, Rect::from_center_size(p, Vec2::splat(size * 1.9)), 255, 2)
            }
            ui.painter().circle_filled(p, size, c);
        }
        Button::Square => {
            let q = Rect::from_center_size(p, Vec2::splat(size * 1.86));
            match look().surface {
                Surface::Hard => fill(ui, q.translate(vec2(3., 3.)), 10, hue().text),
                Surface::Soft => relief(ui, q, 10, 2),
                _ => {}
            }
            fill(ui, q, 10, c);
            if look().surface == Surface::Hard {
                edge(ui, q, 10, Stroke::new(2., hue().text))
            }
        }
        // Por cima de uma capa, os dois leves ainda precisam de um fundo.
        Button::Ring => {
            ui.painter().circle_filled(p, size, mix(hue().bg, hue().ember, 0.12 + 0.2 * k).gamma_multiply(0.82));
            ui.painter().circle_stroke(p, size - 1., Stroke::new(2., c));
            ink = hue().ember
        }
        Button::Bare => {
            ui.painter().circle_filled(p, size, hue().bg.gamma_multiply(0.55 + 0.25 * k));
            ink = mix(hue().text, hue().ember, k);
            big = 1.05
        }
    }
    icon(ui, p + vec2(if playing { 0. } else { rad * 0.04 }, 0.), if playing { ic::PAUSE } else { ic::PLAY }, rad * big * press, ink);
    a.clicked()
}
pub fn switch(ui: &Ui, p: Pos2, on: bool, name: &str) -> bool {
    let q = Rect::from_center_size(p, vec2(46., 26.));
    let a = hit(ui, q.expand(6.), name, (p.x as i32, p.y as i32));
    a.widget_info(|| WidgetInfo::selected(Role::Switch, true, on, name));
    let k = ui.ctx().animate_bool_with_time(a.id, on, 0.14);
    fill(ui, q, 13, mix(hue().over(hue().bg, 0.215), hue().ember, k));
    if look().surface == Surface::Hard {
        edge(ui, q, 13, Stroke::new(2., hue().text))
    }
    dot(ui, pos2(q.left() + 13. + 20. * k, p.y), if look().surface == Surface::Hard { 7. } else { 9.5 }, mix(if hue().dark { hue().text } else { Color32::WHITE }, hue().ink, k));
    a.clicked()
}
pub fn check(ui: &Ui, q: Rect, on: bool) {
    ui.painter().rect(q, rd(6), if on { hue().ember } else { Color32::TRANSPARENT }, Stroke::new(1.5, if on { hue().ember } else { hue().sub }), StrokeKind::Inside);
    if on {
        icon(ui, q.center(), ic::CHECK, q.width() * 0.62, hue().ink)
    }
}
/// O mouse nas medidas de quem desenha: a página pode estar deslocada na janela.
pub fn pointer(ui: &Ui) -> Option<Pos2> {
    let p = ui.input(|i| i.pointer.latest_pos())?;
    Some(ui.ctx().layer_transform_from_global(ui.layer_id()).map_or(p, |t| t * p))
}
/// O trilho, com a parte cheia, no desenho do tema. Devolve onde ela termina.
fn track(ui: &Ui, q: Rect, v: f32, k: f32) -> f32 {
    let (back, front) = (hue().over(hue().bg, 0.23), mix(hue().text, hue().ember, 0.6 + 0.4 * k));
    let x = q.left() + q.width() * v;
    let y = q.center().y;
    match look().seek {
        Seek::Line | Seek::Thick => {
            let q = q.expand2(vec2(0., k + if look().seek == Seek::Thick { 3.5 } else { 0. }));
            let round = (q.height() / 2.).ceil().max(4.) as u8;
            fill(ui, q, round, back);
            if v > 0. {
                fill(ui, Rect::from_min_max(q.min, pos2(x, q.max.y)), round, front)
            }
            if look().surface == Surface::Hard {
                ui.painter().rect_stroke(q, rd(round), Stroke::new(2., hue().text), StrokeKind::Outside);
            }
        }
        Seek::Led => {
            let n = (q.width() / 9.).floor().max(4.);
            let step = q.width() / n;
            let lit = (v * n).ceil();
            for i in 0..n as usize {
                fill(ui, r(q.left() + i as f32 * step, y - 4.5 - k, step - 3., 9. + 2. * k), 1, if (i as f32) < lit && v > 0. { front } else { back })
            }
        }
        Seek::Wave => {
            ui.painter().hline(x..=q.right(), y, Stroke::new(3., back));
            let points: Vec<Pos2> = (0..=((x - q.left()) / 3.) as usize)
                .map(|i| {
                    let d = i as f32 * 3.;
                    // Nas pontas a onda se junta à linha.
                    let amp = (d / 14.).min((x - q.left() - d) / 14.).clamp(0., 1.) * (4. + k);
                    pos2(q.left() + d, y + (d * 0.32).sin() * amp)
                })
                .collect();
            if points.len() > 1 {
                ui.painter().add(Shape::line(points, Stroke::new(3., front)));
            }
        }
    }
    x
}
/// Só mostra quanto já foi, sem poder mexer.
pub fn progress(ui: &Ui, q: Rect, v: f32) {
    if look().seek == Seek::Line {
        fill(ui, q, 2, hue().line);
        if v > 0. {
            fill(ui, r(q.left(), q.top(), q.width() * v.clamp(0., 1.), q.height()), 2, hue().sub)
        }
    } else {
        track(ui, q, v.clamp(0., 1.), 0.);
    }
}
/// Barra de progresso ou volume. Devolve o valor escolhido ao soltar (ou durante, com `live`).
pub fn slider(ui: &Ui, q: Rect, v: f32, name: &str, live: bool) -> Option<f32> {
    let a = ui.interact(q.expand2(vec2(6., 10.)), ui.scope_id().with(name), Sense::click_and_drag()).on_hover_cursor(CursorIcon::PointingHand);
    a.widget_info(|| WidgetInfo::slider(true, v as f64, name));
    let at = a.interact_pointer_pos().or_else(|| pointer(ui)).map(|p| ((p.x - q.left()) / q.width()).clamp(0., 1.));
    let dragging = a.dragged() || a.drag_stopped();
    let shown = if dragging { at.unwrap_or(v) } else { v.clamp(0., 1.) };
    let k = ui.ctx().animate_bool_with_time(a.id.with("h"), a.hovered() || dragging, 0.12);
    let x = track(ui, q, shown, k);
    if k > 0. {
        dot(ui, pos2(x, q.center().y), 7. * k, hue().text);
    }
    if a.has_focus() {
        ui.painter().rect_stroke(q.expand(5.), rd(8), Stroke::new(1.5, hue().ember), StrokeKind::Outside);
        let d = ui.input(|i| i.key_pressed(Key::ArrowRight) as i32 - i.key_pressed(Key::ArrowLeft) as i32);
        if d != 0 {
            return Some((v + d as f32 * 0.04).clamp(0., 1.));
        }
    }
    if a.clicked() || a.drag_stopped() || live && a.dragged() { at } else { None }
}
/// A marca: cinco barras, como um medidor de som aceso.
pub fn mark(ui: &Ui, p: Pos2, size: f32, c: Color32) {
    for (i, h) in [0.42, 0.78, 1., 0.62, 0.34].iter().enumerate() {
        let w = size * 0.14;
        let hh = size * h;
        fill(ui, r(p.x + i as f32 * size * 0.215, p.y - hh / 2., w, hh), (w / 2.).max(1.) as u8, c)
    }
}
thread_local!(static AIR: std::cell::Cell<(f32, f32, u32)> = const { std::cell::Cell::new((0., 0., 28)) });
/// Batida da música, passeio da luz e intervalo entre quadros, em milésimos.
pub fn air(beat: f32, drift: f32, pace: u32) {
    AIR.set((beat, drift, pace))
}
/// Barrinhas animadas da faixa que está tocando.
pub fn bars(ui: &Ui, p: Pos2, t: f64, moving: bool, c: Color32) {
    if moving && ui.is_rect_visible(Rect::from_center_size(p, vec2(18., 18.))) {
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(AIR.get().2 as u64))
    }
    for i in 0..3 {
        let phase = t as f32 * (5. + i as f32) + i as f32 * 2.;
        let h = if moving { 5. + 10. * (0.5 + 0.5 * phase.sin()) } else { 5. };
        fill(ui, r(p.x - 8. + i as f32 * 6., p.y + 7. - h, 4., h), 1, c)
    }
}
/// Luz que desce do topo, com a cor da capa.
pub fn glow(ui: &Ui, q: Rect, c: Color32, strength: f32) {
    // Nos outros temas o fundo já está pintado na janela inteira.
    if !look().own_back() {
        shine(ui, q, c, strength * look().force as f32 / 60.)
    }
}
/// A mesma luz, sem perguntar ao tema.
pub fn shine(ui: &Ui, q: Rect, c: Color32, strength: f32) {
    let (beat, drift, _) = AIR.get();
    let base = hue();
    let (c, strength) = if base.dark { (c, strength) } else { (mix(c, Color32::WHITE, 0.35), strength * 0.8) };
    let strength = strength * (1. + 0.4 * beat);
    let mut m = Mesh::default();
    let (cols, rows) = (14, 10);
    for y in 0..=rows {
        for x in 0..=cols {
            let (u, v) = (x as f32 / cols as f32, y as f32 / rows as f32);
            let d = ((u - 0.28 - drift).powi(2) * 0.9 + (v * 0.95).powi(2)).sqrt();
            let k = (1. - d).max(0.).powf(1.7) * strength;
            m.colored_vertex(pos2(q.left() + q.width() * u, q.top() + q.height() * v), mix(base.bg, c, k.min(1.)));
        }
    }
    let n = cols as u32 + 1;
    for y in 0..rows as u32 {
        for x in 0..cols as u32 {
            let i = y * n + x;
            m.add_triangle(i, i + 1, i + n);
            m.add_triangle(i + 1, i + n + 1, i + n)
        }
    }
    ui.painter().add(Shape::mesh(m));
}
/// Luz que sai das beiradas do clipe. As cores vêm em volta, do canto de cima à esquerda: 5, 3, 5 e 3.
pub fn halo(ui: &Ui, q: Rect, colors: &[Color32; 16], reach: f32, strength: f32) {
    const RINGS: [f32; 6] = [0., 0.12, 0.28, 0.5, 0.75, 1.];
    let corners = [q.left_top(), q.right_top(), q.right_bottom(), q.left_bottom()];
    // Ponto de saída, direção e posição na volta. Nos cantos a luz abre em leque.
    let mut edge: Vec<(Pos2, Vec2, f32)> = vec![];
    let mut done = 0.;
    for (i, zones) in [5., 3., 5., 3.].into_iter().enumerate() {
        let (a, b) = (corners[i], corners[(i + 1) % 4]);
        let out = Vec2::angled(std::f32::consts::FRAC_PI_2 * (i as f32 - 1.));
        for k in 0..=15 {
            let k = k as f32 / 15.;
            edge.push((a.lerp(b, k), out, done + zones * k))
        }
        done += zones;
        for k in 1..8 {
            edge.push((b, Vec2::angled(std::f32::consts::FRAC_PI_2 * (i as f32 - 1. + k as f32 / 8.)), done))
        }
    }
    let n = edge.len() as u32;
    let mut m = Mesh::default();
    for ring in RINGS {
        for (p, out, at) in &edge {
            let (a, k) = ((at + 15.5) as usize % 16, (at + 0.5).fract());
            let c = mix(colors[a], colors[(a + 1) % 16], k);
            m.colored_vertex(*p + *out * reach * ring, c.gamma_multiply((1. - ring).powi(2) * strength));
        }
    }
    for y in 0..RINGS.len() as u32 - 1 {
        for x in 0..n {
            let (a, b) = (y * n + x, y * n + (x + 1) % n);
            m.add_triangle(a, b, a + n);
            m.add_triangle(b, b + n, a + n)
        }
    }
    ui.painter().add(Shape::mesh(m));
}
/// Cor própria de um nome, usada quando falta a capa.
pub fn own_color(name: &str) -> Color32 {
    ecolor::HsvaGamma { h: (egui::util::hash(name) % 360) as f32 / 360., s: 0.48, v: 0.82, a: 1. }.into()
}
/// Capa, ou um desenho com a inicial quando não existe imagem.
pub fn art(ui: &Ui, q: Rect, tex: Option<(TextureId, Vec2)>, k: u8, name: &str) {
    if let Some((id, size)) = tex {
        egui::Image::from_texture((id, size)).corner_radius(rd(k)).paint_at(ui, q);
        return;
    }
    let c = own_color(name);
    fill(ui, q, k, mix(hue().bg, c, 0.42));
    let b = mix(hue().bg, c, 0.95);
    let letter: String = name.chars().find(|c| c.is_alphanumeric()).map(|c| c.to_uppercase().collect()).unwrap_or_else(|| "♪".into());
    ui.painter().with_clip_rect(q.intersect(ui.clip_rect())).text(q.center(), Align2::CENTER_CENTER, letter, title(q.height() * 0.46), b);
}
pub fn time(s: f32) -> String {
    let s = s.max(0.) as u32;
    if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) }
}
pub fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}
