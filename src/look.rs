//! O visual do Lume: cores, lugar das coisas, letras, efeitos e transições. Um tema é só um conjunto destas escolhas.
use crate::theme::{self, Hue};
use egui::{Color32, Rect, pos2, vec2};
use serde::{Deserialize, Serialize};
use std::{
    cell::RefCell,
    path::{Path, PathBuf},
    rc::Rc,
};

/// Uma escolha com nome para a tela. A primeira opção é a de fábrica.
macro_rules! options {
    ($($(#[$doc:meta])* $kind:ident { $first:ident = $fl:literal $(, $rest:ident = $rl:literal)* $(,)? })+) => { $(
        $(#[$doc])*
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
        #[serde(rename_all = "lowercase")]
        pub enum $kind { #[default] $first $(, $rest)* }
        impl $kind {
            pub const ALL: &'static [Self] = &[Self::$first $(, Self::$rest)*];
            pub const NAMES: &'static [&'static str] = &[$fl $(, $rl)*];
            pub fn name(self) -> &'static str {
                Self::NAMES[self as usize]
            }
        }
    )+ };
}
options! {
    /// Lugar do menu.
    Menu { Wide = "Largo", Slim = "Só ícones", Top = "No alto", Right = "À direita" }
    /// Barra da música.
    Bar { Dock = "Inteira", Float = "Flutuante", Thin = "Fina", Top = "No alto", Side = "Painel ao lado" }
    /// Jeito do Início.
    Home { Hero = "Destaque", Mosaic = "Mosaico", Shelf = "Prateleira", Index = "Índice" }
    /// Listas de músicas.
    Rows { Cozy = "Com capa", Tight = "Compacta", Cards = "Cartões" }
    /// Tela da música.
    Stage { Cover = "Capa", Vinyl = "Vinil", Tape = "Fita", Poster = "Cartaz", Words = "Letra gigante", Rack = "Aparelho", Magazine = "Revista", Orbit = "Órbita", Photo = "Foto", Console = "Terminal", Hole = "Buraco negro" }
    /// Fundo da janela.
    Back { Glow = "Luz da capa", Plain = "Liso", Cover = "Capa desfocada", Aurora = "Aurora", Fade = "Degradê", Grid = "Horizonte neon", Rays = "Raios", Picture = "Minha imagem", Space = "Espaço" }
    /// O que flutua no fundo.
    Air { None = "Nada", Dust = "Poeira", Stars = "Estrelas", Snow = "Neve", Embers = "Brasas", Bubbles = "Bolhas", Rain = "Chuva", Confetti = "Confete", Comets = "Cometas" }
    /// Textura por cima de tudo.
    Grain { None = "Nenhuma", Paper = "Papel", Scan = "Linhas de TV", Dots = "Retícula", Metal = "Metal escovado" }
    /// Medidor de som na tela da música.
    Meter { None = "Nenhum", Bars = "Barras", Mirror = "Espelhado", Wave = "Onda", Led = "Luzes" }
    /// Troca de página.
    Turn { None = "Direto", Fade = "Suave", Slide = "Deslizar", Rise = "Subir", Zoom = "Aproximar", Curtain = "Cortina", Sweep = "Varredura" }
    /// Troca de capa quando muda a música.
    Swap { None = "Direto", Fade = "Suave", Slide = "Deslizar", Flip = "Virar", Zoom = "Aproximar", Drop = "Cair", Swallow = "Engolir" }
    /// Jeito dos cartões e botões.
    Surface { Flat = "Cheio", Line = "Contorno", Glass = "Vidro", Hard = "Sombra dura", Soft = "Relevo" }
    /// Botão de tocar.
    Button { Round = "Redondo", Square = "Quadrado", Ring = "Aro", Bare = "Só o ícone" }
    /// Barra de tempo e de volume.
    Seek { Line = "Linha", Thick = "Grossa", Wave = "Onda", Led = "Blocos" }
    /// Cartão com o mouse em cima.
    Hover { Lift = "Levanta", Glow = "Acende", Zoom = "Cresce", None = "Nada" }
}

/// Letras que já vêm no Windows: normal, forte e título.
pub const FACES: [(&str, [&str; 3]); 20] = [
    ("Segoe UI", ["segoeui.ttf", "seguisb.ttf", "segoeuib.ttf"]),
    ("Bahnschrift", ["bahnschrift.ttf"; 3]),
    ("Georgia", ["georgia.ttf", "georgiab.ttf", "georgiab.ttf"]),
    ("Palatino", ["pala.ttf", "palab.ttf", "palab.ttf"]),
    ("Constantia", ["constan.ttf", "constanb.ttf", "constanb.ttf"]),
    ("Times", ["times.ttf", "timesbd.ttf", "timesbd.ttf"]),
    ("Trebuchet", ["trebuc.ttf", "trebucbd.ttf", "trebucbd.ttf"]),
    ("Verdana", ["verdana.ttf", "verdanab.ttf", "verdanab.ttf"]),
    ("Corbel", ["corbel.ttf", "corbelb.ttf", "corbelb.ttf"]),
    ("Candara", ["candara.ttf", "candarab.ttf", "candarab.ttf"]),
    ("Consolas", ["consola.ttf", "consolab.ttf", "consolab.ttf"]),
    ("Cascadia", ["cascadiamono.ttf"; 3]),
    ("Courier", ["cour.ttf", "courbd.ttf", "courbd.ttf"]),
    ("Impact", ["impact.ttf"; 3]),
    ("Arial Black", ["ariblk.ttf"; 3]),
    ("Comic Sans", ["comic.ttf", "comicbd.ttf", "comicbd.ttf"]),
    ("Segoe Print", ["segoepr.ttf", "segoeprb.ttf", "segoeprb.ttf"]),
    ("Segoe Script", ["segoesc.ttf", "segoescb.ttf", "segoescb.ttf"]),
    ("Ink Free", ["inkfree.ttf"; 3]),
    ("Gabriola", ["gabriola.ttf"; 3]),
];
/// Nome da letra que a pessoa trouxe de um arquivo.
pub const OWN_FACE: &str = crate::lang::mark("Minha letra");

pub type Rgb = [u8; 3];
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    pub name: String,
    pub bg: Rgb,
    pub side: Rgb,
    pub card: Rgb,
    pub line: Rgb,
    pub text: Rgb,
    pub sub: Rgb,
    pub ember: Rgb,
    /// A cor de destaque acompanha a capa.
    pub from_cover: bool,
    pub menu: Menu,
    pub bar: Bar,
    pub home: Home,
    pub rows: Rows,
    pub stage: Stage,
    pub back: Back,
    /// Força do fundo e quantidade do que flutua, de 0 a 100.
    pub force: u8,
    pub air: Air,
    pub amount: u8,
    pub grain: Grain,
    pub meter: Meter,
    pub turn: Turn,
    pub swap: Swap,
    /// Velocidade das animações, em porcento.
    pub pace: u8,
    pub body: String,
    pub title: String,
    /// Tamanho das letras, em porcento.
    pub letter: u8,
    pub caps: bool,
    /// Cantos: 0 reto, 100 o de sempre, 200 bem redondo.
    pub round: u8,
    pub surface: Surface,
    pub button: Button,
    pub seek: Seek,
    pub hover: Hover,
    /// Letra da música no meio, em vez de à esquerda.
    pub centered: bool,
    /// Tamanho da letra da música, em porcento.
    pub verse: u8,
    /// Arquivos da pessoa: não vão junto quando ela compartilha o tema.
    pub picture: PathBuf,
    pub own_face: PathBuf,
}
impl Default for Look {
    fn default() -> Self {
        let mut l = Self {
            name: "Brasa".into(),
            bg: [0; 3],
            side: [0; 3],
            card: [0; 3],
            line: [0; 3],
            text: [0; 3],
            sub: [0; 3],
            ember: [0; 3],
            from_cover: false,
            menu: Menu::Wide,
            bar: Bar::Dock,
            home: Home::Hero,
            rows: Rows::Cozy,
            stage: Stage::Cover,
            back: Back::Glow,
            force: 60,
            air: Air::None,
            amount: 50,
            grain: Grain::None,
            meter: Meter::None,
            turn: Turn::None,
            swap: Swap::None,
            pace: 100,
            body: "Segoe UI".into(),
            title: "Segoe UI".into(),
            letter: 100,
            caps: false,
            round: 100,
            surface: Surface::Flat,
            button: Button::Round,
            seek: Seek::Line,
            hover: Hover::Lift,
            centered: false,
            verse: 100,
            picture: PathBuf::new(),
            own_face: PathBuf::new(),
        };
        l.paint(&theme::THEMES[0].hue);
        l
    }
}
fn rgb(c: Color32) -> Rgb {
    [c.r(), c.g(), c.b()]
}
pub fn color(c: Rgb) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}
impl Look {
    /// Usa uma paleta pronta, sem mudar o resto.
    pub fn paint(&mut self, h: &Hue) {
        (self.bg, self.side, self.card, self.line, self.text, self.sub, self.ember) = (rgb(h.bg), rgb(h.side), rgb(h.card), rgb(h.line), rgb(h.text), rgb(h.sub), rgb(h.ember));
    }
    /// As cores prontas para a tela, com a leitura garantida.
    pub fn hue(&self, accent: Option<Color32>) -> Hue {
        let ember = accent.unwrap_or(color(self.ember));
        theme::settle(Hue { dark: true, bg: color(self.bg), side: color(self.side), card: color(self.card), line: color(self.line), text: color(self.text), sub: color(self.sub), ember, ink: Color32::BLACK, spark: ember })
    }
    /// A pessoa mexeu no fundo ou no texto: as cores do meio saem deles.
    pub fn blend(&mut self) {
        let (bg, card, text) = (color(self.bg), color(self.card), color(self.text));
        self.line = rgb(card.lerp_to_gamma(text, 0.12));
        self.sub = rgb(bg.lerp_to_gamma(text, 0.68))
    }
    /// O fundo é do tema; as páginas não acendem o delas.
    pub fn own_back(&self) -> bool {
        self.back != Back::Glow || self.air != Air::None
    }
    pub fn speed(&self) -> f32 {
        self.pace as f32 / 100.
    }
    /// Põe números e textos dentro do que o Lume aceita. Vale para arquivos que vieram de fora.
    pub fn tidy(&mut self) {
        self.name = self.name.chars().filter(|c| !c.is_control()).take(28).collect::<String>().trim().to_owned();
        if self.name.is_empty() {
            self.name = "Meu tema".into()
        }
        self.force = self.force.min(100);
        self.amount = self.amount.min(100);
        self.pace = self.pace.clamp(40, 200);
        self.letter = self.letter.clamp(85, 115);
        self.verse = self.verse.clamp(70, 160);
        self.round = self.round.min(200);
        for f in [&mut self.body, &mut self.title] {
            if f != OWN_FACE && !FACES.iter().any(|x| x.0 == f) {
                *f = FACES[0].0.into()
            }
        }
    }
    /// O tema como texto, para mandar a alguém. Sem nada que seja só deste PC.
    pub fn share(&self) -> String {
        let mut l = self.clone();
        l.picture = PathBuf::new();
        l.own_face = PathBuf::new();
        if l.back == Back::Picture {
            l.back = Back::Fade
        }
        for f in [&mut l.body, &mut l.title] {
            if f == OWN_FACE {
                *f = FACES[0].0.into()
            }
        }
        serde_json::to_string_pretty(&l).unwrap_or_default()
    }
    /// Lê um tema de fora. O que não der para entender fica como no tema padrão.
    pub fn receive(s: &str) -> Option<Self> {
        let v: serde_json::Value = serde_json::from_str(s).ok()?;
        // Precisa parecer um tema, e não um arquivo qualquer.
        v.get("bg")?;
        v.get("stage")?;
        let mut l: Look = crate::library::rescue(v);
        l.picture = PathBuf::new();
        l.own_face = PathBuf::new();
        l.tidy();
        Some(l)
    }
    pub fn read(p: &Path) -> Option<Self> {
        (std::fs::metadata(p).ok()?.len() < 200_000).then_some(())?;
        Self::receive(&std::fs::read_to_string(p).ok()?)
    }
}

