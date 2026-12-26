//! Pinturas dos temas: fundos, o que flutua, texturas, medidores e as peças da tela da música.
use crate::{
    covers::DOTS,
    design::{centered, fill, font, icon, mix, r, title},
    look::{Air, Back, Grain, Look, Meter},
    theme::{calm, hue},
};
use egui::{epaint::Mesh, *};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// Número fixo de 0 a 1 para cada item: as partículas não precisam ser guardadas.
fn chance(i: usize, salt: u32) -> f32 {
    let mut x = (i as u32).wrapping_mul(0x9e37_79b9) ^ salt.wrapping_mul(0x85eb_ca6b);
    x = (x ^ (x >> 15)).wrapping_mul(0x2c1b_3c6d);
    x = (x ^ (x >> 12)).wrapping_mul(0x297a_2d39);
    (x ^ (x >> 15)) as f32 / u32::MAX as f32
}
/// Malha com uma cor por ponto; a placa mistura o caminho entre eles.
pub fn cloth(ui: &Ui, q: Rect, cols: usize, rows: usize, f: impl Fn(f32, f32) -> Color32) {
    let mut m = Mesh::default();
    for y in 0..=rows {
        for x in 0..=cols {
            let (u, v) = (x as f32 / cols as f32, y as f32 / rows as f32);
            m.colored_vertex(pos2(q.left() + q.width() * u, q.top() + q.height() * v), f(u, v))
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

/// Passagem de uma cor a outra, de cima para baixo.
pub fn shade(ui: &Ui, q: Rect, a: Color32, b: Color32) {
    cloth(ui, q, 1, 1, |_, y| if y == 0. { a } else { b })
}
/// E da esquerda para a direita.
pub fn shade_side(ui: &Ui, q: Rect, a: Color32, b: Color32) {
    cloth(ui, q, 1, 1, |x, _| if x == 0. { a } else { b })
}

/// Lado da versão bem borrada da capa.
pub const WALL: usize = 6;
pub type Wall = [Color32; WALL * WALL];
/// Borra a capa e deixa cada cor num tom que não atrapalha a leitura.
pub fn wall(soft: Option<&[Color32]>, tint: Color32, force: f32) -> Wall {
    let bg = hue().bg;
    std::array::from_fn(|i| {
        let (x, y) = (i % WALL, i / WALL);
        let k = DOTS / WALL;
        let c = match soft {
            Some(s) if s.len() == DOTS * DOTS => {
                let mut sum = [0u32; 3];
                for yy in 0..k {
                    for xx in 0..k {
                        let c = s[(y * k + yy) * DOTS + x * k + xx];
                        for (s, v) in sum.iter_mut().zip([c.r(), c.g(), c.b()]) {
                            *s += v as u32
                        }
                    }
                }
                let [r, g, b] = sum.map(|v| (v / (k * k) as u32) as u8);
                // Um pouco da cor viva evita um fundo lamacento.
                mix(Color32::from_rgb(r, g, b), tint, 0.25)
            }
            _ => mix(bg, tint, 0.5 - 0.06 * y as f32),
        };
        calm(mix(bg, c, force))
    })
}
fn sample(w: &Wall, u: f32, v: f32) -> Color32 {
    let ease = |t: f32| t * t * (3. - 2. * t);
    let at = |t: f32| {
        let t = t.clamp(0., 1.) * (WALL - 1) as f32;
        let i = (t as usize).min(WALL - 2);
        (i, ease(t - i as f32))
    };
    let ((x, kx), (y, ky)) = (at(u), at(v));
    let row = |y: usize| mix(w[y * WALL + x], w[y * WALL + x + 1], kx);
    mix(row(y), row(y + 1), ky)
}

pub struct View<'a> {
    pub wall: &'a Wall,
    pub tint: Color32,
    /// Segundos de movimento; parado, o fundo é uma foto.
    pub time: f32,
    pub beat: f32,
    /// Brilho das estrelas: mais fraco atrás de listas e textos.
    pub stars: f32,
    /// Imagem da pessoa: textura, tamanho e quanto o fundo a cobre.
    pub picture: Option<(TextureId, Vec2, f32)>,
}
pub fn back(ui: &Ui, q: Rect, l: &Look, v: &View) {
    let h = hue();
    let force = l.force as f32 / 100.;
    let t = v.time;
    let lit = force * (1. + 0.25 * v.beat);
    match l.back {
        Back::Glow | Back::Plain => {}
        Back::Cover => cloth(ui, q, 30, 20, |x, y| sample(v.wall, x + 0.09 * (t * 0.21 + y * 3.).sin(), y + 0.09 * (t * 0.17 + x * 3.).cos())),
        Back::Fade => {
            let (a, b) = (calm(mix(h.bg, h.ember, 0.42 * lit)), calm(mix(h.bg, v.tint, 0.5 * lit)));
            cloth(ui, q, 12, 10, |x, y| {
                let k = ((1. - x) * 0.45 + (1. - y) * 0.55).powi(2);
                mix(mix(h.bg, b, k), a, ((x + y) * 0.5).powi(4))
            })
        }
        Back::Aurora => {
            let turned = |c: Color32, by: f32| {
                let mut x = ecolor::HsvaGamma::from(c);
                x.h = (x.h + by).rem_euclid(1.);
                x.s = x.s.max(0.45);
                Color32::from(x)
            };
            let blobs = [(v.tint, 0.2, 0.15, 0.11), (h.ember, 0.8, 0.25, 0.14), (turned(h.ember, 0.16), 0.55, 0.9, 0.09), (turned(v.tint, -0.14), 0.1, 0.85, 0.12)]
                .map(|(c, x, y, s)| (calm(mix(h.bg, c, 0.75 * lit)), x + 0.13 * (t * s * 2.1 + y * 9.).sin(), y + 0.12 * (t * s * 1.7 + x * 7.).cos()));
            cloth(ui, q, 28, 18, |x, y| {
                blobs.iter().fold(h.bg, |c, (b, bx, by)| {
                    let d = (x - bx).powi(2) * 1.6 + (y - by).powi(2);
                    mix(c, *b, (-d * 7.).exp() * 0.95)
                })
            })
        }
        Back::Grid => grid(ui, q, t, lit),
        Back::Space => space(ui, q, v, lit),
        Back::Rays => {
            let c = calm(mix(h.bg, h.ember, 0.34 * lit));
            let (p, far) = (pos2(q.center().x, q.bottom() + q.height() * 0.1), q.size().length() * 1.2);
            let n = 22;
            let mut m = Mesh::default();
            for i in 0..n {
                let a = TAU * i as f32 / n as f32 + t * 0.05;
                let at = m.vertices.len() as u32;
                m.colored_vertex(p, c);
                m.colored_vertex(p + Vec2::angled(a) * far, c.gamma_multiply(0.4));
                m.colored_vertex(p + Vec2::angled(a + PI / n as f32) * far, c.gamma_multiply(0.4));
                m.add_triangle(at, at + 1, at + 2)
            }
            ui.painter().add(Shape::mesh(m));
        }
        Back::Picture => {
            if let Some((id, size, veil)) = v.picture {
                picture(ui, q, id, size, Color32::WHITE);
                ui.painter().rect_filled(q, 0, h.bg.gamma_multiply(veil));
            }
        }
    }
}
/// Imagem que cobre a área inteira, cortando o que sobra.
pub fn picture(ui: &Ui, q: Rect, id: TextureId, size: Vec2, c: Color32) {
    let k = (q.width() / size.x).max(q.height() / size.y);
    let uv = Rect::from_center_size(pos2(0.5, 0.5), q.size() / (size * k));
    ui.painter().image(id, q, uv, c);
}
/// Reflexo de vidro na diagonal.
pub fn gleam(ui: &Ui, q: Rect) {
    let mut m = Mesh::default();
    let at = |x: f32, y: f32| q.min + vec2(q.width() * x, q.height() * y);
    for (p, a) in [(at(0.2, 0.), 34), (at(0.52, 0.), 14), (at(0., 0.62), 5), (at(0., 0.24), 16)] {
        m.colored_vertex(p, Color32::from_white_alpha(a))
    }
    m.add_triangle(0, 1, 2);
    m.add_triangle(0, 2, 3);
    ui.painter().add(Shape::mesh(m));
}
/// Quanto do fundo precisa cobrir a imagem para as letras continuarem fáceis de ler.
pub fn veil(soft: &[Color32], force: f32) -> f32 {
    let h = hue();
    let least = 0.92 - 0.6 * force;
    (0..=20)
        .map(|k| least + (0.94 - least) * k as f32 / 20.)
        .find(|k| {
            soft.iter().all(|c| {
                let x = mix(*c, h.bg, *k);
                crate::theme::contrast(h.text, x) >= 4.5 && crate::theme::contrast(h.sub, x) >= 3.6
            })
        })
        .unwrap_or(0.94)
}
fn grid(ui: &Ui, q: Rect, t: f32, lit: f32) {
    let h = hue();
    let line = q.top() + q.height() * 0.62;
    let (glow, deep) = (calm(mix(h.bg, h.ember, 0.42 * lit)), calm(mix(h.bg, h.line, 0.6 * lit)));
    let sky = Rect::from_min_max(q.min, pos2(q.right(), line));
    cloth(ui, sky, 2, 10, |_, y| mix(h.bg, mix(deep, glow, y), y * y));
    cloth(ui, Rect::from_min_max(pos2(q.left(), line), q.max), 2, 6, |_, y| mix(deep, h.bg, (y * 1.6).min(1.)));
    // O sol cortado em faixas, mais apagado que o de um pôster para não brigar com as letras.
    let (p, rad) = (pos2(q.left() + q.width() * 0.72, line - q.height() * 0.05), q.height() * 0.23);
    let warm = calm(mix(h.bg, mix(h.ember, Color32::from_rgb(255, 150, 70), 0.22), 0.6 * lit));
    let steps = 44;
    for i in 0..steps {
        let (a, b) = (-rad + 2. * rad * i as f32 / steps as f32, -rad + 2. * rad * (i + 1) as f32 / steps as f32);
        let k = i as f32 / steps as f32;
        if p.y + b > line || k > 0.42 && ((k * 22.) % 2.) < (k - 0.3) * 1.9 {
            continue;
        }
        let half = |y: f32| (rad * rad - y * y).max(0.).sqrt();
        let c = mix(warm, glow, k);
        ui.painter().add(Shape::convex_polygon(vec![pos2(p.x - half(a), p.y + a), pos2(p.x + half(a), p.y + a), pos2(p.x + half(b), p.y + b), pos2(p.x - half(b), p.y + b)], c, Stroke::NONE));
    }
    let c = calm(mix(h.bg, h.ember, 0.62 * lit));
    let depth = q.bottom() - line;
    for i in 0..14 {
        let k = ((i as f32 + (t * 0.35).fract()) / 14.).powf(2.4);
        ui.painter().hline(q.x_range(), line + depth * k, Stroke::new(1. + k, c.gamma_multiply(0.25 + 0.75 * k)));
    }
    for i in -16..=16 {
        let x = q.center().x + i as f32 * q.width() * 0.028;
        let far = q.center().x + i as f32 * q.width() * 0.17;
        ui.painter().line_segment([pos2(x, line), pos2(far, q.bottom())], Stroke::new(1., c.gamma_multiply(0.55)));
    }
    ui.painter().hline(q.x_range(), line, Stroke::new(1.5, c));
}

/// Céu fundo: duas nuvens de cor bem fracas e estrelas em três distâncias.
fn space(ui: &Ui, q: Rect, v: &View, lit: f32) {
    let (h, t) = (hue(), v.time);
    let cold = Color32::from_rgb(70, 92, 210);
    let clouds = [(cold, 0.16, 0.2, 5.), (v.tint, 0.86, 0.72, 6.), (h.ember, 0.62, 0.04, 9.)].map(|(c, x, y, k)| (calm(mix(h.bg, c, 0.36 * lit)), x + 0.03 * (t * 0.05 + y * 9.).sin(), y + 0.03 * (t * 0.04 + x * 7.).cos(), k));
    cloth(ui, q, 28, 18, |x, y| {
        // Um pouco de desenho nas beiradas, para não parecer uma bola de luz.
        let wave = 0.05 * (x * 9. + y * 5.).sin() + 0.04 * (y * 13. - x * 6.).cos();
        clouds.iter().fold(h.bg, |c, (b, bx, by, k)| mix(c, *b, (-((x - bx + wave).powi(2) * 1.5 + (y - by - wave).powi(2)) * k).exp()))
    });
    let p = ui.painter();
    let light = if h.dark { [Color32::WHITE, Color32::from_rgb(190, 208, 255), Color32::from_rgb(255, 224, 190)] } else { [h.text; 3] };
    for i in 0..210 {
        let (a, b, c) = (chance(i, 21), chance(i, 22), chance(i, 23));
        let near = (i % 3 + 1) as f32;
        let at = pos2(q.left() + q.width() * (a + t * 0.0009 * near).fract(), q.top() + q.height() * b);
        let shine = 0.5 + 0.5 * (t * (0.5 + c) + a * 40.).sin();
        let c0 = light[i % 7 % 3];
        if i % 29 == 0 {
            // As poucas grandes têm brilho em cruz.
            let long = 4. + 4. * shine;
            for d in [vec2(long, 0.), vec2(0., long)] {
                p.line_segment([at - d, at + d], Stroke::new(1., c0.gamma_multiply(v.stars * (0.12 + 0.18 * shine))));
            }
            p.circle_filled(at, 1.7, c0.gamma_multiply(0.65 * v.stars));
        } else {
            p.circle_filled(at, 0.45 + 0.32 * near * c, c0.gamma_multiply(v.stars * (0.14 + 0.13 * near * shine)));
        }
    }
}
/// Risco de luz com a cauda sumindo. `to`: direção.
fn comet(ui: &Ui, head: Pos2, to: Vec2, long: f32, a: f32) {
    let c = if hue().dark { Color32::WHITE } else { hue().text };
    let side = to.rot90() * 1.3;
    let mut m = Mesh::default();
    m.colored_vertex(head + side, c.gamma_multiply(a));
    m.colored_vertex(head - side, c.gamma_multiply(a));
    m.colored_vertex(head - to * long, Color32::TRANSPARENT);
    m.add_triangle(0, 1, 2);
    ui.painter().add(Shape::mesh(m));
    ui.painter().circle_filled(head, 1.7, c.gamma_multiply(a));
}

/// Onde está cada bolha. As que a pessoa estourou recomeçam de baixo, na hora anotada em `born`.
fn bubble(q: Rect, i: usize, t: f32, born: &Born) -> (Pos2, f32) {
    let (a, b, c) = (chance(i, 1), chance(i, 2), chance(i, 3));
    let pace = 0.022 * (0.5 + c);
    let run = match born.get(&i) {
        Some(at) => ((t - at) * pace).max(0.).fract(),
        None => (b + t * pace).fract(),
    };
    (pos2(q.left() + q.width() * (a + 0.02 * (t * 0.6 + b * TAU).sin()).rem_euclid(1.), q.bottom() + 30. - (q.height() + 60.) * run), 5. + 17. * c * c)
}
pub type Born = std::collections::HashMap<usize, f32>;
/// A bolha embaixo do ponteiro: número, lugar e raio.
pub fn touched(q: Rect, l: &Look, t: f32, born: &Born, at: Pos2) -> Option<(usize, Pos2, f32)> {
    // As pequenas têm uma folga, para não exigir mira.
    (0..l.amount as usize).map(|i| (i, bubble(q, i, t, born))).filter(|(_, (p, rad))| p.distance(at) <= rad.max(11.) + 3.).min_by(|a, b| a.1.0.distance(at).total_cmp(&b.1.0.distance(at))).map(|(i, (p, rad))| (i, p, rad))
}
/// O que o clique solta: a bolha estourando em gotas ou uma estrela cadente. `k` de 0 a 1.
pub fn burst(ui: &Ui, at: Pos2, rad: f32, star: bool, k: f32) {
    let (h, p) = (hue(), ui.painter());
    let (out, left) = (1. - (1. - k).powi(3), 1. - k);
    if star {
        let to = Vec2::angled(0.42 + 0.5 * chance(at.x as usize, 31)) * if (at.x as usize).is_multiple_of(2) { vec2(1., 1.) } else { vec2(-1., 1.) };
        comet(ui, at + to * 460. * out, to, 150. * (k * 6.).min(1.) * left + 8., left);
        for i in 0..7 {
            p.circle_filled(at + Vec2::angled(TAU * chance(i, 32)) * 22. * out, 1.6 * left, h.ember.gamma_multiply(left));
        }
        return;
    }
    p.circle_stroke(at, rad * (1. + 0.55 * out), Stroke::new(2.2 * left, h.ember.gamma_multiply(0.7 * left)));
    let n = 9 + (rad * 0.3) as usize;
    for i in 0..n {
        let (a, b) = (chance(i, 33), chance(i + at.x as usize, 34));
        let to = Vec2::angled(TAU * (i as f32 + 0.7 * a) / n as f32);
        let drop = at + to * rad * (1. + (0.7 + 1.5 * b) * out) + vec2(0., 34. * k * k);
        p.circle_filled(drop, (rad * (0.08 + 0.1 * a)).max(1.3) * (0.35 + 0.65 * left), h.ember.gamma_multiply(0.8 * left));
    }
}

/// `born`: bolhas que recomeçaram; `near`: a que está embaixo do ponteiro.
pub fn air(ui: &Ui, q: Rect, l: &Look, t: f32, beat: f32, born: &Born, near: Option<usize>) {
    let h = hue();
    let n = l.amount as usize;
    let p = ui.painter();
    let veil = |a: f32| if h.dark { Color32::WHITE } else { h.text }.gamma_multiply(a);
    for i in 0..n {
        let (a, b, c) = (chance(i, 1), chance(i, 2), chance(i, 3));
        // Cada uma anda no seu passo e volta pelo outro lado.
        let run = |speed: f32| (b + t * speed * (0.5 + c)).rem_euclid(1.);
        match l.air {
            Air::None => return,
            Air::Dust => {
                let at = pos2(q.left() + q.width() * (a + 0.03 * (t * 0.3 + b * TAU).sin()).rem_euclid(1.), q.top() + q.height() * (1. - run(0.012)));
                p.circle_filled(at, 1. + 1.4 * c, veil(0.1 + 0.18 * (0.5 + 0.5 * (t * 0.7 + a * TAU).sin())));
            }
            Air::Stars => {
                let at = pos2(q.left() + q.width() * a, q.top() + q.height() * b * 0.62);
                p.circle_filled(at, 0.7 + c, veil(0.16 + 0.34 * (0.5 + 0.5 * (t * (0.6 + c) + a * 40.).sin())));
            }
            Air::Snow => {
                let at = pos2(q.left() + q.width() * (a + 0.02 * (t * 0.8 + b * TAU).sin()).rem_euclid(1.), q.top() + q.height() * run(0.05));
                p.circle_filled(at, 1.2 + 1.8 * c, if h.dark { veil(0.34) } else { h.sub.gamma_multiply(0.3) });
            }
            Air::Embers => {
                let y = run(0.06);
                let at = pos2(q.left() + q.width() * (a + 0.03 * (t * 1.3 + c * TAU).sin()).rem_euclid(1.), q.bottom() - q.height() * y);
                p.circle_filled(at, 1. + 1.5 * c, h.ember.gamma_multiply((1. - y) * 0.6));
            }
            Air::Bubbles => {
                let (at, rad) = bubble(q, i, t, born);
                let lit = if near == Some(i) { 2. } else { 1. };
                p.circle(at, rad, h.ember.gamma_multiply(0.08 * lit), Stroke::new(1. + 0.4 * lit, h.ember.gamma_multiply(0.3 * lit)));
                p.circle_filled(at - Vec2::splat(rad * 0.35), rad * 0.14, Color32::from_white_alpha(110));
            }
            Air::Comets => {
                // Poucos de cada vez: cada um passa um instante e some por um bom tempo.
                if i % 6 != 0 {
                    continue;
                }
                let turn = b + t / (7. + 9. * c);
                let (lap, k) = (turn.floor() as u32, turn.fract() / 0.1);
                if k < 1. {
                    let (x, y, d) = (chance(i, 40 + lap), chance(i, 900 + lap), chance(i, 1700 + lap));
                    let to = Vec2::angled(0.35 + 0.35 * d) * if d > 0.5 { vec2(-1., 1.) } else { vec2(1., 1.) };
                    comet(ui, q.min + vec2(x * q.width(), y * q.height() * 0.6) + to * 420. * k, to, 130., 0.6 * (k * PI).sin())
                }
            }
            Air::Rain => {
                let at = pos2(q.left() + q.width() * a, q.top() - 20. + (q.height() + 40.) * run(0.55));
                p.line_segment([at, at + vec2(-1.5, 10. + 9. * c)], Stroke::new(1., veil(0.16)));
            }
            Air::Confetti => {
                let at = pos2(q.left() + q.width() * (a + 0.02 * (t + b * TAU).sin()).rem_euclid(1.), q.top() + q.height() * run(0.045));
                let mut x = ecolor::HsvaGamma::from(h.ember);
                x.h = (x.h + (i % 4) as f32 * 0.21).fract();
                let (turn, s) = (Vec2::angled(t * (1. + c) + a * TAU), 3. + 3. * c);
                let side = turn.rot90() * 0.5;
                p.add(Shape::convex_polygon([turn + side, turn - side, -turn - side, -turn + side].map(|v| at + v * s * (1. + 0.3 * beat)).to_vec(), Color32::from(x).gamma_multiply(0.42), Stroke::NONE));
            }
        }
    }
}

/// Desenho da textura, que se repete na janela inteira. Devolve a imagem e o lado de cada repetição.
pub fn grain(g: Grain) -> (ColorImage, Vec2) {
    let (w, h) = match g {
        Grain::Scan => (2, 3),
        Grain::Dots => (12, 12),
        Grain::Metal => (256, 96),
        _ => (128, 128),
    };
    let dark = hue().dark;
    let shade = |v: f32, a: f32| if v > 0.5 { Color32::from_white_alpha(((v - 0.5) * 2. * a) as u8) } else { Color32::from_black_alpha(((0.5 - v) * 2. * a) as u8) };
    let pixels = (0..w * h)
        .map(|i| {
            let (x, y) = (i % w, i / w);
            match g {
                Grain::Scan => {
                    if y == 2 {
                        Color32::from_black_alpha(if dark { 70 } else { 18 })
                    } else {
                        Color32::TRANSPARENT
                    }
                }
                Grain::Dots => {
                    let d = (vec2(x as f32, y as f32) - Vec2::splat(5.5)).length();
                    hue().text.gamma_multiply(((1.9 - d).clamp(0., 1.)) * if dark { 0.09 } else { 0.13 })
                }
                Grain::Metal => {
                    // Riscos compridos: a mesma linha muda pouco de ponto a ponto.
                    let long = (0..6).map(|k| chance(y * 97 + (x + k * 9) % w / 14, 5)).sum::<f32>() / 6.;
                    shade(0.5 + (long - 0.5) * 1.6, if dark { 20. } else { 34. })
                }
                _ => shade(chance(i, 9) * 0.6 + chance(i / 3, 7) * 0.4, if dark { 14. } else { 24. }),
            }
        })
        .collect();
    (ColorImage::new([w, h], pixels), vec2(w as f32, h as f32))
}
pub fn cover_with(p: &Painter, q: Rect, id: TextureId, side: Vec2) {
    let mut m = Mesh::with_texture(id);
    m.add_rect_with_uv(q, Rect::from_min_size(pos2(0., 0.), q.size() / side), Color32::WHITE);
    p.add(Shape::mesh(m));
}

/// Medidor na faixa de baixo da página. `v`: faixas do grave ao agudo ou, no YouTube, o volume dos últimos instantes.
pub fn meter(ui: &Ui, q: Rect, m: Meter, v: &[f32]) {
    let c = hue().ember;
    let step = q.width() / v.len().max(1) as f32;
    let low = |k: f32| calm(mix(hue().bg, c, k));
    match m {
        Meter::None => {}
        Meter::Bars | Meter::Mirror => {
            for (i, x) in v.iter().enumerate() {
                let hh = (q.height() * x).max(2.);
                let w = (step - 3.).max(1.5);
                let x = q.left() + i as f32 * step + 1.5;
                if m == Meter::Bars { fill(ui, r(x, q.bottom() - hh, w, hh), 3, low(0.55)) } else { fill(ui, r(x, q.center().y - hh / 2., w, hh), 4, low(0.6)) }
            }
        }
        Meter::Wave => {
            let edge: Vec<Pos2> = v.iter().enumerate().map(|(i, x)| pos2(q.left() + (i as f32 + 0.5) * step, q.bottom() - q.height() * x)).collect();
            let mut m = Mesh::default();
            for (i, p) in edge.iter().enumerate() {
                m.colored_vertex(*p, low(0.5));
                m.colored_vertex(pos2(p.x, q.bottom()), low(0.12));
                if i > 0 {
                    let k = i as u32 * 2;
                    m.add_triangle(k - 2, k - 1, k);
                    m.add_triangle(k - 1, k + 1, k)
                }
            }
            ui.painter().add(Shape::mesh(m));
            ui.painter().add(Shape::line(edge, Stroke::new(2., low(0.8))));
        }
        Meter::Led => {
            let rows = (q.height() / 7.) as usize;
            for (i, x) in v.iter().enumerate() {
                let lit = (x * rows as f32).round() as usize;
                for k in 0..lit {
                    let hot = k * 10 >= rows * 8;
                    fill(ui, r(q.left() + i as f32 * step + 1.5, q.bottom() - (k + 1) as f32 * 7., (step - 3.).max(1.5), 5.), 1, if hot { low(0.95) } else { low(0.5) })
                }
            }
        }
    }
}

/// Imagem redonda que gira, com a borda suave.
pub fn round(ui: &Ui, p: Pos2, rad: f32, tex: Option<(TextureId, Vec2)>, angle: f32, name: &str) {
    let Some((id, _)) = tex else {
        let c = crate::design::own_color(name);
        ui.painter().circle_filled(p, rad, mix(hue().bg, c, 0.6));
        let s: String = name.chars().find(|c| c.is_alphanumeric()).map_or("♪".into(), |c| c.to_uppercase().collect());
        let g = ui.painter().layout_no_wrap(s, title(rad * 0.9), mix(c, Color32::WHITE, 0.4));
        let (s, turn) = (g.size(), emath::Rot2::from_angle(angle));
        ui.painter().add(epaint::TextShape::new(p - turn * (s / 2.), g, Color32::WHITE).with_angle(angle));
        return;
    };
    let n = 72;
    let mut m = Mesh::with_texture(id);
    let mut put = |d: Vec2, rad: f32, c: Color32| m.vertices.push(epaint::Vertex { pos: p + d * rad, uv: pos2(0.5, 0.5) + emath::Rot2::from_angle(-angle) * d * 0.5, color: c });
    put(Vec2::ZERO, 0., Color32::WHITE);
    for i in 0..n {
        let d = Vec2::angled(TAU * i as f32 / n as f32);
        put(d, rad - 0.6, Color32::WHITE);
        put(d, rad + 0.6, Color32::TRANSPARENT)
    }
    for i in 0..n as u32 {
        let (a, b) = (1 + i * 2, 1 + (i + 1) % n as u32 * 2);
        m.add_triangle(0, a, b);
        m.add_triangle(a, a + 1, b);
        m.add_triangle(b, a + 1, b + 1)
    }
    ui.painter().add(Shape::mesh(m));
}
/// Retângulo girado em volta do centro.
fn slab(q: Rect, c: Pos2, turn: f32, color: Color32, line: Stroke) -> Shape {
    let t = emath::Rot2::from_angle(turn);
    Shape::convex_polygon([q.left_top(), q.right_top(), q.right_bottom(), q.left_bottom()].map(|p| c + t * (p - c)).to_vec(), color, line)
}

/// Toca-discos. `pos`: quanto da música já passou; `down`: agulha no disco, de 0 a 1.
#[allow(clippy::too_many_arguments)]
pub fn vinyl(ui: &Ui, q: Rect, tex: Option<(TextureId, Vec2)>, name: &str, angle: f32, pos: f32, down: f32) {
    let h = hue();
    let p = ui.painter();
    crate::design::shadow(ui, q, 22, 18, 50, h.shade(150));
    crate::design::card(ui, q, 22, h.card);
    let rad = q.height() * 0.44;
    let c = pos2(q.left() + q.height() * 0.5, q.center().y);
    p.circle_filled(c, rad + 7., mix(h.card, Color32::BLACK, 0.28));
    p.circle_filled(c, rad + 4., mix(h.card, Color32::WHITE, if h.dark { 0.12 } else { 0.5 }));
    p.circle_filled(c, rad, Color32::from_rgb(17, 16, 17));
    for i in 0..15 {
        let k = 0.45 + 0.036 * i as f32;
        p.circle_stroke(c, rad * k, Stroke::new(0.8, Color32::from_white_alpha(if i % 4 == 0 { 22 } else { 10 })));
    }
    // O reflexo da luz fica parado enquanto o disco gira.
    for a in [-0.85f32, 2.29] {
        let mut m = Mesh::default();
        m.colored_vertex(c, Color32::TRANSPARENT);
        for i in 0..=10 {
            let k = i as f32 / 10.;
            let shine = (k * PI).sin() * 34.;
            m.colored_vertex(c + Vec2::angled(a - 0.32 + 0.64 * k) * (rad - 1.), Color32::from_white_alpha(shine as u8));
            if i > 0 {
                m.add_triangle(0, i, i + 1)
            }
        }
        p.add(Shape::mesh(m));
    }
    round(ui, c, rad * 0.42, tex, angle, name);
    p.circle_stroke(c, rad * 0.42, Stroke::new(1.5, Color32::from_black_alpha(120)));
    p.circle_filled(c, rad * 0.03, h.card);
    // O braço: anda para dentro com a música e descansa fora do disco.
    let pivot = pos2(q.right() - q.height() * 0.11, q.top() + q.height() * 0.15);
    let long = q.height() * 0.66;
    let toward = |rad: f32| {
        // Ângulo em que a ponta encosta na distância pedida do centro.
        let d = c - pivot;
        let cos = ((d.length_sq() + long * long - rad * rad) / (2. * d.length() * long)).clamp(-1., 1.);
        d.angle() - cos.acos()
    };
    let rest = FRAC_PI_2 + 0.06;
    let play = toward(rad * (0.95 - 0.48 * pos.clamp(0., 1.)));
    let a = rest + (play - rest) * down;
    let metal = if h.dark { Color32::from_gray(205) } else { Color32::from_gray(120) };
    let dir = Vec2::angled(a);
    let tip = pivot + dir * long;
    let elbow = pivot + dir * long * 0.8;
    let off = vec2(4., 7.) * (1.6 - 0.6 * down);
    p.line_segment([pivot + off, tip + off], Stroke::new(6., Color32::from_black_alpha(50)));
    p.line_segment([pivot - dir * q.height() * 0.07, elbow], Stroke::new(5., metal));
    let head = Vec2::angled(a + 0.32);
    let end = elbow + head * long * 0.2;
    p.line_segment([elbow, end], Stroke::new(5., metal));
    p.circle_filled(elbow, 2.5, metal);
    p.line_segment([elbow + head * long * 0.12, end], Stroke::new(12., h.ember));
    p.circle_filled(pivot, q.height() * 0.062, mix(h.card, Color32::BLACK, 0.3));
    p.circle_filled(pivot, q.height() * 0.045, metal);
    p.circle_filled(pivot, q.height() * 0.018, h.ember);
    p.line_segment([pivot - dir * q.height() * 0.05, pivot - dir * q.height() * 0.1], Stroke::new(13., mix(metal, Color32::BLACK, 0.45)));
    // Botões do aparelho.
    let k = pos2(q.right() - q.height() * 0.11, q.bottom() - q.height() * 0.11);
    p.circle_filled(k + vec2(1., 2.), q.height() * 0.042, Color32::from_black_alpha(60));
    p.circle_filled(k, q.height() * 0.042, metal);
    p.line_segment([k, k + Vec2::angled(-FRAC_PI_2 + 2.2 * (pos - 0.5)) * q.height() * 0.036], Stroke::new(2.5, h.ember));
}

/// Fita cassete com as bobinas girando; a fita passa de um lado para o outro com a música.
pub fn tape(ui: &Ui, q: Rect, tex: Option<(TextureId, Vec2)>, name: &str, who: &str, angle: f32, pos: f32) {
    let h = hue();
    let p = ui.painter();
    let u = q.width() / 100.;
    crate::design::shadow(ui, q, 16, 16, 44, h.shade(150));
    let shell = Color32::from_rgb(44, 45, 50);
    fill(ui, q, 18, shell);
    ui.painter().rect_stroke(q, crate::design::rd(18), Stroke::new(1.5, Color32::from_white_alpha(34)), StrokeKind::Inside);
    for (x, y) in [(3.6, 3.6), (96.4, 3.6), (3.6, 59.6), (96.4, 59.6)] {
        let c = q.min + vec2(x, y) * u;
        p.circle_filled(c, 1.5 * u, Color32::from_gray(150));
        p.line_segment([c - vec2(0.9, 0.5) * u, c + vec2(0.9, 0.5) * u], Stroke::new(0.35 * u, Color32::from_gray(60)));
    }
    // A etiqueta: a capa numa faixa, o nome escrito e as listras.
    let label = Rect::from_min_size(q.min + vec2(7., 6.) * u, vec2(86., 45.) * u);
    fill(ui, label, 8, Color32::from_rgb(243, 236, 222));
    let ink = Color32::from_rgb(38, 32, 30);
    let art = Rect::from_min_size(label.min + vec2(2.5, 2.2) * u, Vec2::splat(12. * u));
    crate::design::art(ui, art, tex, 4, name);
    crate::design::text(ui, art.right() + 3. * u, label.top() + 5.4 * u, label.width() - 21. * u, name, font(5.2 * u), ink);
    p.hline(art.right() + 3. * u..=label.right() - 4. * u, label.top() + 9. * u, Stroke::new(0.25 * u, ink.gamma_multiply(0.4)));
    crate::design::text(ui, art.right() + 3. * u, label.top() + 12. * u, label.width() - 21. * u, who, font(3.7 * u), ink.gamma_multiply(0.75));
    for (i, c) in [h.ember, mix(h.ember, ink, 0.35), mix(h.ember, Color32::WHITE, 0.45)].into_iter().enumerate() {
        p.rect_filled(Rect::from_min_size(label.min + vec2(0., 17.5 + 8.2 * i as f32) * u, vec2(86., 7.) * u), 0, c);
    }
    let window = Rect::from_center_size(label.min + vec2(43., 29.4) * u, vec2(56., 20.) * u);
    fill(ui, window, 24, shell);
    let glass = Rect::from_center_size(window.center(), vec2(20., 12.) * u);
    let clip = p.with_clip_rect(window.shrink2(vec2(2. * u, 1.5 * u)).intersect(ui.clip_rect()));
    let pos = pos.clamp(0., 1.);
    for (side, full) in [(-1., 1. - pos), (1., pos)] {
        let c = window.center() + vec2(side * 17.5 * u, 0.);
        // A área da fita é que muda por igual, então o raio sai da raiz.
        clip.circle_filled(c, (6.6f32.powi(2) + full * 150.).sqrt() * u, Color32::from_rgb(58, 40, 32));
        p.circle_filled(c, 5.8 * u, Color32::from_rgb(236, 232, 224));
        p.circle_filled(c, 3.7 * u, shell);
        for i in 0..6 {
            let d = Vec2::angled(angle * 0.55 * (1.25 - 0.5 * full) + TAU * i as f32 / 6.);
            p.line_segment([c + d * 2.5 * u, c + d * 4.2 * u], Stroke::new(1.3 * u, Color32::from_rgb(236, 232, 224)));
        }
    }
    p.rect_filled(glass, crate::design::rd(6), Color32::from_black_alpha(80));
    p.rect_stroke(glass, crate::design::rd(6), Stroke::new(1., Color32::from_white_alpha(50)), StrokeKind::Inside);
    for i in 0..5 {
        p.vline(glass.left() + (3. + 3.5 * i as f32) * u, glass.bottom() - 3. * u..=glass.bottom() - u, Stroke::new(1., Color32::from_white_alpha(120)));
    }
    // A parte de baixo, onde a cabeça encosta.
    let (x0, x1, y0, y1) = (q.left() + 20. * u, q.right() - 20. * u, q.top() + 53.5 * u, q.bottom());
    p.add(Shape::convex_polygon(vec![pos2(x0 + 3. * u, y0), pos2(x1 - 3. * u, y0), pos2(x1, y1 - 1.), pos2(x0, y1 - 1.)], Color32::from_rgb(58, 59, 65), Stroke::new(1., Color32::from_white_alpha(26))));
    for x in [28., 38., 62., 72.] {
        p.circle_filled(q.min + vec2(x, 58.6) * u, 1.3 * u, Color32::from_rgb(20, 20, 22));
    }
}

/// Mostrador de ponteiro. `v` de 0 a 1.
pub fn needle(ui: &Ui, q: Rect, v: f32, name: &str) {
    let h = hue();
    let warm = Color32::from_rgb(255, 226, 168);
    crate::design::fill(ui, q.expand(4.), 8, Color32::from_rgb(8, 7, 6));
    // A luz de dentro sobe de baixo.
    cloth(ui, q, 8, 6, |x, y| mix(Color32::from_rgb(206, 140, 58), warm, 1. - ((x - 0.5).abs() * 1.1 + (1. - y) * 0.35).min(1.)));
    let ink = Color32::from_rgb(40, 24, 12);
    let c = pos2(q.center().x, q.bottom() + q.height() * 0.28);
    let rad = q.height() * 0.98;
    let at = |k: f32| Vec2::angled(-FRAC_PI_2 + (k - 0.5) * 1.62);
    let p = ui.painter().with_clip_rect(q.intersect(ui.clip_rect()));
    let red = Color32::from_rgb(178, 30, 20);
    let arc = |a: f32, b: f32| (0..=20).map(|i| c + at(a + (b - a) * i as f32 / 20.) * rad).collect::<Vec<_>>();
    p.add(Shape::line(arc(0., 0.72), Stroke::new(1.5, ink)));
    p.add(Shape::line(arc(0.72, 1.), Stroke::new(4., red)));
    for (i, s) in ["20", "10", "7", "5", "3", "0", "3"].iter().enumerate() {
        let k = [0., 0.2, 0.33, 0.45, 0.58, 0.72, 1.][i];
        let col = if k >= 0.72 { red } else { ink };
        p.line_segment([c + at(k) * rad, c + at(k) * (rad + 6.)], Stroke::new(1.5, col));
        p.text(c + at(k) * (rad + 14.), Align2::CENTER_CENTER, s, font((q.height() * 0.09).clamp(7., 12.)), col);
    }
    p.text(pos2(q.center().x, q.bottom() - q.height() * 0.34), Align2::CENTER_CENTER, name, font((q.height() * 0.1).clamp(8., 13.)), ink);
    let v = v.clamp(0., 1.);
    p.line_segment([c + vec2(2., 3.), c + vec2(2., 3.) + at(v) * (rad + 2.)], Stroke::new(2., Color32::from_black_alpha(50)));
    p.line_segment([c, c + at(v) * (rad + 2.)], Stroke::new(2., Color32::from_rgb(20, 12, 8)));
    p.circle_filled(pos2(q.center().x, q.bottom()), q.height() * 0.09, Color32::from_rgb(20, 14, 10));
    ui.painter().rect_stroke(q, 3, Stroke::new(1., h.shade(160)), StrokeKind::Inside);
}
/// Aparelho de som: a escala do rádio marca o tempo da música e os ponteiros seguem o volume.
#[allow(clippy::too_many_arguments)]
pub fn rack(ui: &Ui, q: Rect, name: &str, who: &str, pos: f32, secs: f32, levels: [f32; 2]) {
    let h = hue();
    let p = ui.painter();
    crate::design::shadow(ui, q, 14, 18, 50, h.shade(170));
    fill(ui, q, 14, mix(h.card, Color32::BLACK, 0.12));
    cloth(ui, q.shrink(6.), 1, 6, |_, y| mix(mix(h.card, Color32::WHITE, 0.09), h.card, y));
    let u = q.width() / 100.;
    let screen = Rect::from_min_size(q.min + vec2(4., 4.) * u, vec2(92., 20.) * u);
    fill(ui, screen, 6, Color32::from_rgb(7, 10, 14));
    let (blue, amber) = (Color32::from_rgb(112, 205, 255), Color32::from_rgb(255, 184, 84));
    let scale = screen.shrink2(vec2(4. * u, 0.));
    let y = screen.top() + 12.4 * u;
    for i in 0..=60 {
        let x = scale.left() + scale.width() * i as f32 / 60.;
        let long = i % 10 == 0;
        p.vline(x, y..=y + if long { 3.2 } else { 1.7 } * u, Stroke::new(1., blue.gamma_multiply(if long { 0.95 } else { 0.5 })));
        if long && secs > 0. {
            centered(ui, x, y + 5.2 * u, 12. * u, &crate::design::time(secs * i as f32 / 60.), font(1.9 * u), blue)
        }
    }
    crate::design::text(ui, scale.left(), screen.top() + 3.8 * u, scale.width(), name, title(3.3 * u), amber);
    crate::design::text(ui, scale.left(), screen.top() + 8.2 * u, scale.width(), who, font(2.2 * u), blue);
    let x = scale.left() + scale.width() * pos.clamp(0., 1.);
    for (w, a) in [(9., 0.12), (5., 0.25), (2., 1.)] {
        p.vline(x, y - 1.2 * u..=screen.bottom() - 1.2 * u, Stroke::new(w, Color32::from_rgb(255, 92, 52).gamma_multiply(a)));
    }
    let top = screen.bottom() + 4. * u;
    let high = q.bottom() - 4.5 * u - top;
    for (i, (v, s)) in levels.into_iter().zip([crate::lang::tr("PICO"), crate::lang::tr("MÉDIA")]).enumerate() {
        needle(ui, Rect::from_min_size(pos2(q.left() + (5. + 33.5 * i as f32) * u, top), vec2(30., 0.) * u + vec2(0., high)), v, s)
    }
    // O botão grande gira com o tempo.
    let c = pos2(q.left() + 84. * u, top + high / 2.);
    let rad = (high * 0.42).min(10. * u);
    p.circle_filled(c + vec2(2., 5.), rad * 1.04, Color32::from_black_alpha(90));
    p.circle_filled(c, rad, Color32::from_gray(if h.dark { 62 } else { 170 }));
    p.circle_filled(c, rad * 0.86, Color32::from_gray(if h.dark { 92 } else { 215 }));
    for i in 0..40 {
        let d = Vec2::angled(TAU * i as f32 / 40.);
        p.line_segment([c + d * rad * 0.88, c + d * rad * 0.99], Stroke::new(1., Color32::from_black_alpha(90)));
    }
    let d = Vec2::angled(FRAC_PI_2 + 0.7 + (TAU - 1.4) * pos.clamp(0., 1.));
    p.line_segment([c + d * rad * 0.5, c + d * rad * 0.8], Stroke::new(3.5, h.ember));
}

/// Capa redonda com raios em volta e um anel que marca o tempo.
#[allow(clippy::too_many_arguments)]
pub fn orbit(ui: &Ui, c: Pos2, rad: f32, tex: Option<(TextureId, Vec2)>, name: &str, angle: f32, pos: f32, v: &[f32]) {
    let h = hue();
    let p = ui.painter();
    for i in 0..5 {
        p.circle_stroke(c, rad * (1.02 + 0.035 * i as f32), Stroke::new(5., h.ember.gamma_multiply(0.13 - 0.024 * i as f32)));
    }
    let n = v.len().max(1);
    for i in 0..n * 2 {
        // Metade para cada lado: o grave embaixo, o agudo em cima.
        let k = if i < n { i } else { n * 2 - 1 - i };
        let d = Vec2::angled(FRAC_PI_2 + TAU * (i as f32 + 0.5) / (n * 2) as f32);
        let long = rad * (0.035 + 0.42 * v[k]);
        p.line_segment([c + d * rad * 1.2, c + d * (rad * 1.2 + long)], Stroke::new((rad * 0.028).max(2.), mix(h.ember, h.text, v[k] * 0.45)));
    }
    round(ui, c, rad * 0.94, tex, angle * 0.12, name);
    p.circle_stroke(c, rad * 0.94, Stroke::new(2., h.ember));
    let ring = rad * 1.09;
    p.circle_stroke(c, ring, Stroke::new(3., h.line));
    let steps = (pos.clamp(0., 1.) * 120.) as usize;
    if steps > 0 {
        p.add(Shape::line((0..=steps).map(|i| c + Vec2::angled(-FRAC_PI_2 + TAU * i as f32 / 120.) * ring).collect(), Stroke::new(3.5, h.ember)));
    }
    let head = c + Vec2::angled(-FRAC_PI_2 + TAU * pos.clamp(0., 1.)) * ring;
    p.circle_filled(head, 7., h.ember);
    p.circle_filled(head, 3., h.text);
}

/// Luz que soma com o que está atrás, como um brilho de verdade. No fundo claro vira tinta.
fn glow(c: Color32, k: f32) -> Color32 {
    let k = k.max(0.);
    if hue().dark {
        let x = |v: u8| (v as f32 * k).min(255.) as u8;
        Color32::from_rgba_premultiplied(x(c.r()), x(c.g()), x(c.b()), 0)
    } else {
        c.gamma_multiply(k.min(1.))
    }
}
/// Pedaço de anel. `reach`: de onde até onde vai, para cada ângulo.
fn ring(ui: &Ui, c: Pos2, (from, to): (f32, f32), flat: f32, turn: f32, reach: impl Fn(f32) -> (f32, f32), f: impl Fn(f32, f32) -> Color32) {
    let (n, rows) = (110u32, 9u32);
    let rot = emath::Rot2::from_angle(turn);
    let mut m = Mesh::default();
    for i in 0..=n {
        let a = from + (to - from) * i as f32 / n as f32;
        let (r0, r1) = reach(a);
        for k in 0..=rows {
            let k = k as f32 / rows as f32;
            let rad = r0 + (r1 - r0) * k;
            m.colored_vertex(c + rot * vec2(a.cos() * rad, a.sin() * rad * flat), f(a, k))
        }
    }
    for i in 0..n {
        for k in 0..rows {
            let x = i * (rows + 1) + k;
            m.add_triangle(x, x + 1, x + rows + 1);
            m.add_triangle(x + 1, x + rows + 2, x + rows + 1)
        }
    }
    ui.painter().add(Shape::mesh(m));
}
const LEAN: f32 = -0.17;
/// Metade do disco de matéria: a de trás passa atrás do buraco, a da frente passa por cima dele.
fn disc(ui: &Ui, c: Pos2, rad: f32, angle: f32, lit: f32, front: bool) {
    let h = hue();
    let (hot, far) = (mix(h.ember, Color32::WHITE, 0.72), mix(h.ember, Color32::from_rgb(120, 20, 60), 0.55));
    let half = if front { (0., PI) } else { (PI, TAU) };
    ring(
        ui,
        c,
        half,
        0.25,
        LEAN,
        |_| (rad * 1.16, rad * 2.45),
        |a, k| {
            // Riscos que correm em volta; o de dentro gira mais depressa.
            let s = 0.6 + 0.24 * (3. * a - 2.1 * angle + k * 8.).sin() + 0.16 * (7. * a - 4.2 * angle - k * 17.).sin() + 0.12 * (13. * a - 6.5 * angle + k * 29.).sin();
            // O lado que vem na nossa direção brilha mais.
            let side = 1. - 0.42 * a.cos();
            let fade = (k * 9.).min(1.) * (1. - k).powf(1.25);
            glow(if k < 0.35 { mix(hot, h.ember, k / 0.35) } else { mix(h.ember, far, (k - 0.35) / 0.65) }, s * side * fade * lit)
        },
    )
}
/// Buraco negro, menos o que passa na frente: a luz em volta, a sombra e o que cai nela.
pub fn hole(ui: &Ui, c: Pos2, rad: f32, angle: f32, v: &[f32]) {
    let (h, p) = (hue(), ui.painter());
    let low = v.iter().take(6).sum::<f32>() / 6.;
    let lit = 1. + 0.6 * low;
    ring(ui, c, (0., TAU), 1., 0., |_| (rad * 0.9, rad * 2.7), |_, k| glow(h.ember, 0.2 * (1. - k).powi(3) * lit));
    disc(ui, c, rad, angle, lit, false);
    // A luz de trás do disco faz a volta por cima e aparece como um arco.
    let hot = mix(h.ember, Color32::WHITE, 0.6);
    ring(
        ui,
        c,
        (0., TAU),
        1.,
        LEAN,
        |a| (rad * 0.98, rad * (1.13 + 0.4 * ((1. - a.sin()) / 2.).powf(1.4))),
        |a, k| {
            let up = (1. - a.sin()) / 2.;
            let s = 0.8 + 0.2 * (5. * a - 1.6 * angle + k * 6.).sin();
            glow(mix(hot, h.ember, k * 1.3), (0.3 + 0.75 * up) * s * (1. - 0.3 * a.cos()) * (1. - k).powf(1.4) * lit)
        },
    );
    for i in 0..34 {
        let (a, b, d) = (chance(i, 51), chance(i, 52), chance(i, 53));
        let k = (b + angle * 0.018 * (0.6 + d)).fract();
        let far = rad * (2.8 - 1.7 * k * k);
        let spin = a * TAU + 6. * k * k;
        let at = |s: f32, far: f32| c + emath::Rot2::from_angle(LEAN) * vec2(s.cos() * far, s.sin() * far * 0.3);
        p.line_segment([at(spin, far), at(spin - 0.02 - 0.12 * k, far + rad * 0.02)], Stroke::new(0.8 + 0.8 * d, glow(hot, 0.7 * (k * PI).sin() * k.sqrt())));
    }
    p.circle_filled(c, rad, if h.dark { Color32::BLACK } else { mix(h.text, Color32::BLACK, 0.5) });
}
/// O que passa na frente da capa: o anel de luz, que marca o tempo, e o disco. `pos`: quanto da música já passou.
pub fn hole_front(ui: &Ui, c: Pos2, rad: f32, angle: f32, pos: f32, v: &[f32]) {
    let (h, p) = (hue(), ui.painter());
    let lit = 1. + 0.6 * v.iter().take(6).sum::<f32>() / 6.;
    let hot = mix(h.ember, Color32::WHITE, 0.7);
    p.circle_stroke(c, rad, Stroke::new(2., glow(h.ember, 0.55)));
    let steps = (pos.clamp(0., 1.) * 140.) as usize;
    if steps > 0 {
        let arc: Vec<Pos2> = (0..=steps).map(|i| c + Vec2::angled(-FRAC_PI_2 + TAU * i as f32 / 140.) * rad).collect();
        p.add(Shape::line(arc.clone(), Stroke::new(7., glow(h.ember, 0.35))));
        p.add(Shape::line(arc, Stroke::new(2.6, hot)));
    }
    disc(ui, c, rad, angle, 0.85 * lit, true);
    let head = c + Vec2::angled(-FRAC_PI_2 + TAU * pos.clamp(0., 1.)) * rad;
    p.circle_filled(head, 9., glow(h.ember, 0.4));
    p.circle_filled(head, 4., hot);
}

/// Foto instantânea, meio torta e presa com fita. `wide`: quanto da largura aparece, enquanto ela vira.
#[allow(clippy::too_many_arguments)]
pub fn polaroid(ui: &Ui, c: Pos2, side: f32, turn: f32, tex: Option<(TextureId, Vec2)>, name: &str, caption: &str, wide: f32) {
    let h = hue();
    let slab = |q: Rect, c: Pos2, turn: f32, color: Color32, line: Stroke| {
        let mut s = slab(q, c, turn, color, line);
        if let Shape::Path(p) = &mut s {
            for p in &mut p.points {
                p.x = c.x + (p.x - c.x) * wide
            }
        }
        s
    };
    let pad = side * 0.07;
    let frame = Rect::from_min_size(c - vec2(side / 2. + pad, side / 2. + pad * 1.9), vec2(side + pad * 2., side + pad * 4.6));
    let p = ui.painter();
    for i in 0..5 {
        p.add(slab(frame.expand(i as f32 * 2.5).translate(vec2(0., 7.)), c, turn, h.shade(26), Stroke::NONE));
    }
    p.add(slab(frame, c, turn, Color32::from_rgb(255, 253, 250), Stroke::new(1., Color32::from_black_alpha(18))));
    let art = Rect::from_min_size(pos2(c.x - side / 2., frame.top() + pad), Vec2::splat(side));
    let rot = emath::Rot2::from_angle(turn);
    match tex {
        Some((id, _)) => {
            let mut m = Mesh::with_texture(id);
            for (p, uv) in [(art.left_top(), pos2(0., 0.)), (art.right_top(), pos2(1., 0.)), (art.right_bottom(), pos2(1., 1.)), (art.left_bottom(), pos2(0., 1.))] {
                let v = rot * (p - c);
                m.vertices.push(epaint::Vertex { pos: c + vec2(v.x * wide, v.y), uv, color: Color32::WHITE })
            }
            m.add_triangle(0, 1, 2);
            m.add_triangle(0, 2, 3);
            p.add(Shape::mesh(m));
        }
        None => {
            p.add(slab(art, c, turn, mix(Color32::WHITE, crate::design::own_color(name), 0.55), Stroke::NONE));
        }
    }
    let mut f = title(side * 0.075);
    let ink = Color32::from_rgb(62, 40, 52);
    let g = loop {
        let g = p.layout_no_wrap(caption.to_owned(), f.clone(), ink);
        if g.size().x <= side || f.size < 11. {
            break g;
        }
        f.size *= 0.9
    };
    if g.size().x <= side * 1.08 && wide > 0.95 {
        let at = pos2(c.x - g.size().x / 2., art.bottom() + (frame.bottom() - art.bottom() - g.size().y) / 2.);
        p.add(epaint::TextShape::new(c + rot * (at - c), g, ink).with_angle(turn));
    }
    let tape = Rect::from_center_size(pos2(c.x, frame.top()), vec2(side * 0.3, side * 0.075));
    p.add(slab(tape, c, turn + 0.035, h.ember.gamma_multiply(0.4), Stroke::NONE));
}

/// A capa feita de quadradinhos, como num monitor antigo.
pub fn blocks(ui: &Ui, q: Rect, soft: Option<&[Color32]>, lit: f32) {
    let h = hue();
    let step = q.width() / DOTS as f32;
    for i in 0..DOTS * DOTS {
        let (x, y) = (i % DOTS, i / DOTS);
        let c = soft.and_then(|s| s.get(i)).copied().unwrap_or(mix(h.bg, h.ember, chance(i, 4)));
        // O brilho manda no tamanho de cada ponto; a cor é a da capa, puxada para a do tema.
        let k = (0.3 * c.r() as f32 + 0.59 * c.g() as f32 + 0.11 * c.b() as f32) / 255.;
        // Cor escura sobe de brilho sem mudar de tom, para não sumir no fundo.
        let most = c.r().max(c.g()).max(c.b()).max(1) as f32;
        let up = |x: u8| (x as f32 * (215. / most).max(1.)) as u8;
        let tone = mix(Color32::from_rgb(up(c.r()), up(c.g()), up(c.b())), h.ember, 0.12);
        let size = step * (0.34 + 0.6 * k.powf(0.7)) * (1. + 0.08 * lit);
        fill(ui, Rect::from_center_size(q.min + vec2(x as f32 + 0.5, y as f32 + 0.5) * step, Vec2::splat(size.max(1.))), 0, mix(h.bg, tone, 0.62 + 0.38 * k))
    }
}
/// Miniatura da tela da música, para a escolha de temas.
pub fn emblem(ui: &Ui, c: Pos2, rad: f32, l: &Look, h: crate::theme::Hue) {
    use crate::look::Stage;
    let p = ui.painter();
    let paper = Color32::from_rgb(250, 247, 240);
    match l.stage {
        Stage::Cover => {
            p.rect_filled(Rect::from_center_size(c, Vec2::splat(rad * 1.7)), l.round / 20, h.ember);
            icon(ui, c, "\u{e8d6}", rad * 0.8, h.ink)
        }
        Stage::Vinyl | Stage::Orbit => {
            p.circle_filled(c, rad, if l.stage == Stage::Vinyl { Color32::from_gray(22) } else { h.card });
            if l.stage == Stage::Orbit {
                p.circle_stroke(c, rad, Stroke::new(1.5, h.ember));
                for i in 0..20 {
                    let d = Vec2::angled(TAU * i as f32 / 20.);
                    p.line_segment([c + d * rad * 1.12, c + d * rad * (1.2 + 0.25 * chance(i, 3))], Stroke::new(1.5, h.ember));
                }
            }
            p.circle_filled(c, rad * 0.42, h.ember);
            p.circle_filled(c, rad * 0.07, h.bg);
            if l.stage == Stage::Vinyl {
                p.line_segment([c + vec2(rad * 1.15, -rad), c + vec2(rad * 0.6, rad * 0.35)], Stroke::new(2., h.sub));
            }
        }
        Stage::Tape => {
            let q = Rect::from_center_size(c, vec2(rad * 2.3, rad * 1.45));
            p.rect_filled(q, 4, Color32::from_gray(38));
            p.rect_filled(q.shrink(rad * 0.18), 2, h.ember);
            for s in [-1., 1.] {
                p.circle_filled(c + vec2(s * rad * 0.45, 0.), rad * 0.26, paper);
                p.circle_filled(c + vec2(s * rad * 0.45, 0.), rad * 0.1, Color32::from_gray(38));
            }
        }
        Stage::Words => {
            let q = Rect::from_center_size(c - vec2(rad * 0.75, 0.), vec2(rad * 1.3, rad * 1.7));
            p.rect(q, 3, h.card, Stroke::new(1., h.line), StrokeKind::Inside);
            p.rect_filled(Rect::from_min_size(q.min + Vec2::splat(rad * 0.13), Vec2::splat(rad * 1.04)), 2, h.ember);
            for (i, w) in [0.8, 1., 0.7, 0.9].into_iter().enumerate() {
                let at = pos2(c.x + rad * 0.85, c.y + rad * (i as f32 * 0.42 - 0.63));
                p.rect_filled(Rect::from_center_size(at, vec2(rad * 1.3 * w, rad * 0.17)), 1, if i == 1 { h.text } else { h.sub });
            }
        }
        Stage::Poster | Stage::Magazine => {
            let q = Rect::from_center_size(c, vec2(rad * 1.7, rad * 2.));
            if l.stage == Stage::Poster {
                p.rect_filled(q, 2, h.ember);
            }
            let ink = if l.stage == Stage::Poster { h.ink } else { h.text };
            for (i, w) in [1., 0.7, 0.9, 0.5].into_iter().enumerate() {
                let tall = if i == 0 { 0.22 } else { 0.1 };
                p.rect_filled(r(q.left() + rad * 0.12, q.top() + rad * (0.18 + 0.46 * i as f32), q.width() * w * 0.86, rad * tall), 1, ink);
            }
        }
        Stage::Rack => {
            let q = Rect::from_center_size(c, vec2(rad * 2.3, rad * 1.5));
            p.rect_filled(q, 3, h.card);
            for s in [-0.52, 0.52] {
                let w = Rect::from_center_size(c + vec2(s * rad, rad * 0.05), vec2(rad * 0.9, rad * 0.75));
                p.rect_filled(w, 2, Color32::from_rgb(240, 190, 110));
                p.line_segment([w.center_bottom(), w.center_top() + vec2(rad * 0.2, rad * 0.15)], Stroke::new(1.5, Color32::from_gray(20)));
            }
        }
        Stage::Photo => {
            p.add(slab(Rect::from_center_size(c, vec2(rad * 1.5, rad * 1.85)), c, -0.08, paper, Stroke::new(1., h.line)));
            p.add(slab(Rect::from_center_size(c - vec2(0., rad * 0.17), vec2(rad * 1.24, rad * 1.24)), c, -0.08, h.ember, Stroke::NONE));
        }
        Stage::Hole => {
            ring(ui, c, (0., TAU), 0.3, LEAN, |_| (rad * 0.8, rad * 1.7), |_, k| h.ember.gamma_multiply((1. - k) * 0.9));
            p.circle_filled(c, rad * 0.72, Color32::BLACK);
            p.circle_stroke(c, rad * 0.74, Stroke::new(2., mix(h.ember, Color32::WHITE, 0.5)));
            ring(ui, c, (0., PI), 0.3, LEAN, |_| (rad * 0.8, rad * 1.7), |_, k| h.ember.gamma_multiply((1. - k) * 0.9));
        }
        Stage::Console => {
            for i in 0..49 {
                let at = c + vec2((i % 7) as f32 - 3., (i / 7) as f32 - 3.) * rad * 0.28;
                p.rect_filled(Rect::from_center_size(at, Vec2::splat(rad * (0.06 + 0.2 * chance(i, 11)))), 0, h.ember);
            }
        }
    }
}
