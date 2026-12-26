//! Letra com o tempo de cada verso, do LRCLIB: catálogo público e aberto, sem conta nem chave.
//! Só é consultado com permissão, e recebe apenas artista, título e duração.
use crate::{
    tags,
    tube::{same, words},
};
use serde::Deserialize;
use std::{
    sync::{Arc, OnceLock},
    time::Duration,
};

pub type Timed = Arc<Vec<(f32, String)>>;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Found {
    #[serde(default)]
    track_name: String,
    #[serde(default)]
    artist_name: String,
    #[serde(default)]
    duration: f32,
    synced_lyrics: Option<String>,
}
impl Found {
    fn timed(&self) -> Option<Timed> {
        let l = tags::parse_lrc(self.synced_lyrics.as_ref()?);
        (l.len() > 2).then(|| Arc::new(l))
    }
}

/// `Err` quando o site não respondeu; `Ok(None)` quando ele não tem a letra.
#[allow(clippy::result_unit_err)] // só interessa se vale tentar de novo
pub fn find(artist: &str, title: &str, secs: f32) -> Result<Option<Timed>, ()> {
    static HTTP: OnceLock<Option<reqwest::blocking::Client>> = OnceLock::new();
    let http = HTTP
        .get_or_init(|| {
            reqwest::blocking::Client::builder()
                .user_agent(concat!("Lume/", env!("CARGO_PKG_VERSION")))
                .https_only(true)
                .redirect(reqwest::redirect::Policy::none())
                .connect_timeout(Duration::from_secs(4))
                .timeout(Duration::from_secs(12))
                .pool_max_idle_per_host(1)
                .build()
                .ok()
        })
        .as_ref()
        .ok_or(())?;
    let ask = |path: &str, q: &[(&str, &str)]| {
        let r = http.get(format!("https://lrclib.net/api/{path}")).query(q).send().map_err(|_| ())?;
        match r.status().as_u16() {
            200 => r.text().map(Some).map_err(|_| ()),
            400 | 404 => Ok(None),
            _ => Err(()),
        }
    };
    let title = short(title);
    let length = format!("{}", secs.round() as u32);
    if let Some(t) = ask("get", &[("artist_name", artist), ("track_name", &title), ("duration", &length)])?
        && let Ok(f) = serde_json::from_str::<Found>(&t)
        && let Some(l) = f.timed()
    {
        return Ok(Some(l));
    }
    let main = first(artist);
    let list = ask("search", &[("artist_name", main), ("track_name", &title)])?.unwrap_or_default();
    Ok(best(&list, main, &title, secs))
}
/// Primeiro nome de "Natiruts e Amani Kush" ou "Jorge & Mateus": cada site junta os artistas de um jeito.
fn first(artist: &str) -> &str {
    // O YouTube junta os nomes no idioma do Lume. "和" também aparece dentro de nomes, então só vale em chinês.
    let and = if crate::lang::code() == "zh-CN" { "和" } else { "、" };
    [",", "&", ";", "、", and, " e ", " y ", " et ", " and ", " feat", " part"].iter().filter_map(|s| artist.find(s)).filter(|i| *i > 0).min().map_or(artist, |i| &artist[..i]).trim()
}
/// Título sem o que vem entre parênteses ou colchetes, como "(Ao Vivo)" e "[Clipe Oficial]" no fim.
fn short(title: &str) -> String {
    let t = title.split(['(', '[']).next().unwrap_or_default().trim();
    if t.is_empty() { title.trim() } else { t }.to_owned()
}
/// A gravação certa é a de mesma duração: outra versão teria os versos fora de hora.
fn best(list: &str, artist: &str, title: &str, secs: f32) -> Option<Timed> {
    let (t, a) = (words(title), words(artist));
    let mut l: Vec<Found> = serde_json::from_str(list).ok()?;
    l.retain(|f| (f.duration - secs).abs() <= 2.5 && f.synced_lyrics.is_some() && same(&words(&f.track_name), &t) && same(&words(&f.artist_name), &a));
    l.sort_by(|x, y| (x.duration - secs).abs().total_cmp(&(y.duration - secs).abs()));
    l.iter().find_map(Found::timed)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn picks_same_recording() {
        let lrc = "[00:01.00] um\\n[00:02.00] dois\\n[00:03.00] três";
        let song = |artist: &str, secs: f32| format!(r#"{{"trackName":"Canção","artistName":"{artist}","duration":{secs},"syncedLyrics":"{lrc}"}}"#);
        let list = format!(r#"[{},{},{{"trackName":"Canção","artistName":"Fulana","duration":200,"syncedLyrics":null}}]"#, song("Fulana", 240.), song("Outra", 200.));
        assert!(best(&list, "Fulana", "Canção", 200.).is_none());
        assert_eq!(best(&list, "Fulana", "Cancao", 241.).unwrap().len(), 3);
        assert!(best("erro", "a", "b", 1.).is_none());
        assert_eq!(short("Tempo Perdido (Ao Vivo) [HD]"), "Tempo Perdido");
        assert_eq!([first("Natiruts e Amani Kush"), first("Jorge & Mateus"), first("Skank")], ["Natiruts", "Jorge", "Skank"]);
        assert_eq!([first("Wisin y Yandel"), first("DUPÊ、Bagua Records和Ayrton Viola"), first("和田光司")], ["Wisin", "DUPÊ", "和田光司"]);
        assert_eq!(short("(I Can't Get No) Satisfaction"), "(I Can't Get No) Satisfaction");
    }
}