thread_local!(static NOW: RefCell<Rc<Look>> = RefCell::new(Rc::new(Look::default())));
/// O visual em uso.
pub fn look() -> Rc<Look> {
    NOW.with_borrow(|l| l.clone())
}
/// Veste o visual. Devolve o que mudou: qualquer coisa e as letras.
pub fn wear(l: &Look) -> (bool, bool) {
    NOW.with_borrow_mut(|now| {
        if **now == *l {
            return (false, false);
        }
        let faces = (&now.body, &now.title, &now.own_face) != (&l.body, &l.title, &l.own_face);
        *now = Rc::new(l.clone());
        (true, faces)
    })
}

/// Os temas que vêm com o Lume. O primeiro é o Lume de sempre.
pub fn ready() -> &'static [Look] {
    static ALL: std::sync::OnceLock<Vec<Look>> = std::sync::OnceLock::new();
    ALL.get_or_init(|| {
        let c = |x: u32| [(x >> 16) as u8, (x >> 8) as u8, x as u8];
        let base = |name: &str, [bg, side, card, line, text, sub, ember]: [u32; 7], body: &str, title: &str| Look {
            name: name.into(),
            bg: c(bg),
            side: c(side),
            card: c(card),
            line: c(line),
            text: c(text),
            sub: c(sub),
            ember: c(ember),
            body: body.into(),
            title: title.into(),
            ..Look::default()
        };
        vec![
            Look::default(),
            Look {
                menu: Menu::Slim,
                home: Home::Shelf,
                stage: Stage::Vinyl,
                back: Back::Fade,
                force: 45,
                grain: Grain::Paper,
                turn: Turn::Fade,
                swap: Swap::Slide,
                surface: Surface::Soft,
                round: 80,
                ..base("Vitrola", [0xf1e7d6, 0xe6d8c2, 0xeadec9, 0xd2c0a4, 0x2c2016, 0x5f4c39, 0x9c3d16], "Georgia", "Georgia")
            },
            Look {
                bar: Bar::Side,
                home: Home::Mosaic,
                rows: Rows::Tight,
                stage: Stage::Tape,
                back: Back::Plain,
                grain: Grain::Metal,
                meter: Meter::Led,
                turn: Turn::Slide,
                swap: Swap::Drop,
                surface: Surface::Soft,
                button: Button::Square,
                seek: Seek::Thick,
                round: 50,
                ..base("Fita", [0x23324a, 0x1a2639, 0x2f4160, 0x43587a, 0xf6f2e9, 0xbcc5d1, 0xffa14a], "Bahnschrift", "Bahnschrift")
            },
            Look {
                menu: Menu::Slim,
                bar: Bar::Float,
                rows: Rows::Cards,
                stage: Stage::Orbit,
                back: Back::Grid,
                force: 75,
                air: Air::Stars,
                amount: 55,
                grain: Grain::Scan,
                meter: Meter::Mirror,
                turn: Turn::Zoom,
                swap: Swap::Zoom,
                surface: Surface::Line,
                button: Button::Ring,
                caps: true,
                round: 60,
                hover: Hover::Glow,
                centered: true,
                ..base("Neon", [0x0d0718, 0x08040f, 0x1c1030, 0x5a2f8c, 0xf7ecff, 0xb9a5d4, 0xff5fdc], "Bahnschrift", "Bahnschrift")
            },
            Look {
                menu: Menu::Top,
                bar: Bar::Float,
                home: Home::Mosaic,
                stage: Stage::Words,
                back: Back::Cover,
                force: 85,
                from_cover: true,
                turn: Turn::Rise,
                swap: Swap::Fade,
                surface: Surface::Glass,
                button: Button::Bare,
                round: 170,
                hover: Hover::Zoom,
                verse: 130,
                ..base("Vidro", [0x10131a, 0x0b0e14, 0x1d222d, 0x3a4252, 0xf6f8fc, 0xb8bfcc, 0x9cc4ff], "Segoe UI", "Segoe UI")
            },
            Look {
                menu: Menu::Top,
                bar: Bar::Thin,
                home: Home::Index,
                rows: Rows::Tight,
                stage: Stage::Magazine,
                back: Back::Plain,
                turn: Turn::Curtain,
                swap: Swap::Slide,
                surface: Surface::Line,
                button: Button::Bare,
                round: 0,
                hover: Hover::None,
                ..base("Revista", [0xf7f5f0, 0xf7f5f0, 0xebe7de, 0xc9c3b6, 0x111111, 0x524d46, 0xb80f2a], "Georgia", "Times")
            },
            Look {
                menu: Menu::Right,
                home: Home::Mosaic,
                rows: Rows::Cards,
                back: Back::Plain,
                grain: Grain::Dots,
                meter: Meter::Bars,
                turn: Turn::Slide,
                swap: Swap::Drop,
                pace: 130,
                surface: Surface::Hard,
                button: Button::Square,
                seek: Seek::Led,
                caps: true,
                round: 0,
                ..base("Bloco", [0xffd84a, 0xff9bd0, 0xfffdf5, 0x111111, 0x111111, 0x3a3215, 0x2323d6], "Trebuchet", "Arial Black")
            },
            Look {
                bar: Bar::Thin,
                home: Home::Index,
                rows: Rows::Tight,
                stage: Stage::Console,
                back: Back::Plain,
                grain: Grain::Scan,
                meter: Meter::Led,
                turn: Turn::Sweep,
                surface: Surface::Line,
                button: Button::Bare,
                seek: Seek::Led,
                round: 0,
                letter: 95,
                hover: Hover::None,
                ..base("Terminal", [0x030a05, 0x020703, 0x0a180d, 0x1c5a30, 0xc9ffd2, 0x82c490, 0x35ff6b], "Consolas", "Consolas")
            },
            Look {
                menu: Menu::Slim,
                bar: Bar::Thin,
                stage: Stage::Poster,
                back: Back::Cover,
                force: 45,
                air: Air::Dust,
                amount: 35,
                turn: Turn::Fade,
                swap: Swap::Fade,
                pace: 60,
                caps: true,
                round: 40,
                hover: Hover::Zoom,
                ..base("Cartaz", [0x0b0b0c, 0x060607, 0x1b1b1d, 0x353538, 0xffffff, 0xb9b9bd, 0xff6a4d], "Segoe UI", "Impact")
            },
            Look {
                menu: Menu::Wide,
                bar: Bar::Top,
                home: Home::Shelf,
                rows: Rows::Tight,
                stage: Stage::Rack,
                back: Back::Plain,
                grain: Grain::Metal,
                turn: Turn::Rise,
                swap: Swap::Drop,
                surface: Surface::Soft,
                seek: Seek::Thick,
                round: 40,
                ..base("Hi-Fi", [0x17140f, 0x0f0d0a, 0x272219, 0x4a4030, 0xf6ead2, 0xbcad8f, 0xffb547], "Trebuchet", "Trebuchet")
            },
            Look {
                menu: Menu::Right,
                bar: Bar::Float,
                home: Home::Mosaic,
                rows: Rows::Cards,
                stage: Stage::Photo,
                back: Back::Aurora,
                force: 70,
                air: Air::Bubbles,
                amount: 40,
                meter: Meter::Wave,
                turn: Turn::Rise,
                swap: Swap::Flip,
                surface: Surface::Glass,
                seek: Seek::Wave,
                round: 200,
                hover: Hover::Zoom,
                centered: true,
                ..base("Polaroid", [0xfdeef2, 0xfbdfe7, 0xfff8fa, 0xefc0cf, 0x3d2430, 0x73495b, 0xad2a60], "Candara", "Segoe Print")
            },
            Look {
                menu: Menu::Slim,
                bar: Bar::Float,
                home: Home::Hero,
                stage: Stage::Hole,
                back: Back::Space,
                force: 70,
                air: Air::Comets,
                amount: 40,
                meter: Meter::None,
                turn: Turn::Zoom,
                swap: Swap::Swallow,
                surface: Surface::Glass,
                button: Button::Ring,
                round: 130,
                hover: Hover::Glow,
                centered: true,
                ..base("Espaço", [0x05060e, 0x04050b, 0x121524, 0x2f3650, 0xf3f2ff, 0xabb1cb, 0xffab66], "Segoe UI", "Corbel")
            },
        ]
    })
}

