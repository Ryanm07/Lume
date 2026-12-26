//! Idiomas do Lume. O texto em português é a chave; as outras línguas ficam em `lang.tsv`.
//! Só os textos do próprio Lume passam por aqui: nomes de músicas, artistas e pastas nunca são traduzidos.
use std::{
    collections::HashMap,
    fmt::Display,
    sync::{
        OnceLock,
        atomic::{AtomicUsize, Ordering::Relaxed},
    },
};

/// Código e nome de cada idioma, escrito nele mesmo.
pub const LANGS: [(&str, &str); 7] = [("pt-BR", "Português (Brasil)"), ("pt-PT", "Português (Portugal)"), ("en", "English"), ("es", "Español"), ("fr", "Français"), ("zh-CN", "中文"), ("ja", "日本語")];
/// Coluna de cada idioma no arquivo, na ordem de `LANGS`.
const COLUMN: [usize; 7] = [0, 4, 1, 2, 3, 5, 6];
static NOW: AtomicUsize = AtomicUsize::new(0);

type Table = HashMap<&'static str, [&'static str; 7]>;
/// Uma linha por texto: português, inglês, espanhol, francês, português de Portugal (vazio: igual ao do Brasil),
/// chinês e japonês, separados por tabulação. Depois de `|`, a chave diz de qual sentido da palavra se trata.
fn table() -> &'static Table {
    static ALL: OnceLock<Table> = OnceLock::new();
    ALL.get_or_init(|| {
        include_str!("lang.tsv")
            .lines()
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
            .map(|l| {
                let mut row = [""; 7];
                for (a, b) in row.iter_mut().zip(l.split('\t')) {
                    *a = b
                }
                let key = row[0];
                row[0] = key.split('|').next().unwrap_or(key);
                if row[4].is_empty() {
                    row[4] = row[0]
                }
                (key, row)
            })
            .collect()
    })
}
/// Marca um texto guardado em português que só é traduzido na hora de mostrar. O teste cobra a tradução dele.
pub const fn mark(s: &'static str) -> &'static str {
    s
}
/// O texto no idioma em uso. O que não está na lista volta como veio.
pub fn tr(s: &str) -> &str {
    table().get(s).map_or(s, |r| r[COLUMN[NOW.load(Relaxed)]])
}
/// Como `tr`, trocando cada `{}` pelo valor da vez, ou `{2}` pelo segundo quando a língua inverte a ordem.
pub fn trf(s: &str, values: &[&dyn Display]) -> String {
    let (mut out, mut rest, mut turn) = (String::new(), tr(s), 0);
    while let Some(a) = rest.find('{') {
        let Some(b) = rest[a..].find('}') else { break };
        out += &rest[..a];
        let n = rest[a + 1..a + b].parse::<usize>().unwrap_or_else(|_| {
            turn += 1;
            turn
        });
        if let Some(v) = values.get(n.wrapping_sub(1)) {
            out += &v.to_string()
        }
        rest = &rest[a + b + 1..]
    }
    out + rest
}
pub fn code() -> &'static str {
    LANGS[NOW.load(Relaxed)].0
}
/// Passa a usar o idioma deste código; vazio ou desconhecido vale o do Windows. Devolve se mudou.
pub fn set(code: &str) -> bool {
    let n = LANGS.iter().position(|l| l.0 == code).unwrap_or_else(windows);
    NOW.swap(n, Relaxed) != n
}
/// O idioma do Windows, ou inglês se o Lume não fala o dele.
fn windows() -> usize {
    let id = unsafe { windows::Win32::Globalization::GetUserDefaultUILanguage() };
    let code = match (id & 0x3ff, id) {
        (0x16, 0x0816) => "pt-PT",
        (0x16, _) => "pt-BR",
        (0x0a, _) => "es",
        (0x0c, _) => "fr",
        (0x04, _) => "zh-CN",
        (0x11, _) => "ja",
        _ => "en",
    };
    LANGS.iter().position(|l| l.0 == code).unwrap_or(0)
}
/// País escolhido no Windows, com duas letras. Serve para as sugestões do YouTube Music.
pub fn country() -> &'static str {
    static HERE: OnceLock<String> = OnceLock::new();
    HERE.get_or_init(|| {
        let mut b = [0u16; 16];
        let n = unsafe { windows::Win32::Globalization::GetUserDefaultGeoName(&mut b) }.max(1) as usize;
        let s = String::from_utf16_lossy(&b[..(n - 1).min(16)]);
        if s.len() == 2 && s.bytes().all(|c| c.is_ascii_uppercase()) { s } else { "US".into() }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;
    fn holes(s: &str) -> usize {
        s.matches('{').count()
    }
    /// Cada linha tem as sete colunas, sem chave repetida e com o mesmo número de lacunas.
    #[test]
    fn rows_are_whole() {
        let mut seen = HashSet::new();
        for l in include_str!("lang.tsv").lines().filter(|l| !l.is_empty() && !l.starts_with('#')) {
            let c: Vec<&str> = l.split('\t').collect();
            assert_eq!(c.len(), 7, "{l}");
            assert!(seen.insert(c[0]), "repetida: {}", c[0]);
            for (i, x) in c.iter().enumerate() {
                assert!(i == 4 || !x.trim().is_empty(), "falta a coluna {i}: {}", c[0]);
                assert!(i == 4 && x.is_empty() || holes(x) == holes(c[0]), "lacunas na coluna {i}: {}", c[0]);
            }
        }
        assert!(seen.len() > 400)
    }
    /// Todo texto marcado com `tr` ou `trf` no programa, e todo nome de opção, está na lista.
    #[test]
    fn every_text_is_there() {
        let mut all: Vec<String> = vec![];
        let mut dirs = vec![std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/src"))];
        while let Some(d) = dirs.pop() {
            for e in std::fs::read_dir(d).unwrap().flatten() {
                let p = e.path();
                if p.is_dir() {
                    dirs.push(p)
                } else if p.extension().is_some_and(|x| x == "rs") && !p.ends_with("lang.rs") {
                    let s = std::fs::read_to_string(p).unwrap();
                    for mark in ["tr(\"", "trf(\"", "trf(\n", "mark(\""] {
                        for part in s.split(mark).skip(1) {
                            let part = part.trim_start().trim_start_matches('"');
                            all.push(part.split('"').next().unwrap().to_owned())
                        }
                    }
                }
            }
        }
        use crate::look::*;
        for names in [Menu::NAMES, Bar::NAMES, Home::NAMES, Rows::NAMES, Stage::NAMES, Back::NAMES, Air::NAMES, Grain::NAMES, Meter::NAMES, Turn::NAMES, Swap::NAMES, Surface::NAMES, Button::NAMES, Seek::NAMES, Hover::NAMES] {
            all.extend(names.iter().map(|s| s.to_string()))
        }
        all.extend(crate::look::ready().iter().map(|l| l.name.clone()));
        all.extend(crate::theme::THEMES.iter().map(|t| t.name.to_owned()));
        all.extend(crate::eq::PRESETS.iter().map(|p| p.0.to_owned()));
        let gone: HashSet<&String> = all.iter().filter(|s| !table().contains_key(s.as_str())).collect();
        assert!(gone.is_empty(), "sem tradução: {gone:#?}")
    }
    #[test]
    fn values_can_change_order() {
        assert_eq!(trf("a {} b {}", &[&1, &"x"]), "a 1 b x");
        assert_eq!(trf("a {2} b {1}", &[&1, &"x"]), "a x b 1");
        assert_eq!(tr("Nome de uma música | ao vivo"), "Nome de uma música | ao vivo")
    }
}
