//! Leitura de etiquetas e capas. Nada aqui altera os arquivos da pessoa.
use lofty::{file::TaggedFileExt, prelude::*, probe::Probe};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Extensões que o decodificador deste app realmente toca.
pub const EXT: &[&str] = &["mp3", "flac", "wav", "m4a", "ogg", "aac", "aiff", "aif", "mp4"];

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Meta {
    pub path: PathBuf,
    pub size: u64,
    pub modified: u64,
    pub secs: f32,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub album_artist: String,
    pub track: u32,
    pub disc: u32,
    pub year: u32,
    pub has_cover: bool,
    /// O título veio do arquivo, não do nome dele.
    pub tagged: bool,
}

pub fn ext(p: &Path) -> String {
    p.extension().unwrap_or_default().to_string_lossy().to_ascii_lowercase()
}
pub fn stem(p: &Path) -> String {
    p.file_stem().unwrap_or_default().to_string_lossy().into_owned()
}
pub fn folder_name(p: &Path) -> String {
    p.parent().and_then(|x| x.file_name()).unwrap_or_default().to_string_lossy().into_owned()
}
fn clean(s: &str) -> String {
    s.chars().filter(|c| !c.is_control()).take(300).collect::<String>().trim().to_owned()
}

/// Nomes poloneses gravados com o código de letras errado: "Pawe³" volta a ser "Paweł".
/// Só mexe com prova: um "³" colado em letras, coisa que nenhum texto normal tem. `name`: é nome de gente.
pub fn mend(s: &str, name: bool) -> Option<String> {
    if !s.contains('³') {
        return None;
    }
    let c: Vec<char> = s.chars().collect();
    let letter = |i: usize| c.get(i).is_some_and(|x| x.is_alphabetic());
    let proof = (0..c.len()).any(|i| c[i] == '³' && i > 0 && letter(i - 1) && (letter(i + 1) || name && i > 2 && letter(i - 2) && letter(i - 3)));
    proof.then(|| {
        let fix = |x: char| "³ł¹ą£Ł¿ż¯Żæćêęñńó\u{f3}\u{9c}ś\u{8c}Ś\u{9f}ź\u{8f}Ź".chars().collect::<Vec<_>>().chunks(2).find(|p| p[0] == x).map_or(x, |p| p[1]);
        c.into_iter().map(fix).collect()
    })
}

/// Separa "Artista - Título". O Epidemic Sound usa a ordem inversa e o prefixo ES_.
pub fn split_name(stem: &str) -> Option<(String, String)> {
    let epidemic = stem.starts_with("ES_");
    let s = stem.strip_prefix("ES_").unwrap_or(stem);
    // "01 - ", "04. " e "004_" são número de faixa.
    let digits = s.chars().take_while(char::is_ascii_digit).count();
    let s = if (1..=3).contains(&digits) { s[digits..].trim_start_matches(['.', '-', '_', ' ', ')']) } else { s };
    let (a, b) = s.split_once(" - ")?;
    let (a, b) = (a.trim(), b.trim());
    let word = |x: &str| x.chars().filter(|c| c.is_alphabetic()).count() >= 2;
    if !word(a) || !word(b) {
        return None;
    }
    if epidemic {
        let artist = b.split(" - ").next().unwrap_or(b);
        Some((artist.to_owned(), a.to_owned()))
    } else {
        Some((a.to_owned(), b.to_owned()))
    }
}

