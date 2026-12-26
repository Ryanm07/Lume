//! Temas do Lume. Cada um é feito de poucas cores; o resto sai delas.
use egui::Color32;

/// Cores em uso. Tudo o que a tela pinta passa por aqui.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Hue {
    pub dark: bool,
    pub bg: Color32,
    pub side: Color32,
    pub card: Color32,
    pub line: Color32,
    pub text: Color32,
    pub sub: Color32,
    /// Cor de destaque, sempre legível sobre o fundo.
    pub ember: Color32,
    /// Letra em cima da cor de destaque.
    pub ink: Color32,
    /// O destaque por cima de uma capa escurecida.
    pub spark: Color32,
}
pub struct Theme {
    pub name: &'static str,
    pub hue: Hue,
}

/// Letras e ícones por cima de capas e clipes: claros em qualquer tema.
pub const LIGHT: Color32 = Color32::from_rgb(247, 243, 238);
pub const INK: Color32 = Color32::from_rgb(28, 18, 8);

const fn c(x: u32) -> Color32 {
    Color32::from_rgb((x >> 16) as u8, (x >> 8) as u8, x as u8)
}
#[allow(clippy::too_many_arguments)]
const fn theme(name: &'static str, dark: bool, bg: u32, side: u32, card: u32, line: u32, text: u32, sub: u32, ember: u32) -> Theme {
    let e = c(ember);
    Theme { name, hue: Hue { dark, bg: c(bg), side: c(side), card: c(card), line: c(line), text: c(text), sub: c(sub), ember: e, ink: if dark { INK } else { Color32::WHITE }, spark: e } }
}
pub const THEMES: [Theme; 12] = [
    theme("Brasa", true, 0x111012, 0x0c0b0d, 0x1f1d21, 0x302d33, 0xf7f3ee, 0xaea7ac, 0xffb25c),
    theme("Meia-noite", true, 0x0c111c, 0x080c15, 0x182133, 0x283449, 0xeef3fb, 0x9fabc0, 0x7ab8ff),
    theme("Mata", true, 0x0d1410, 0x090f0b, 0x19251e, 0x2a392f, 0xeff6ef, 0xa0b1a5, 0x8fdc7c),
    theme("Ameixa", true, 0x150f1a, 0x0f0a13, 0x261c2e, 0x3a2d44, 0xf6eff9, 0xb3a3bb, 0xf08be0),
    theme("Maré", true, 0x0a1416, 0x070e10, 0x152629, 0x263a3e, 0xecf6f6, 0x9ab1b4, 0x55d6cf),
    theme("Cereja", true, 0x180d10, 0x11080b, 0x2a181d, 0x40272e, 0xfaeff1, 0xbda3a9, 0xff8084),
    theme("Grafite", true, 0x151618, 0x0f1011, 0x232528, 0x35383c, 0xf2f3f5, 0xa7abb1, 0xd5dbe3),
    theme("Breu", true, 0x000000, 0x000000, 0x161616, 0x2a2a2a, 0xffffff, 0xa8a8a8, 0xffc247),
    theme("Papel", false, 0xf8f4ec, 0xefe9dd, 0xe9e1d3, 0xd8cebc, 0x2a2119, 0x665848, 0xa34610),
    theme("Neblina", false, 0xf2f5f9, 0xe6ebf2, 0xdee5ee, 0xcad4e0, 0x172030, 0x4c5a6f, 0x1f5fbf),
    theme("Sálvia", false, 0xf1f6f0, 0xe4ece2, 0xdae5d8, 0xc5d4c2, 0x182219, 0x4a5b4c, 0x226b39),
    theme("Algodão", false, 0xfcf3f5, 0xf5e6ea, 0xf0dde3, 0xe1c8d1, 0x2c1820, 0x6d4f5a, 0xa92461),
];

