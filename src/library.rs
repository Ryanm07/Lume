//! Biblioteca, preferências e índices usados pela tela.
use crate::{classify::Group, engine::Repeat, look::Look, scan::Track, theme::THEMES};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    path::{Path, PathBuf},
};

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Prefs {
    pub welcomed: bool,
    /// Código do idioma. Vazio: ninguém escolheu ainda, vale o do Windows.
    pub lang: String,
    pub folders: Vec<PathBuf>,
    pub volume: f32,
    pub shuffle: bool,
    pub repeat: Repeat,
    pub device: String,
    pub original_rate: bool,
    pub online_covers: bool,
    pub other_players: bool,
    pub likes: HashSet<PathBuf>,
    pub recent: Vec<PathBuf>,
    /// Decisões da pessoa sempre vencem a classificação automática.
    pub decided: HashMap<PathBuf, Group>,
    pub sort: u8,
    /// 0 nome, 1 mais músicas, 2 mais novos.
    pub artist_sort: u8,
    pub artist_albums: bool,
    /// A pessoa conectou o YouTube Music, sabendo que o caminho não é oficial.
    pub tube: bool,
    /// 0 automático, 1 leve, 2 médio, 3 completo.
    pub effects: u8,
    /// O fundo e a capa mexem com a música.
    pub motion: bool,
    /// Pedir ao YouTube o som de alta qualidade da conta Premium.
    pub best_sound: bool,
    /// Legenda no clipe, quando houver.
    pub captions: bool,
    /// Imagem do clipe: 0 automática, 1 máxima, 2 economia.
    pub quality: u8,
    /// Procurar no LRCLIB a letra com o tempo de cada verso.
    pub timed_lyrics: bool,
    /// O visual em uso e os que a pessoa guardou.
    #[serde(deserialize_with = "gently")]
    pub look: Look,
    #[serde(deserialize_with = "gently_all")]
    pub looks: Vec<Look>,
    /// Esconder e pular músicas marcadas como explícitas.
    pub clean: bool,
    pub tray: bool,
    pub startup: bool,
    pub updates: bool,
    pub normalize: bool,
    pub eq: bool,
    pub bands: Vec<f32>,
    /// Equalizador também no player do YouTube.
    pub eq_tube: bool,
    /// Procurar a foto dos artistas do PC no YouTube Music.
    pub faces: bool,
    /// Segundos de mistura entre as músicas do PC.
    pub fade: u8,
    /// O clipe continua aberto na próxima música.
    pub keep_clip: bool,
    pub discord: bool,
    /// Atalhos trocados pela pessoa: ação e teclas.
    pub keys: BTreeMap<String, String>,
    /// Mini player: 0 cartão, 1 fininho.
    pub mini: u8,
    pub mini_top: bool,
    /// Pasta dos downloads. Vazia: Músicas\Lume.
    pub saves: PathBuf,
    /// 0 M4A como veio, 1 MP3.
    pub save_kind: u8,
}
/// Lê as preferências. Um campo estragado volta ao de fábrica sozinho; o resto fica como a pessoa deixou.
pub fn prefs(p: &Path) -> Prefs {
    let Some(v) = load::<serde_json::Value>(p) else { return Prefs::default() };
    if v.get("look").is_some() {
        return rescue(v);
    }
    // Até a versão 0.13 o tema era um número: guarda uma cópia e traz as cores para o visual novo.
    let old = p.with_extension("0.13.json");
    if !old.exists() {
        let _ = std::fs::copy(p, old);
    }
    let n = |k: &str| v[k].as_u64().unwrap_or(0) as usize;
    let (theme, accent) = (n("theme"), n("accent"));
    let own: Option<[u8; 3]> = serde_json::from_value(v["own_accent"].clone()).ok();
    let mut p: Prefs = rescue(v);
    p.look.paint(&THEMES.get(theme).unwrap_or(&THEMES[0]).hue);
    p.look.from_cover = accent == 2;
    if let (1, Some(c)) = (accent, own) {
        p.look.ember = c
    }
    p
}
/// Lê um visual campo por campo: um estragado não derruba os outros.
fn gently<'a, D: serde::Deserializer<'a>>(d: D) -> Result<Look, D::Error> {
    let mut l: Look = rescue(Deserialize::deserialize(d)?);
    l.tidy();
    Ok(l)
}
fn gently_all<'a, D: serde::Deserializer<'a>>(d: D) -> Result<Vec<Look>, D::Error> {
    let all: Vec<serde_json::Value> = Deserialize::deserialize(d)?;
    Ok(all
        .into_iter()
        .take(200)
        .map(|v| {
            let mut l: Look = rescue(v);
            l.tidy();
            l
        })
        .collect())
}
pub fn rescue<T: serde::de::DeserializeOwned + Default>(v: serde_json::Value) -> T {
    use serde_json::{Map, Value, from_value};
    from_value(v.clone()).unwrap_or_else(|_| {
        let Value::Object(all) = v else { return T::default() };
        let good: Map<String, Value> = all.into_iter().filter(|(k, v)| from_value::<T>(Value::Object(Map::from_iter([(k.clone(), v.clone())]))).is_ok()).collect();
        from_value(Value::Object(good)).unwrap_or_default()
    })
}
impl Default for Prefs {
    fn default() -> Self {
        Self {
            welcomed: false,
            lang: String::new(),
            folders: vec![],
            volume: 0.7,
            shuffle: false,
            repeat: Repeat::Off,
            device: String::new(),
            original_rate: false,
            online_covers: false,
            other_players: true,
            likes: HashSet::new(),
            recent: vec![],
            decided: HashMap::new(),
            sort: 0,
            artist_sort: 0,
            artist_albums: false,
            tube: false,
            effects: 0,
            motion: false,
            best_sound: true,
            captions: false,
            quality: 0,
            timed_lyrics: false,
            look: Look::default(),
            looks: vec![],
            clean: false,
            tray: false,
            startup: false,
            updates: false,
            normalize: true,
            eq: false,
            bands: vec![0.; 10],
            eq_tube: false,
            faces: false,
            fade: 0,
            keep_clip: true,
            discord: false,
            keys: BTreeMap::new(),
            mini: 0,
            mini_top: true,
            saves: PathBuf::new(),
            save_kind: 0,
        }
    }
}