/// Onde fica cada parte da janela.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Places {
    pub menu: Rect,
    pub bar: Rect,
    /// O que sobra para a página.
    pub page: Rect,
    /// O menu e a barra em uso: numa janela estreita, podem não ser os escolhidos.
    pub menu_kind: Menu,
    pub bar_kind: Bar,
}
/// Divide a janela. `now`: a tela da música, que não mostra o menu.
pub fn places(l: &Look, size: egui::Vec2, now: bool) -> Places {
    let (w, h) = (size.x, size.y);
    let whole = Rect::from_min_size(pos2(0., 0.), size);
    let (mut menu_kind, mut bar_kind) = (l.menu, l.bar);
    // O painel ao lado só cabe se a página ainda ficar confortável.
    let taken = match menu_kind {
        Menu::Wide | Menu::Right => 216.,
        Menu::Slim => 76.,
        Menu::Top => 0.,
    };
    if bar_kind == Bar::Side && w - taken < 304. + 620. {
        bar_kind = Bar::Dock
    }
    if bar_kind == Bar::Side && menu_kind == Menu::Right {
        menu_kind = Menu::Wide
    }
    let mut page = whole;
    let bar = match bar_kind {
        Bar::Dock => Rect::from_min_max(pos2(0., h - 96.), whole.max),
        Bar::Thin => Rect::from_min_max(pos2(0., h - 66.), whole.max),
        Bar::Float => {
            let bw = (w - 32.).min(1180.);
            Rect::from_min_size(pos2((w - bw) / 2., h - 100.), vec2(bw, 86.))
        }
        Bar::Top => Rect::from_min_size(whole.min, vec2(w, 92.)),
        Bar::Side => Rect::from_min_max(pos2(w - 304., 0.), whole.max),
    };
    match bar_kind {
        Bar::Dock | Bar::Thin | Bar::Float => page.max.y = bar.top(),
        Bar::Top => page.min.y = bar.bottom(),
        Bar::Side => page.max.x = bar.left(),
    }
    if bar_kind == Bar::Float {
        page.max.y -= 8.
    }
    let mut menu = page;
    match menu_kind {
        Menu::Wide => menu.max.x = page.left() + 216.,
        Menu::Slim => menu.max.x = page.left() + 76.,
        Menu::Right => menu.min.x = page.right() - 216.,
        Menu::Top => menu.max.y = page.top() + 62.,
    }
    if !now {
        match menu_kind {
            Menu::Wide | Menu::Slim => page.min.x = menu.right(),
            Menu::Right => page.max.x = menu.left(),
            Menu::Top => page.min.y = menu.bottom(),
        }
    }
    Places { menu, bar, page, menu_kind, bar_kind }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn themes_really_differ() {
        let all = ready();
        assert!(all.len() >= 8);
        for (i, a) in all.iter().enumerate() {
            let mut t = a.clone();
            t.tidy();
            assert_eq!(&t, a, "{} já vem dentro dos limites", a.name);
            assert_eq!(Look::receive(&a.share()).as_ref(), Some(a), "{} vai e volta inteiro", a.name);
            for b in &all[i + 1..] {
                // Mais que cor: a tela da música e a combinação de menu, barra e Início são outras.
                assert_ne!(a.name, b.name);
                assert_ne!((a.menu, a.bar, a.home, a.stage), (b.menu, b.bar, b.home, b.stage), "{} e {}", a.name, b.name);
                assert_ne!((a.stage, &a.title), (b.stage, &b.title), "{} e {}", a.name, b.name)
            }
        }
    }
    #[test]
    fn strange_files() {
        assert!(Look::receive("[]").is_none() && Look::receive("{\"nome\":1}").is_none() && Look::receive("nada").is_none());
        let l = Look::receive(r#"{"bg":[1,2,3],"stage":"nave","menu":"top","pace":255,"round":250,"title":"C:/x.ttf","name":"a\u0007bcdefghijklmnopqrstuvwxyz0123456789","picture":"C:/segredo.png","text":"azul"}"#).unwrap();
        assert_eq!((l.bg, l.stage, l.menu, l.pace, l.round), ([1, 2, 3], Stage::Cover, Menu::Top, 200, 200));
        assert_eq!((l.title.as_str(), l.name.chars().count(), l.picture.as_os_str().is_empty(), l.text), ("Segoe UI", 28, true, Look::default().text))
    }
    #[test]
    fn everything_fits() {
        for menu in Menu::ALL {
            for bar in Bar::ALL {
                for size in [vec2(860., 580.), vec2(1180., 780.), vec2(2560., 1400.)] {
                    for now in [false, true] {
                        let l = Look { menu: *menu, bar: *bar, ..Look::default() };
                        let p = places(&l, size, now);
                        assert!(p.page.width() >= 600. && p.page.height() >= 400., "{menu:?} {bar:?} {size:?}: {:?}", p.page);
                        assert!(!p.page.shrink(1.).intersects(p.bar) && (now || !p.page.shrink(1.).intersects(p.menu)))
                    }
                }
            }
        }
        // O tema de sempre continua no mesmo lugar.
        let p = places(&Look::default(), vec2(1180., 780.), false);
        assert_eq!((p.page.min, p.page.max), (pos2(216., 0.), pos2(1180., 684.)))
    }
}