thread_local!(static NOW: std::cell::Cell<Hue> = const { std::cell::Cell::new(THEMES[0].hue) });
pub fn hue() -> Hue {
    NOW.get()
}
/// Veste as cores. Devolve se algo mudou.
pub fn wear(h: Hue) -> bool {
    NOW.replace(h) != h
}
/// Num fundo escuro, a letra clara é a que se lê melhor.
pub fn is_dark(c: Color32) -> bool {
    contrast(Color32::WHITE, c) >= contrast(Color32::BLACK, c)
}
/// Acerta as cores até tudo dar para ler, mudando só o que precisa.
pub fn settle(mut h: Hue) -> Hue {
    h.dark = is_dark(h.bg);
    h.text = until(h.text, if h.dark { Color32::WHITE } else { Color32::BLACK }, |x| contrast(x, h.bg) >= 4.5);
    for p in [&mut h.side, &mut h.card] {
        *p = until(*p, h.bg, |x| is_dark(x) == h.dark && contrast(h.text, x) >= 4.5)
    }
    h.sub = until(h.sub, h.text, |x| [h.bg, h.side, h.card].iter().all(|b| contrast(x, *b) >= 4.5));
    h.ember = readable(h.ember, h);
    // Entre preto e branco, um dos dois sempre passa de 4,5.
    h.ink = [if h.dark { INK } else { Color32::WHITE }, INK, Color32::WHITE].into_iter().find(|x| contrast(h.ember, *x) >= 4.5).unwrap_or(Color32::BLACK);
    h.spark = until(h.ember, Color32::WHITE, |x| contrast(x, Color32::from_gray(60)) >= 4.5);
    h
}
/// Cor que pode ficar atrás das letras: aproxima do fundo até elas aparecerem bem.
pub fn calm(c: Color32) -> Color32 {
    let h = hue();
    until(c, h.bg, |x| contrast(h.sub, x) >= 4.5 && contrast(h.ember, x) >= 3.)
}
/// Aproxima a cor do claro ou do escuro até dar para ler com ela no fundo e nos cartões.
fn readable(a: Color32, h: Hue) -> Color32 {
    until(a, if h.dark { Color32::WHITE } else { Color32::BLACK }, |x| contrast(x, h.bg) >= 4.5 && contrast(x, h.side) >= 4.5 && contrast(x, h.card) >= 4.)
}
fn until(a: Color32, to: Color32, ok: impl Fn(Color32) -> bool) -> Color32 {
    (0..=20).map(|k| a.lerp_to_gamma(to, k as f32 / 20.)).find(|x| ok(*x)).unwrap_or(to)
}
/// Contraste entre duas cores, de 1 a 21, como na regra de acessibilidade da web.
pub fn contrast(a: Color32, b: Color32) -> f32 {
    let lum = |c: Color32| {
        let [r, g, b] = [c.r(), c.g(), c.b()].map(|x| {
            let x = x as f32 / 255.;
            if x <= 0.04045 { x / 12.92 } else { ((x + 0.055) / 1.055).powf(2.4) }
        });
        0.2126 * r + 0.7152 * g + 0.0722 * b
    };
    let (a, b) = (lum(a), lum(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

impl Hue {
    /// Fundo com um pouco da cor da letra: `k` de 0 a 1.
    pub fn over(self, base: Color32, k: f32) -> Color32 {
        base.lerp_to_gamma(self.text, k)
    }
    /// Véu de quando o mouse passa: clareia no escuro, escurece no claro.
    pub fn veil(self, a: f32) -> Color32 {
        if self.dark { Color32::from_white_alpha(a as u8) } else { Color32::from_black_alpha((a * 0.75) as u8) }
    }
    /// Fundo dos campos de texto.
    pub fn well(self) -> Color32 {
        Color32::from_black_alpha(if self.dark { 95 } else { 16 })
    }
    pub fn shade(self, a: u8) -> Color32 {
        Color32::from_black_alpha(if self.dark { a } else { a / 3 })
    }
    /// Destaque bem apagado, para o item escolhido e a marca em telas vazias.
    pub fn tinted(self, k: f32) -> Color32 {
        self.bg.lerp_to_gamma(self.ember, k)
    }
    /// Ícone que não responde agora.
    pub fn off(self) -> Color32 {
        self.over(self.bg, 0.285)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::look::{self, Look};
    fn check(name: &str, h: Hue, strong: bool) {
        let (hi, mid) = if strong { (7., 4.5) } else { (4.5, 4.5) };
        for (what, x, y, min) in [
            ("texto", h.text, h.bg, hi),
            ("texto no cartão", h.text, h.card, hi),
            ("texto ao lado", h.text, h.side, hi),
            ("apoio", h.sub, h.bg, mid),
            ("apoio ao lado", h.sub, h.side, mid),
            ("apoio no cartão", h.sub, h.card, mid),
            ("destaque", h.ember, h.bg, 4.5),
            ("destaque ao lado", h.ember, h.side, 4.5),
            ("letra no destaque", h.ink, h.ember, 4.5),
            ("destaque na capa", h.spark, Color32::from_gray(60), 4.5),
        ] {
            assert!(contrast(x, y) >= min, "{name} {what}: {:.2}", contrast(x, y))
        }
    }
    const WILD: [Color32; 7] = [Color32::BLACK, Color32::WHITE, c(0x808080), c(0x2020ff), c(0xffff00), c(0xff0000), c(0x777777)];
    #[test]
    fn every_theme_reads_well() {
        let palettes = THEMES.iter().map(|t| {
            let mut l = Look { name: t.name.into(), ..Look::default() };
            l.paint(&t.hue);
            l
        });
        for l in palettes.chain(look::ready().iter().cloned()) {
            check(&l.name, l.hue(None), true);
            for a in WILD {
                check(&l.name, l.hue(Some(a)), true)
            }
        }
        // As cores de sempre passam sem ajuste.
        for t in &THEMES {
            let mut l = Look::default();
            l.paint(&t.hue);
            let h = l.hue(None);
            assert_eq!((h.dark, h.bg, h.side, h.card, h.text, h.sub, h.ember), (t.hue.dark, t.hue.bg, t.hue.side, t.hue.card, t.hue.text, t.hue.sub, t.hue.ember), "{}", t.name)
        }
        assert!((contrast(Color32::WHITE, Color32::BLACK) - 21.).abs() < 0.01)
    }
    /// Qualquer mistura que a pessoa inventar continua legível.
    #[test]
    fn wild_colors_read_well() {
        let u = |c: Color32| [c.r(), c.g(), c.b()];
        for bg in WILD {
            for card in WILD {
                for text in WILD {
                    for ember in WILD {
                        let l = Look { bg: u(bg), side: u(card), card: u(card), text: u(text), sub: u(text), ember: u(ember), ..Look::default() };
                        check(&format!("{bg:?} {card:?} {text:?} {ember:?}"), l.hue(None), false)
                    }
                }
            }
        }
    }
}