#[derive(Clone, Default)]
pub struct Album {
    pub name: String,
    pub artist: String,
    pub year: u32,
    pub tracks: Vec<usize>,
}
#[derive(Default)]
pub struct Library {
    pub all: Vec<Track>,
    pub by_path: HashMap<PathBuf, usize>,
    pub songs: Vec<usize>,
    pub maybe: Vec<usize>,
    pub ignored: Vec<usize>,
    pub albums: Vec<Album>,
    pub artists: Vec<(String, Vec<usize>)>,
    /// Muda sempre que o conteúdo muda; a tela usa para saber quando refazer listas.
    pub version: u64,
    pub newest: Vec<usize>,
    is_song: Vec<bool>,
    album_of: Vec<Option<usize>>,
    hay: Vec<String>,
}

/// Minúsculas e sem acento, para a busca achar "musica" em "Música".
pub fn plain(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .map(|c| match c {
            'á' | 'à' | 'â' | 'ã' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' => 'i',
            'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
            'ú' | 'ù' | 'û' | 'ü' => 'u',
            'ç' | 'ć' | 'č' => 'c',
            'ñ' | 'ń' => 'n',
            'ł' => 'l',
            'ą' => 'a',
            'ę' => 'e',
            'ś' | 'š' => 's',
            'ź' | 'ż' | 'ž' => 'z',
            c => c,
        })
        .collect()
}

/// Artista principal: "Fulano feat. Beltrano" fica com o Fulano.
pub fn main_artist(s: &str) -> &str {
    let low = s.to_ascii_lowercase();
    let cut = [" feat.", " feat ", " ft.", " ft ", " featuring ", "(feat", "(ft", "[feat", "[ft", ";", " / "].iter().filter_map(|k| low.find(k)).min().unwrap_or(s.len());
    let name = s[..cut].trim();
    if name.is_empty() { s.trim() } else { name }
}

/// Pasta do álbum, ignorando divisões como "CD1".
fn album_folder(p: &Path) -> PathBuf {
    let d = p.parent().unwrap_or(p);
    let n = d.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
    let disc = ["cd", "disc", "disco", "disk"].iter().any(|k| n.strip_prefix(k).is_some_and(|x| x.trim().parse::<u8>().is_ok()));
    if disc { d.parent().unwrap_or(d) } else { d }.to_path_buf()
}

