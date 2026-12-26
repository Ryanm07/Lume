//! Decide se um arquivo parece música. Só regras locais e explicáveis.
use crate::lang::mark;
use crate::tags::{Meta, ext, split_name, stem};
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Group {
    Music,
    Maybe,
    Ignored,
}

const SONG_DIRS: &[&str] = &["ost", "soundtrack", "soundtracks", "musicas", "músicas", "album", "albums", "álbum", "álbuns", "trilha", "trilhas", "discografia", "songs", "bgm"];
const EFFECT_DIRS: &[&str] = &[
    "sfx",
    "fx",
    "sounds",
    "sound",
    "sons",
    "efeitos",
    "effects",
    "foley",
    "bruto",
    "brutos",
    "raw",
    "voz",
    "vozes",
    "voice",
    "voices",
    "vo",
    "narracao",
    "narração",
    "narracoes",
    "dialogue",
    "previas",
    "prévias",
    "preview",
    "previews",
    "gravacoes",
    "gravações",
    "recordings",
    "whatsapp",
    "samples",
    "ringtones",
    "notifications",
    "captures",
    "capturas",
    "render",
    "renders",
    "mobile devices",
    "nvidia",
    "trabalho",
    "testes",
    "proxy",
    "cachedmedia",
];
const EFFECT_NAMES: &[&str] = &[
    "whatsapp",
    "ptt-",
    "aud-",
    "vid-",
    "vid_",
    "img_",
    "mvi_",
    "dji_",
    "gopr",
    "screenrecord",
    "screen recording",
    "captura",
    "gravação",
    "gravacao",
    "gravando",
    "recording",
    "voice",
    "narração",
    "narracao",
    "sound effect",
    "sfx",
    "previa",
    "prévia",
    "1920_1080",
    "_30fps",
    "_24fps",
    "_25fps",
    "_60fps",
];

fn words(s: &str) -> Vec<String> {
    s.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|x| !x.is_empty()).map(str::to_owned).collect()
}

/// Data com hora no nome, como as câmeras e os gravadores de tela fazem.
fn stamped(name: &str) -> bool {
    let d: Vec<&str> = name.split(|c: char| !c.is_ascii_digit()).filter(|x| !x.is_empty()).collect();
    let year = |x: &str| x.len() == 4 && (x.starts_with("20") || x.starts_with("19"));
    let two = |x: &str| x.len() <= 2;
    d.windows(2).any(|w| w[0].len() == 8 && w[0].starts_with("20") && w[1].len() == 6) || d.windows(5).any(|w| year(w[0]) && w[1..].iter().all(|x| two(x)))
}