/// Nome apresentável para um arquivo sem etiquetas.
pub fn nice(stem: &str) -> String {
    let s = stem.strip_prefix("ES_").unwrap_or(stem);
    let digits = s.chars().take_while(char::is_ascii_digit).count();
    let rest = s[digits..].trim_start_matches(['.', '-', '_', ' ', ')']);
    let s = if (1..=3).contains(&digits) && !rest.is_empty() { rest } else { s };
    s.replace('_', " ").split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Leitura tolerante: uma data escrita errada não pode esconder a música.
fn open(path: &Path) -> Option<lofty::file::TaggedFile> {
    let easy = lofty::config::ParseOptions::new().parsing_mode(lofty::config::ParsingMode::Relaxed);
    Probe::open(path).ok()?.options(easy).guess_file_type().ok()?.read().ok()
}

fn replay_number(s: &str) -> Option<f64> {
    let s = s.trim();
    let s = if s.to_ascii_lowercase().ends_with("db") { &s[..s.len() - 2] } else { s };
    s.trim().replace(',', ".").parse::<f64>().ok().filter(|n| n.is_finite())
}
pub(crate) fn replay_gain(path: &Path) -> Option<f32> {
    let opt = lofty::config::ParseOptions::new().read_cover_art(false).read_properties(false).parsing_mode(lofty::config::ParsingMode::Relaxed);
    let f = Probe::open(path).ok()?.options(opt).guess_file_type().ok()?.read().ok()?;
    for (gain, peak) in [(ItemKey::ReplayGainTrackGain, ItemKey::ReplayGainTrackPeak), (ItemKey::ReplayGainAlbumGain, ItemKey::ReplayGainAlbumPeak)] {
        for tag in f.tags() {
            if let Some(db) = tag.get_string(&gain).and_then(replay_number) {
                return Some(crate::volume::gain(db + crate::volume::REPLAY, tag.get_string(&peak).and_then(replay_number)));
            }
        }
    }
    None
}
/// Taxa de dados do áudio, em kbps.
pub fn kbps(path: &Path) -> Option<u32> {
    open(path)?.properties().audio_bitrate().filter(|k| *k > 0)
}

/// Duração da trilha de áudio de um MP4 ou M4A, lida direto da estrutura do arquivo.
pub fn mp4_audio(path: &Path) -> Option<f32> {
    use std::io::{Read, Seek, SeekFrom};
    if !matches!(ext(path).as_str(), "mp4" | "m4a") {
        return None;
    }
    type Part = ([u8; 4], u64, u64);
    fn parts(f: &mut std::fs::File, mut at: u64, end: u64) -> Vec<Part> {
        let mut out = vec![];
        while at + 8 <= end && out.len() < 5000 {
            let mut h = [0u8; 16];
            if f.seek(SeekFrom::Start(at)).is_err() || f.read_exact(&mut h[..8]).is_err() {
                break;
            }
            let mut size = u32::from_be_bytes(h[..4].try_into().unwrap()) as u64;
            let mut head = 8;
            if size == 1 {
                if f.read_exact(&mut h[8..]).is_err() {
                    break;
                }
                size = u64::from_be_bytes(h[8..].try_into().unwrap());
                head = 16
            } else if size == 0 {
                size = end - at
            }
            if size < head || size > end - at {
                break;
            }
            out.push((h[4..8].try_into().unwrap(), at + head, at + size));
            at += size
        }
        out
    }
    let mut f = std::fs::File::open(path).ok()?;
    let len = f.metadata().ok()?.len();
    let find = |list: Vec<Part>, name: &[u8; 4]| list.into_iter().find(|p| p.0 == *name);
    let moov = find(parts(&mut f, 0, len), b"moov")?;
    for trak in parts(&mut f, moov.1, moov.2).into_iter().filter(|p| p.0 == *b"trak") {
        let Some(mdia) = find(parts(&mut f, trak.1, trak.2), b"mdia") else { continue };
        let inside = parts(&mut f, mdia.1, mdia.2);
        let mut body = |name: &[u8; 4]| {
            let p = inside.iter().find(|p| p.0 == *name)?;
            let mut b = vec![0; (p.2 - p.1).min(36) as usize];
            f.seek(SeekFrom::Start(p.1)).ok()?;
            f.read_exact(&mut b).ok()?;
            Some(b)
        };
        if body(b"hdlr").and_then(|b| b.get(8..12).map(|x| x == b"soun")) != Some(true) {
            continue;
        }
        let b = body(b"mdhd")?;
        let n32 = |i: usize| Some(u32::from_be_bytes(b.get(i..i + 4)?.try_into().ok()?));
        let (scale, long) = if b.first() == Some(&1) { (n32(20)?, (n32(24)? as u64) << 32 | n32(28)? as u64) } else { (n32(12)?, n32(16)? as u64) };
        let secs = (long as f64 / scale.max(1) as f64) as f32;
        return (secs > 0. && secs < 400_000.).then_some(secs);
    }
    None
}

pub fn read(path: &Path, size: u64, modified: u64) -> Option<Meta> {
    let file = open(path);
    let secs = match &file {
        Some(f) if f.properties().sample_rate().unwrap_or(0) > 0 => f.properties().duration().as_secs_f32(),
        // O leitor de etiquetas não entende todo arquivo; o que o tocador abre ainda vale.
        _ => {
            let sound = crate::engine::decode(path).ok()?;
            mp4_audio(path).or_else(|| rodio::Source::total_duration(&sound).map(|d| d.as_secs_f32()))?
        }
    };
    let mut m = Meta { path: path.into(), size, modified, secs, ..Default::default() };
    if let Some(t) = file.as_ref().and_then(|f| f.primary_tag().or_else(|| f.first_tag())) {
        m.title = t.title().map(|x| clean(&x)).unwrap_or_default();
        m.artist = t.artist().map(|x| clean(&x)).unwrap_or_default();
        m.album = t.album().map(|x| clean(&x)).unwrap_or_default();
        m.album_artist = t.get_string(&ItemKey::AlbumArtist).map(clean).unwrap_or_default();
        m.track = t.track().unwrap_or(0);
        m.disc = t.disk().unwrap_or(0);
        m.year = t.year().unwrap_or(0);
        m.has_cover = !t.pictures().is_empty();
    }
    m.tagged = !m.title.is_empty();
    let stem = stem(path);
    if let Some((artist, title)) = split_name(&stem) {
        if m.title.is_empty() {
            m.title = title;
        }
        if m.artist.is_empty() {
            m.artist = artist;
        }
    }
    if m.title.is_empty() {
        m.title = nice(&stem);
    }
    Some(m)
}

const FOLDER_ART: &[&str] = &["cover", "folder", "front", "capa", "album", "albumart", "albumartlarge"];

pub fn embedded_cover(path: &Path) -> Option<Vec<u8>> {
    let file = open(path)?;
    let tag = file.primary_tag().or_else(|| file.first_tag())?;
    let front = tag.pictures().iter().find(|p| p.pic_type() == lofty::picture::PictureType::CoverFront);
    let pic = front.or_else(|| tag.pictures().first())?;
    (pic.data().len() < 20_000_000).then(|| pic.data().to_vec())
}

/// Imagem de capa na pasta da música, ou na pasta de cima quando esta é "CD1", "mp3"…
/// Pastas onde se guarda de tudo, como Downloads e a raiz de um disco.
pub fn general_folder(dir: &Path) -> bool {
    let home = std::env::var_os("USERPROFILE").map(PathBuf::from).unwrap_or_default();
    dir.parent().is_none() || dir == home || dir.parent() == Some(&home)
}

pub fn folder_cover(path: &Path) -> Option<PathBuf> {
    let look = |dir: &Path| {
        let mut found: Vec<(usize, PathBuf)> = std::fs::read_dir(dir)
            .ok()?
            .flatten()
            .take(3000)
            .map(|e| e.path())
            .filter(|p| matches!(ext(p).as_str(), "jpg" | "jpeg" | "png" | "webp"))
            .filter_map(|p| {
                let s = stem(&p).to_lowercase();
                FOLDER_ART.iter().position(|k| s == *k || s.starts_with(&format!("{k}_")) || s.starts_with(&format!("{k} "))).map(|i| (i, p))
            })
            .collect();
        found.sort();
        found.into_iter().next().map(|x| x.1)
    };
    let dir = path.parent()?;
    // Numa pasta geral, uma imagem "cover" qualquer não é a capa desta música.
    if general_folder(dir) {
        return None;
    }
    look(dir).or_else(|| {
        let n = dir.file_name()?.to_string_lossy().to_lowercase();
        let disc = n.starts_with("cd") || n.starts_with("disc") || EXT.contains(&n.as_str());
        if disc { look(dir.parent()?) } else { None }
    })
}

/// Letras .lrc: tempo em segundos e texto.
pub fn parse_lrc(text: &str) -> Vec<(f32, String)> {
    let mut out = vec![];
    let mut offset = 0.;
    for row in text.trim_start_matches('\u{feff}').lines().take(20_000) {
        let mut r = row.trim();
        let mut times = vec![];
        while let Some((tag, tail)) = r.strip_prefix('[').and_then(|x| x.split_once(']')) {
            r = tail;
            if let Some((m, s)) = tag.split_once(':') {
                if m == "offset" {
                    offset = s.trim().parse::<i32>().unwrap_or(0) as f32 / 1000.;
                }
                if let (Ok(min), Ok(sec)) = (m.parse::<u16>(), s.parse::<f32>())
                    && (0.0..60.).contains(&sec)
                {
                    times.push(min as f32 * 60. + sec);
                }
            }
        }
        if !r.trim().is_empty() {
            out.extend(times.into_iter().take(20).map(|t| (t, r.trim().chars().take(400).collect())));
        }
    }
    for (t, _) in &mut out {
        *t = (*t - offset).max(0.);
    }
    out.sort_by(|a: &(f32, String), b| a.0.total_cmp(&b.0));
    out
}

pub fn lyrics(path: &Path) -> Vec<(f32, String)> {
    let side = path.with_extension("lrc");
    if std::fs::metadata(&side).is_ok_and(|m| m.len() < 2_000_000)
        && let Ok(bytes) = std::fs::read(&side)
    {
        return parse_lrc(&String::from_utf8_lossy(&bytes));
    }
    let read = || {
        let file = open(path)?;
        let tag = file.primary_tag().or_else(|| file.first_tag())?;
        let text = tag.get_string(&ItemKey::Lyrics)?.to_owned();
        let timed = parse_lrc(&text);
        Some(if timed.is_empty() { text.lines().take(2000).map(|l| (-1., l.trim().to_owned())).collect() } else { timed })
    };
    read().unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_gain() {
        assert_eq!(replay_number(" +3,5 dB "), Some(3.5));
        assert_eq!(replay_number("-6.02DB"), Some(-6.02));
        assert_eq!(replay_number("NaN"), None);
    }
    #[test]
    fn polish_names() {
        for (bad, name, good) in [("Pawe³ B³aszczak", true, "Paweł Błaszczak"), ("Pawe³ Blaszczak", true, "Paweł Blaszczak"), ("B³êkitna ³¹ka", false, "Błękitna łąka")] {
            assert_eq!(mend(bad, name).as_deref(), Some(good))
        }
        for (s, name) in [("10 m³", true), ("Love³", false), ("Você", true), ("El Niño", true), ("x³", true), ("cm³ de água", true)] {
            assert_eq!(mend(s, name), None, "{s}")
        }
    }
    #[test]
    fn names() {
        let s = |x| split_name(x).map(|(a, b)| format!("{a}|{b}"));
        assert_eq!(s("Lena Raine - Prologue").as_deref(), Some("Lena Raine|Prologue"));
        assert_eq!(s("ES_Defender - Coma Svensson").as_deref(), Some("Coma Svensson|Defender"));
        assert_eq!(s("04 - Paul Leonard-Morgan - The Streets").as_deref(), Some("Paul Leonard-Morgan|The Streets"));
        assert_eq!(s("2026-07-07 13-58-06"), None);
        assert_eq!(s("narracao"), None);
        assert_eq!(nice("004_VICE"), "VICE");
        assert_eq!(nice("1999"), "1999");
        assert_eq!(nice("99"), "99");
    }
    #[test]
    fn lrc() {
        let l = parse_lrc("[offset:100]\n[00:02.50][00:01.10]Teste\n[ar:nome]\n[00:66]X");
        assert_eq!(l.len(), 2);
        assert!((l[0].0 - 1.).abs() < 0.01);
    }
}

#[cfg(test)]
mod mp4_tests {
    #[test]
    fn audio_track_length() {
        fn part(name: &[u8; 4], body: Vec<u8>) -> Vec<u8> {
            [((body.len() + 8) as u32).to_be_bytes().to_vec(), name.to_vec(), body].concat()
        }
        fn track(kind: &[u8; 4], scale: u32, long: u32) -> Vec<u8> {
            let hdlr = part(b"hdlr", [vec![0; 8], kind.to_vec(), vec![0; 13]].concat());
            let mdhd = part(b"mdhd", [vec![0; 12], scale.to_be_bytes().to_vec(), long.to_be_bytes().to_vec(), vec![0; 4]].concat());
            part(b"trak", part(b"mdia", [mdhd, hdlr].concat()))
        }
        let p = std::env::temp_dir().join(format!("lume-teste-{}.mp4", std::process::id()));
        let video = track(b"vide", 90_000, 90_000 * 60);
        std::fs::write(&p, [part(b"mdat", vec![0; 50]), part(b"moov", [video.clone(), track(b"soun", 48_000, 48_000 * 32)].concat())].concat()).unwrap();
        assert_eq!(super::mp4_audio(&p), Some(32.));
        std::fs::write(&p, part(b"moov", video)).unwrap();
        assert_eq!(super::mp4_audio(&p), None);
        // Tamanhos absurdos não podem travar nem quebrar.
        std::fs::write(&p, [255u8; 64]).unwrap();
        assert_eq!(super::mp4_audio(&p), None);
        std::fs::remove_file(&p).unwrap();
    }
}