impl Library {
    pub fn new(all: Vec<Track>, prefs: &Prefs) -> Self {
        let mut l = Library { all, ..Default::default() };
        l.index(prefs);
        l
    }
    pub fn index(&mut self, prefs: &Prefs) {
        // Também conserta o que foi lido por versões antigas.
        for m in self.all.iter_mut().map(|t| &mut t.meta) {
            for (s, name) in [(&mut m.artist, true), (&mut m.album_artist, true), (&mut m.title, false), (&mut m.album, false)] {
                if let Some(x) = crate::tags::mend(s, name) {
                    *s = x
                }
            }
        }
        self.by_path = self.all.iter().enumerate().map(|(i, t)| (t.meta.path.clone(), i)).collect();
        for v in [&mut self.songs, &mut self.maybe, &mut self.ignored] {
            v.clear()
        }
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        self.version = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        self.is_song = vec![false; self.all.len()];
        self.album_of = vec![None; self.all.len()];
        self.hay = self
            .all
            .iter()
            .map(|t| {
                let m = &t.meta;
                plain(&format!("{} {} {} {}", m.title, m.artist, m.album, m.album_artist))
            })
            .collect();
        let mut albums: Vec<Album> = vec![];
        let mut keys: HashMap<(String, String), usize> = HashMap::new();
        let mut artists: BTreeMap<String, (String, Vec<usize>)> = BTreeMap::new();
        for (i, t) in self.all.iter().enumerate() {
            let decided = prefs.decided.get(&t.meta.path);
            // Uma cópia só aparece se a pessoa pediu por ela.
            if t.twin && decided != Some(&Group::Music) {
                continue;
            }
            match decided.unwrap_or(&t.group) {
                Group::Maybe => self.maybe.push(i),
                Group::Ignored => self.ignored.push(i),
                Group::Music => {
                    self.songs.push(i);
                    let m = &t.meta;
                    self.is_song[i] = true;
                    if !m.album.is_empty() && !matches!(plain(&m.album).as_str(), "none" | "unknown" | "unknown album" | "album desconhecido") {
                        // Mesmo nome e mesma pasta, ou mesmo nome e mesmo artista, é o mesmo álbum.
                        let folder = album_folder(&m.path);
                        let name = plain(&m.album);
                        let mut ways = vec![];
                        if !crate::tags::general_folder(&folder) {
                            ways.push((name.clone(), folder.display().to_string()))
                        }
                        let who = if m.album_artist.is_empty() { &m.artist } else { &m.album_artist };
                        if !who.is_empty() || ways.is_empty() {
                            ways.push((name, format!("por {}", plain(who))))
                        }
                        let at = ways.iter().find_map(|k| keys.get(k).copied()).unwrap_or_else(|| {
                            albums.push(Album { name: m.album.clone(), artist: m.album_artist.clone(), ..Default::default() });
                            albums.len() - 1
                        });
                        for k in ways {
                            keys.entry(k).or_insert(at);
                        }
                        let a = &mut albums[at];
                        a.year = a.year.max(m.year);
                        a.tracks.push(i)
                    }
                    if !m.artist.is_empty() {
                        let name = main_artist(&m.artist);
                        artists.entry(plain(name)).or_insert_with(|| (name.to_owned(), vec![])).1.push(i)
                    }
                }
            }
        }
        self.albums = albums
            .into_iter()
            .map(|mut a| {
                a.tracks.sort_by_key(|i| {
                    let m = &self.all[*i].meta;
                    (m.disc, m.path.parent().map(Path::to_path_buf), m.track, m.path.clone())
                });
                if a.artist.is_empty() {
                    let first = &self.all[a.tracks[0]].meta.artist;
                    a.artist = if a.tracks.iter().all(|i| self.all[*i].meta.artist == *first) { first.clone() } else { crate::lang::tr("Vários artistas").into() }
                }
                a
            })
            .collect();
        self.albums.sort_by_cached_key(|a| (plain(&a.name), plain(&a.artist)));
        for (n, a) in self.albums.iter().enumerate() {
            for i in &a.tracks {
                self.album_of[*i] = Some(n)
            }
        }
        self.artists = artists.into_values().collect();
        self.newest = self.songs.clone();
        self.newest.sort_by_key(|i| std::cmp::Reverse(self.all[*i].meta.modified))
    }
    pub fn get(&self, p: &Path) -> Option<&Track> {
        self.by_path.get(p).map(|i| &self.all[*i])
    }
    pub fn matches(&self, i: usize, words: &[String]) -> bool {
        words.iter().all(|w| self.hay[i].contains(w))
    }
    /// Como `matches`, olhando também o nome do arquivo e as pastas.
    pub fn matches_file(&self, i: usize, words: &[&str]) -> bool {
        let p = plain(&self.all[i].meta.path.to_string_lossy());
        words.iter().all(|w| self.hay[i].contains(w) || p.contains(w))
    }
    pub fn is_song(&self, i: usize) -> bool {
        self.is_song.get(i).copied().unwrap_or(false)
    }
    pub fn album_of(&self, i: usize) -> Option<usize> {
        self.album_of.get(i).copied().flatten()
    }
}