/// `home_music` é a pasta Músicas do Windows. Estar nela diz pouco: muita gente grava ali.
pub fn classify(m: &Meta, home_music: &Path) -> (Group, i32, String) {
    let name = stem(&m.path);
    let low = name.to_lowercase();
    let e = ext(&m.path);
    let mut score = 0;
    let mut good: Vec<&str> = vec![];
    let mut bad: Vec<&str> = vec![];

    match m.secs {
        s if s < 1. => return (Group::Ignored, -100, mark("sem duração").into()),
        s if s < 30. => {
            score -= 70;
            bad.push(mark("curto demais"))
        }
        s if s < 75. => {
            score -= 20;
            bad.push(mark("curto"))
        }
        s if s <= 720. => {
            score += 20;
            good.push(mark("duração de música"))
        }
        s if s <= 1800. => {}
        _ => {
            score -= 15;
            bad.push(mark("muito longo"))
        }
    }
    let named = split_name(&name).is_some() && (name.starts_with("ES_") || !stamped(&name));
    let tag_artist = !m.artist.is_empty() && (m.tagged || !named);
    if tag_artist {
        score += 25;
        good.push(mark("tem artista"))
    }
    if !m.album.is_empty() {
        score += 20;
        good.push(mark("tem álbum"))
    }
    if m.has_cover {
        score += 10;
        good.push(mark("tem capa"))
    }
    if m.track > 0 {
        score += 5
    }
    if named {
        score += 15;
        good.push(mark("nome no formato artista e título"))
    }
    if m.path.with_extension("lrc").is_file() {
        score += 40;
        good.push(mark("tem letra ao lado"))
    }
    match e.as_str() {
        "mp3" | "flac" | "m4a" | "ogg" => score += 10,
        "mp4" => score -= 15,
        _ => score -= 10,
    }

    let dir = m.path.parent().unwrap_or(Path::new(""));
    let full = dir.to_string_lossy().to_lowercase().replace('/', "\\");
    if full.contains("steamapps\\music") {
        score += 45;
        good.push(mark("trilha sonora da Steam"))
    }
    // Só o que vem depois da pasta Músicas conta: ela mesma não é pista.
    let tail = dir.strip_prefix(home_music).unwrap_or(dir);
    let parts: Vec<String> = tail.components().map(|c| c.as_os_str().to_string_lossy().to_lowercase()).collect();
    let near = &parts[parts.len().saturating_sub(6)..];
    let has = |list: &[&str]| near.iter().any(|p| list.contains(&p.as_str()) || words(p).iter().any(|w| list.contains(&w.as_str())));
    if has(SONG_DIRS) || near.iter().any(|p| p == "music" || p == "música") {
        score += 30;
        good.push(mark("pasta de música"))
    }
    if has(EFFECT_DIRS) {
        score -= 45;
        bad.push(mark("pasta de gravações ou efeitos"))
    }
    // O Epidemic Sound põe data e hora no nome das versões adaptadas.
    if stamped(&name) && !name.starts_with("ES_") || EFFECT_NAMES.iter().any(|k| low.contains(k)) {
        score -= 60;
        bad.push(mark("nome de gravação ou efeito"))
    }
    let group = if score >= 45 {
        Group::Music
    } else if score >= 5 && m.secs >= 30. {
        Group::Maybe
    } else {
        Group::Ignored
    };
    let why = if group == Group::Ignored { &bad } else { &good };
    (group, score, if why.is_empty() { mark("poucas pistas").into() } else { why.join(", ") })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn m(path: &str, secs: f32, artist: &str, album: &str) -> Meta {
        Meta { path: path.into(), secs, artist: artist.into(), album: album.into(), tagged: !artist.is_empty(), ..Default::default() }
    }
    fn g(x: Meta) -> Group {
        classify(&x, Path::new(r"C:\U\Music")).0
    }
    #[test]
    fn songs() {
        assert_eq!(g(m(r"D:\SteamLibrary\steamapps\music\Celeste\01 Prologue.mp3", 80., "Lena Raine", "Celeste")), Group::Music);
        assert_eq!(g(m(r"C:\U\Downloads\Jogo\OST\004_VICE.mp3", 150., "", "")), Group::Music);
        assert_eq!(g(m(r"C:\U\Downloads\Eyes of Glory - Aakash Gandhi.mp3", 180., "", "")), Group::Music);
        assert_eq!(g(m(r"C:\U\Downloads\ES_Echo - Bonsaye - Adapted 2026-08-29 at 14.41.19 UTC.mp3", 206., "Bonsaye", "")), Group::Music);
        assert_eq!(g(m(r"C:\U\Downloads\a.flac", 200., "Alguém", "Disco")), Group::Music);
    }
    #[test]
    fn doubts() {
        assert_eq!(g(m(r"C:\U\Downloads\Ascent_of_the_Silver_Peak.mp3", 200., "", "")), Group::Maybe);
        assert_eq!(g(m(r"C:\U\Videos\clipe favorito.mp4", 210., "", "")), Group::Maybe);
    }
    #[test]
    fn noise() {
        for p in [
            r"C:\U\Videos\2026-07-07 13-58-06.mp4",
            r"C:\U\Videos\NVIDIA\Cyberpunk 2077\Cyberpunk 2077 2026.12.03 - 18.31.16.02.mp4",
            r"C:\U\Downloads\20261008_195059.mp4",
            r"C:\U\Downloads\WhatsApp Audio 2026-01-01.ogg",
            r"C:\U\Documents\jogo\sfx\golpe.wav",
            r"C:\U\Documents\filme\voz\cena 1.mp3",
        ] {
            assert_eq!(g(m(p, 200., "", "")), Group::Ignored, "{p}");
        }
        assert_eq!(g(m(r"C:\U\Downloads\clock-tick.mp3", 3., "", "")), Group::Ignored);
        assert_eq!(g(m(r"D:\Steam\common\Jogo\Audio\tiro.ogg", 1.2, "", "")), Group::Ignored);
    }
}