pub fn load<T: serde::de::DeserializeOwned>(p: &Path) -> Option<T> {
    let bytes = std::fs::read(p).ok()?;
    match serde_json::from_slice(&bytes) {
        Ok(v) => Some(v),
        Err(_) => {
            // Guarda o arquivo ilegível em vez de sobrescrever as escolhas da pessoa.
            let _ = std::fs::rename(p, p.with_extension("com-erro.json"));
            None
        }
    }
}
pub fn store<T: Serialize>(p: &Path, v: &T) -> std::io::Result<()> {
    if let Some(d) = p.parent() {
        std::fs::create_dir_all(d)?
    }
    let tmp = p.with_extension("tmp");
    std::fs::write(&tmp, serde_json::to_vec(v)?)?;
    std::fs::rename(tmp, p)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tags::Meta;
    fn t(p: &str, artist: &str, album: &str, group: Group, twin: bool) -> Track {
        Track { meta: Meta { path: p.into(), artist: artist.into(), album: album.into(), title: p.into(), ..Default::default() }, group, why: String::new(), twin }
    }
    #[test]
    fn reads_122_profile() {
        let json = serde_json::json!({"welcomed":true,"lang":"pt-BR","folders":["D:\\Música"],"likes":["D:\\Música\\Ação.mp3"],"effects":1,"volume":0.63,"fade":3,"look":{"name":"Brasa","round":100},"looks":[{"name":"Personalizado","round":43}],"keys":{"mini":"Ctrl+M"}});
        let p: Prefs = rescue(json);
        assert!(p.welcomed && p.likes.contains(Path::new(r"D:\Música\Ação.mp3")));
        assert_eq!((p.volume, p.effects, p.fade, p.look.round, p.looks[0].round), (0.63, 1, 3, 100, 43));
        assert_eq!(p.looks[0].name, "Personalizado");
        assert_eq!(p.keys["mini"], "Ctrl+M");
        assert!(!p.updates && !p.tray && !p.startup);
    }
    #[test]
    fn a_broken_field_does_not_take_the_rest() {
        use serde_json::json;
        // Como a 0.12 gravava.
        let old = json!({"welcomed": true, "folders": ["C:\\m"], "volume": 0.4, "shuffle": true, "repeat": "One", "device": "", "likes": ["C:\\m\\1.mp3"], "recent": [], "decided": {"C:\\m\\2.wav": "Ignored"}, "tube": true, "effects": 2});
        let p: Prefs = rescue(old.clone());
        assert!(p.welcomed && p.keep_clip && p.mini_top && !p.eq && p.look == Look::default() && p.bands.len() == 10 && p.repeat == Repeat::One);
        // Lixo nos campos novos e num antigo: só eles voltam ao de fábrica.
        let mut bad = old;
        for (k, v) in [("look", json!("x")), ("looks", json!(7)), ("bands", json!({"a": 1})), ("keys", json!(3)), ("fade", json!(-4)), ("repeat", json!("Sempre"))] {
            bad[k] = v
        }
        let p: Prefs = rescue(bad);
        assert_eq!((p.volume, p.likes.len(), p.decided.len(), p.folders.len(), p.effects, p.shuffle), (0.4, 1, 1, 1, 2, true));
        assert_eq!((p.look, p.looks.len(), p.bands.len(), p.fade, p.repeat), (Look::default(), 0, 10, 0, Repeat::Off));
        assert_eq!(rescue::<Prefs>(json!([1])).volume, 0.7)
    }
    #[test]
    fn choices_win_and_discs_join() {
        let all = vec![t(r"C:\a\cd1\1.mp3", "X", "Jogo", Group::Music, false), t(r"C:\a\cd2\1.mp3", "Y", "Jogo", Group::Music, false), t(r"C:\b\n.wav", "", "", Group::Maybe, false), t(r"C:\c\1.mp3", "X", "Jogo", Group::Music, true)];
        let mut p = Prefs::default();
        let mut l = Library::new(all, &p);
        assert_eq!((l.songs.len(), l.maybe.len(), l.albums.len()), (2, 1, 1));
        assert_eq!(l.albums[0].artist, "Vários artistas");
        p.decided.insert(r"C:\b\n.wav".into(), Group::Music);
        p.decided.insert(r"C:\a\cd1\1.mp3".into(), Group::Ignored);
        l.index(&p);
        assert_eq!((l.songs.len(), l.maybe.len(), l.ignored.len()), (2, 0, 1));
        // Artista escrito de dois jeitos na mesma pasta continua um álbum só.
        let mut two = vec![t(r"C:\s\1.mp3", "A", "Z", Group::Music, false), t(r"C:\s\2.mp3", "B", "Z", Group::Music, false)];
        two[0].meta.album_artist = "Pawel".into();
        two[1].meta.album_artist = "Pawe".into();
        assert_eq!(Library::new(two, &Prefs::default()).albums.len(), 1);
        assert_eq!(plain("Ação É"), "acao e");
        for (a, b) in [("Aks feat. Lakshmi", "Aks"), ("Aks (ft. X)", "Aks"), ("Daft Punk", "Daft Punk"), ("Tyler, The Creator", "Tyler, The Creator"), ("AC/DC", "AC/DC"), ("Raça FT Ç", "Raça"), ("Left Boy", "Left Boy")] {
            assert_eq!(main_artist(a), b)
        }
    }
}
