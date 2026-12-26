//! Catálogo público do YouTube Music: busca, páginas, rádio e letras.
//! Pergunta direto ao site, sem conta e sem abrir página nenhuma. Tudo o que depende do formato das respostas fica aqui.
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{sync::OnceLock, time::Duration};

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Kind {
    #[default]
    Song,
    Album,
    Artist,
    Playlist,
}
/// Página de um álbum, artista ou playlist.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Link {
    pub id: String,
    pub params: String,
}
/// O que tocar: uma música, uma lista ou uma música dentro de uma lista.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Play {
    pub video: String,
    pub list: String,
    pub params: String,
}
/// Música, álbum, artista ou playlist.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Item {
    pub kind: Kind,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub secs: f32,
    pub sub: String,
    pub thumb: String,
    pub video: String,
    pub play: Option<Play>,
    pub browse: Option<Link>,
    /// Páginas do artista e do álbum da música.
    pub by: Option<Link>,
    pub on: Option<Link>,
    pub clip: bool,
    /// O vídeo é do próprio artista, e não de quem subiu uma cópia.
    pub official: bool,
    /// Clipe oficial da mesma música, quando se sabe qual é.
    pub twin: String,
    /// Fora do ar neste país ou conta.
    pub off: bool,
    pub top: bool,
    /// O YouTube marca como explícita, e se isso já foi conferido.
    pub explicit: bool,
    pub rated: bool,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Section {
    pub title: String,
    pub items: Vec<Item>,
    pub more: Option<Link>,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Sheet {
    pub title: String,
    pub sub: String,
    pub thumb: String,
    pub play: Option<Play>,
    pub shuffle: Option<Play>,
    pub sections: Vec<Section>,
    pub next: String,
    /// Veio conteúdo que o Lume não reconheceu.
    #[serde(skip)]
    pub strange: bool,
}
/// Músicas de uma fila ou rádio.
#[derive(Clone, Debug, Default)]
pub struct Panel {
    pub items: Vec<Item>,
    pub at: usize,
    pub next: String,
}

#[derive(Clone, Debug)]
pub enum Job {
    /// Texto e filtro: vazio, songs, videos, albums, artists ou playlists.
    Search(String, &'static str),
    Browse(Link),
    /// Continuação de uma página ou de uma busca.
    More(String, bool),
    Queue(Play),
    MoreQueue(String),
    Lyrics(String),
    /// Clipe de uma música.
    Clip(Box<Item>),
    /// Saber se uma música da fila é explícita: a fila não diz.
    Rating(Box<Item>),
    Like(String, bool),
}
#[allow(clippy::large_enum_variant)] // nasce e morre em seguida, uma por pedido
pub enum Reply {
    Sheet(Sheet),
    Panel(Panel),
    /// Linhas e de quem é a letra.
    Lyrics(Vec<String>),
    Clip(Option<Box<Item>>),
    Rating(bool),
    Done,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fail {
    /// Sem internet: não houve resposta.
    Offline,
    /// O site respondeu com erro. Páginas particulares pedidas sem a conta também caem aqui.
    Broken,
    /// Pedidos demais em pouco tempo: o site quer uma pausa.
    Busy,
    /// O site recusou o pedido ou mudou de formato.
    Refused,
}

impl Job {
    /// Endereço e corpo do pedido.
    pub fn request(&self) -> (&'static str, Value) {
        match self {
            Job::Search(q, f) => {
                let params = match *f {
                    "songs" => "EgWKAQIIAWoMEA4QChADEAQQCRAF",
                    "videos" => "EgWKAQIQAWoMEA4QChADEAQQCRAF",
                    "albums" => "EgWKAQIYAWoMEA4QChADEAQQCRAF",
                    "artists" => "EgWKAQIgAWoMEA4QChADEAQQCRAF",
                    "playlists" => "EgeKAQQoAEABagwQDhAKEAMQBBAJEAU=",
                    _ => "",
                };
                ("search", if params.is_empty() { json!({"query": q}) } else { json!({"query": q, "params": params}) })
            }
            Job::Browse(l) if l.params.is_empty() => ("browse", json!({"browseId": l.id})),
            Job::Browse(l) => ("browse", json!({"browseId": l.id, "params": l.params})),
            Job::More(token, search) => (if *search { "search" } else { "browse" }, json!({"continuation": token})),
            Job::Queue(p) => {
                let mut b = json!({"isAudioOnly": true, "enablePersistentPlaylistPanel": true, "tunerSettingValue": "AUTOMIX_SETTING_NORMAL"});
                for (k, v) in [("videoId", &p.video), ("playlistId", &p.list), ("params", &p.params)] {
                    if !v.is_empty() {
                        b[k] = v.as_str().into()
                    }
                }
                ("next", b)
            }
            Job::MoreQueue(token) => ("next", json!({"continuation": token, "isAudioOnly": true, "enablePersistentPlaylistPanel": true})),
            Job::Lyrics(v) => ("next", json!({"videoId": v, "playlistId": format!("RDAMVM{v}"), "isAudioOnly": true})),
            Job::Clip(i) => Job::Search(format!("{} {}", i.artist, i.title), "videos").request(),
            Job::Rating(i) => Job::Search(format!("{} {}", i.artist, i.title), "songs").request(),
            Job::Like(v, on) => (if *on { "like/like" } else { "like/removelike" }, json!({"target": {"videoId": v}})),
        }
    }
    pub fn read(&self, v: &Value) -> Reply {
        match self {
            Job::Search(q, f) => {
                let mut s = sheet(v, f.is_empty());
                match *f {
                    // As gravações originais antes das outras versões, a não ser que a pessoa peça uma.
                    "songs" => s.sections.iter_mut().for_each(|s| originals_first(&mut s.items, q)),
                    "videos" => s.sections.iter_mut().for_each(|s| s.items.sort_by_key(|i| !i.official)),
                    _ => {}
                }
                Reply::Sheet(s)
            }
            Job::Browse(_) | Job::More(..) => Reply::Sheet(sheet(v, false)),
            Job::Queue(_) | Job::MoreQueue(_) => Reply::Panel(panel(v)),
            Job::Lyrics(_) => Reply::Lyrics(lyrics(v)),
            Job::Clip(song) => {
                // Só o clipe oficial serve; sem ele, fica o som original.
                let all = sheet(v, false).sections.into_iter().flat_map(|s| s.items).filter(|i| video_of(i, song));
                Reply::Clip(all.min_by_key(|i| (i.secs - song.secs).abs() as u32).map(Box::new))
            }
            Job::Rating(song) => {
                let (t, a) = (words(&song.title), words(&song.artist));
                let all: Vec<Item> = sheet(v, false).sections.into_iter().flat_map(|s| s.items).collect();
                // A própria gravação decide; sem ela, a mesma música do mesmo artista.
                let own = all.iter().find(|i| i.video == song.video).map(|i| i.explicit);
                Reply::Rating(own.unwrap_or_else(|| all.iter().take(5).any(|i| i.explicit && same(&words(&i.title), &t) && same(&words(&i.artist), &a))))
            }
            Job::Like(..) => Reply::Done,
        }
    }
    /// Uma etapa que pode falhar. Se o site pediu uma pausa, para tudo: insistir só piora.
    fn optional(&self) -> Result<Option<Reply>, Fail> {
        match self.run() {
            Err(Fail::Busy) => Err(Fail::Busy),
            r => Ok(r.ok()),
        }
    }
    /// Faz o pedido sem conta. Demora: roda fora da tela.
    pub fn run(&self) -> Result<Reply, Fail> {
        match self {
            Job::Clip(i) if !i.twin.is_empty() => return Ok(Reply::Clip(Some(Box::new(Item { video: i.twin.clone(), clip: true, ..(**i).clone() })))),
            Job::Clip(i) => {
                // O álbum diz qual é o clipe de cada faixa. Quem veio da busca não traz o álbum, mas a fila dela traz.
                let mut on = i.on.clone();
                if on.is_none() && !i.video.is_empty() {
                    let ask = Job::Queue(Play { video: i.video.clone(), list: format!("RDAMVM{}", i.video), params: String::new() });
                    if let Some(Reply::Panel(p)) = ask.optional()? {
                        on = p.items.into_iter().find(|x| x.video == i.video).and_then(|x| x.on)
                    }
                }
                if let Some(l) = &on
                    && let Some(Reply::Sheet(s)) = Job::Browse(l.clone()).optional()?
                    && let Some(x) = s.sections.iter().flat_map(|s| &s.items).find(|x| x.video == i.video && !x.twin.is_empty())
                {
                    return Ok(Reply::Clip(Some(Box::new(Item { video: x.twin.clone(), clip: true, ..(**i).clone() }))));
                }
            }
            // Pela página da lista vem a versão em áudio; pela fila viriam os clipes.
            Job::Queue(p) if p.video.is_empty() && ["OLAK5uy", "RDCLAK", "PL"].iter().any(|x| p.list.starts_with(x)) => {
                let s = sheet(&call("browse", json!({"browseId": format!("VL{}", p.list)}))?, false);
                let items: Vec<Item> = s.songs().cloned().collect();
                if !items.is_empty() {
                    return Ok(Reply::Panel(Panel { items, ..Default::default() }));
                }
            }
            _ => {}
        }
        let (path, body) = self.request();
        let mut v = call(path, body)?;
        if let Job::Clip(i) = self {
            // A busca de vídeos às vezes esconde o oficial; a geral costuma mostrar no alto.
            let first = self.read(&v);
            if matches!(first, Reply::Clip(Some(_))) {
                return Ok(first);
            }
            v = call("search", json!({"query": format!("{} {}", i.artist, i.title)}))?
        }
        if let Job::Lyrics(_) = self {
            // A letra tem página própria, indicada junto da música.
            let mut id = "";
            each(&v, "browseId", &mut |b| {
                if id.is_empty() && str(b).starts_with("MPLY") {
                    id = str(b)
                }
            });
            if id.is_empty() {
                return Ok(Reply::Lyrics(vec![]));
            }
            v = call("browse", json!({"browseId": id}))?
        }
        let mut out = self.read(&v);
        if let (Job::Browse(l), Reply::Sheet(s)) = (self, &mut out)
            && l.id.starts_with("MPREb")
            && let Some(p) = &s.play
            && let Some(first) = s.sections.first_mut()
            && let Ok(v) = call("browse", json!({"browseId": format!("VL{}", p.list)}))
        {
            first.pair(&sheet(&v, false))
        }
        Ok(out)
    }
}
impl Sheet {
    /// Músicas que tocam, na ordem da lista principal.
    pub fn songs(&self) -> impl Iterator<Item = &Item> {
        self.sections.first().into_iter().flat_map(|s| &s.items).filter(|i| i.kind == Kind::Song && !i.off && !i.video.is_empty())
    }
}
impl Section {
    /// Sem conta, o álbum vem com o clipe de cada faixa. Troca pelo áudio e guarda qual é o clipe.
    fn pair(&mut self, audio: &Sheet) {
        let other = audio.sections.first().map_or(&[][..], |s| &s.items);
        if other.len() != self.items.len() {
            return;
        }
        for (i, a) in self.items.iter_mut().zip(other) {
            if i.clip && !a.clip && !a.video.is_empty() && i.title == a.title {
                i.twin = std::mem::replace(&mut i.video, a.video.clone());
                i.clip = false;
                if let Some(p) = &mut i.play {
                    p.video = a.video.clone()
                }
            }
        }
    }
}
/// Palavras de um título sem o que vem entre parênteses.
pub(crate) fn words(s: &str) -> Vec<String> {
    let mut depth = 0;
    let clean: String = s
        .chars()
        .filter(|c| {
            depth += matches!(c, '(' | '[') as i32;
            let keep = depth == 0;
            depth -= matches!(c, ')' | ']') as i32;
            keep
        })
        .collect();
    let clean = if clean.trim().is_empty() { s } else { &clean };
    crate::library::plain(clean).split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_owned).collect()
}
pub(crate) fn same(all: &[String], some: &[String]) -> bool {
    !some.is_empty() && some.iter().all(|w| all.contains(w))
}

/// Outra gravação da mesma música. Muita música só existe ao vivo, então isto sozinho não a desmerece.
const TAKES: [&str; 16] = ["live", "ao vivo", "en vivo", "acoustic", "acustico", "acustica", "unplugged", "remix", "demo", "rehearsal", "ensaio", "session", "sessions", "orchestra", "medley", "interludio"];
/// Imitação ou versão mexida: nunca é a que a pessoa procura, a não ser que peça.
const FAKES: [&str; 24] = [
    "cover",
    "covers",
    "karaoke",
    "instrumental",
    "playback",
    "sped up",
    "speed up",
    "slowed",
    "reverb",
    "nightcore",
    "8d",
    "bass boosted",
    "tribute",
    "tributo",
    "lullaby",
    "in the style of",
    "made famous by",
    "piano version",
    "legendado",
    "traducao",
    "subtitulado",
    "sub espanol",
    "reaction",
    "mashup",
];
fn plain_words(s: &str) -> String {
    let s: String = crate::library::plain(s).chars().map(|c| if c.is_alphanumeric() { c } else { ' ' }).collect();
    format!(" {} ", s.split_whitespace().collect::<Vec<_>>().join(" "))
}
/// As marcas que aparecem num título.
fn marks(s: &str) -> Vec<&'static str> {
    let s = plain_words(s);
    TAKES.into_iter().chain(FAKES).filter(|m| s.contains(&format!(" {m} "))).collect()
}
/// Tem uma marca que a busca não pediu. `fake`: só conta imitação.
fn remade(i: &Item, query: &str, fake: bool) -> bool {
    let asked = plain_words(query);
    // O nome do artista só entrega imitação: existe uma banda chamada Live.
    let mut all = marks(&format!("{} / {}", i.title, i.album));
    all.extend(marks(&i.artist).into_iter().filter(|m| FAKES.contains(m)));
    all.iter().any(|m| (!fake || FAKES.contains(m)) && !asked.contains(&format!(" {m} ")))
}
fn twins(a: &Item, b: &Item) -> bool {
    words(&a.title) == words(&b.title) && words(&a.artist) == words(&b.artist)
}
/// Põe as imitações no fim e, atrás da original, as outras gravações dela. O resto fica como veio.
fn originals_first(list: &mut [Item], query: &str) {
    let clean: Vec<Item> = list.iter().filter(|i| !remade(i, query, false)).cloned().collect();
    list.sort_by_key(|i| if remade(i, query, true) { 2 } else { (remade(i, query, false) && clean.iter().any(|c| twins(c, i))) as u8 })
}
/// O vídeo é o clipe oficial desta música: do próprio artista, com o mesmo nome e na mesma versão.
fn video_of(i: &Item, song: &Item) -> bool {
    let (t, a) = (words(&i.title), words(&i.artist));
    let own = words(&song.artist);
    i.kind == Kind::Song && i.clip && i.official && !i.off && same(&t, &words(&song.title)) && (same(&a, &own) || same(&own, &a)) && marks(&i.title) == marks(&song.title)
}
/// Escolhe o que mostrar no alto da busca: a gravação original do que foi pedido. `top`: o palpite do YouTube.
pub fn best(query: &str, top: Option<&Item>, songs: &[Item]) -> Option<Item> {
    let asked = words(query);
    let fits = |i: &Item| {
        let all: Vec<String> = [&i.title, &i.artist, &i.album].into_iter().flat_map(|s| plain_words(s).split_whitespace().map(str::to_owned).collect::<Vec<_>>()).collect();
        same(&all, &asked) && !remade(i, query, true)
    };
    let song = |i: &&Item| i.kind == Kind::Song && !i.off && !i.video.is_empty();
    match top {
        Some(t) if t.kind != Kind::Song => Some(t.clone()),
        Some(t) if fits(t) && (!t.clip || t.official) => {
            // A mesma música em áudio soa melhor que o vídeo dela.
            let audio = songs.iter().filter(song).filter(|i| !i.clip && twins(i, t) && fits(i)).min_by_key(|i| remade(i, query, false));
            Some(audio.map_or_else(|| t.clone(), |i| Item { top: true, ..i.clone() }))
        }
        _ => songs.iter().filter(song).find(|i| fits(i)).map(|i| Item { top: true, ..i.clone() }).or_else(|| top.cloned()),
    }
}
fn call(path: &str, mut body: Value) -> Result<Value, Fail> {
    static HTTP: OnceLock<Option<reqwest::blocking::Client>> = OnceLock::new();
    let http = HTTP.get_or_init(|| {
        reqwest::blocking::Client::builder()
            .user_agent(concat!("Lume/", env!("CARGO_PKG_VERSION")))
            .https_only(true)
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(Duration::from_secs(3))
            .timeout(Duration::from_secs(12))
            .pool_max_idle_per_host(2)
            .build()
            .ok()
    });
    let http = http.as_ref().ok_or(Fail::Offline)?;
    body["context"] = json!({"client": {"clientName": "WEB_REMIX", "clientVersion": version(), "hl": crate::lang::code(), "gl": crate::lang::country()}});
    let ask = || http.post(format!("https://music.youtube.com/youtubei/v1/{path}?prettyPrint=false")).json(&body).send();
    // Às vezes uma conexão emperra e a seguinte abre na hora.
    let r = ask().or_else(|e| if e.is_connect() { ask() } else { Err(e) }).map_err(|_| Fail::Offline)?;
    if r.status().is_server_error() {
        return Err(Fail::Broken);
    }
    if matches!(r.status().as_u16(), 403 | 429) {
        return Err(Fail::Busy);
    }
    if !r.status().is_success() {
        return Err(Fail::Refused);
    }
    r.json().map_err(|e| if e.is_timeout() || e.is_body() { Fail::Offline } else { Fail::Refused })
}
/// O site numera as versões pela data.
fn version() -> String {
    let days = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(20_000, |d| d.as_secs() / 86400) as i64 - 2;
    let (y, m, d) = date(days);
    format!("1.{y}{m:02}{d:02}.01.00")
}
/// Dias desde 1970 em ano, mês e dia.
fn date(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let (era, doe) = (z.div_euclid(146_097), z.rem_euclid(146_097));
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + (m <= 2) as i64, m, doy - (153 * mp + 2) / 5 + 1)
}

// ---- leitura das respostas. Nada aqui se guia por texto visível.

fn str(v: &Value) -> &str {
    v.as_str().unwrap_or_default()
}
fn list(v: &Value) -> &[Value] {
    v.as_array().map_or(&[], |a| a)
}
fn runs(v: &Value) -> &[Value] {
    list(&v["runs"])
}
fn or<'a>(a: &'a Value, b: &'a Value) -> &'a Value {
    if a.is_null() { b } else { a }
}
fn text(v: &Value) -> String {
    let all = v["simpleText"].as_str().map(str::to_owned).unwrap_or_else(|| runs(v).iter().map(|r| str(&r["text"])).collect());
    all.chars().take(300).collect()
}
/// Chama `f` para cada valor guardado com esse nome.
fn each<'a>(v: &'a Value, name: &str, f: &mut dyn FnMut(&'a Value)) {
    match v {
        Value::Array(a) => a.iter().for_each(|x| each(x, name, f)),
        Value::Object(o) => {
            for (k, x) in o {
                if k == name {
                    f(x)
                }
                each(x, name, f)
            }
        }
        _ => {}
    }
}
/// "3:45" em segundos.
fn time(s: &str) -> Option<f32> {
    let parts: Vec<&str> = s.split(':').collect();
    let ok = (2..=3).contains(&parts.len()) && (1..=3).contains(&parts[0].len()) && parts[1..].iter().all(|p| p.len() == 2) && parts.iter().all(|p| p.bytes().all(|b| b.is_ascii_digit()));
    ok.then(|| parts.iter().fold(0., |a, p| a * 60. + p.parse().unwrap_or(0.)))
}
fn thumb(o: &Value) -> String {
    let o = or(&o["musicThumbnailRenderer"], or(&o["croppedSquareThumbnailRenderer"], o));
    let l = list(or(&o["thumbnail"]["thumbnails"], &o["thumbnails"]));
    str(&l.iter().find(|t| t["width"].as_u64().unwrap_or(0) >= 220).or(l.last()).unwrap_or(&Value::Null)["url"]).to_owned()
}
fn kind(e: &Value) -> Option<Kind> {
    if e["watchEndpoint"]["videoId"].is_string() {
        return Some(Kind::Song);
    }
    let b = &e["browseEndpoint"];
    let (t, id) = (str(&b["browseEndpointContextSupportedConfigs"]["browseEndpointContextMusicConfig"]["pageType"]), str(&b["browseId"]));
    if t.contains("ALBUM") || t.contains("AUDIOBOOK") || id.starts_with("MPREb") {
        Some(Kind::Album)
    } else if t.contains("ARTIST") || t.contains("USER_CHANNEL") {
        Some(Kind::Artist)
    } else if t.contains("PLAYLIST") || id.starts_with("VL") {
        Some(Kind::Playlist)
    } else {
        None
    }
}
fn play(e: &Value) -> Option<Play> {
    let w = or(&e["watchEndpoint"], &e["watchPlaylistEndpoint"]);
    let p = Play { video: str(&w["videoId"]).into(), list: str(&w["playlistId"]).into(), params: str(&w["params"]).into() };
    (!p.video.is_empty() || !p.list.is_empty()).then_some(p)
}
fn overlay(o: &Value) -> Option<Play> {
    play(&o["musicItemThumbnailOverlayRenderer"]["content"]["musicPlayButtonRenderer"]["playNavigationEndpoint"])
}
fn browse(e: &Value) -> Option<Link> {
    let b = &e["browseEndpoint"];
    b["browseId"].as_str().map(|id| Link { id: id.into(), params: str(&b["params"]).into() })
}
/// Separa "tipo • artista • álbum • duração" pelos destinos dos links.
fn details(rs: &[Value], labeled: bool) -> Item {
    let mut groups: Vec<Vec<&Value>> = vec![vec![]];
    for r in rs {
        if matches!(str(&r["text"]).trim(), "•" | "·") { groups.push(vec![]) } else { groups.last_mut().unwrap().push(r) }
    }
    let mut out = Item::default();
    let mut rest = vec![];
    let many = groups.len() > 1;
    for (i, g) in groups.iter().enumerate() {
        let s = g.iter().map(|r| str(&r["text"])).collect::<String>().trim().to_owned();
        let link = |k: Kind| g.iter().map(|r| &r["navigationEndpoint"]).find(|e| kind(e) == Some(k)).and_then(browse);
        if s.is_empty() {
        } else if let Some(t) = time(&s) {
            out.secs = t
        } else if let Some(l) = link(Kind::Album) {
            (out.album, out.on) = (s, Some(l))
        } else if let Some(l) = link(Kind::Artist) {
            (out.artist, out.by) = (s, Some(l))
        } else if !(labeled && i == 0 && many) {
            rest.push(s)
        }
    }
    out.sub = std::iter::once(&out.artist).chain(&rest).filter(|s| !s.is_empty()).cloned().collect::<Vec<_>>().join("  ·  ");
    if out.artist.is_empty() && !rest.is_empty() {
        out.artist = rest.swap_remove(0)
    }
    out
}
fn row(r: &Value, labeled: bool, owner: &str) -> Option<Item> {
    let cols: Vec<&Value> = list(&r["flexColumns"]).iter().map(|c| &c["musicResponsiveListItemFlexColumnRenderer"]["text"]).collect();
    let first = cols.first()?;
    let head = &runs(first).first()?["navigationEndpoint"];
    let own = &r["navigationEndpoint"];
    let p = overlay(&r["overlay"]).or_else(|| play(head)).or_else(|| play(own));
    let id = str(or(&r["playlistItemData"]["videoId"], &head["watchEndpoint"]["videoId"])).to_owned();
    let kind = if !id.is_empty() { Kind::Song } else { kind(own)? };
    let title = text(first);
    let mut d = details(cols.get(1).map_or(&[], |c| runs(c)), labeled);
    // As outras colunas trazem o álbum ou números de audiência.
    for c in cols.iter().skip(2) {
        let o = details(runs(c), false);
        if o.on.is_some() {
            (d.album, d.on) = (o.album, o.on)
        } else if kind != Kind::Song && !o.sub.is_empty() {
            d.sub = if d.sub.is_empty() { o.sub } else { format!("{}  ·  {}", d.sub, o.sub) }
        }
    }
    if kind == Kind::Song && d.artist.is_empty() {
        d.artist = owner.into()
    }
    if let Some(t) = list(&r["fixedColumns"]).iter().find_map(|c| time(&text(&c["musicResponsiveListItemFixedColumnRenderer"]["text"]))) {
        d.secs = t
    }
    let button = &r["overlay"]["musicItemThumbnailOverlayRenderer"]["content"]["musicPlayButtonRenderer"]["playNavigationEndpoint"]["watchEndpoint"];
    let (clip, official) = is_clip(or(button, &head["watchEndpoint"]));
    let off = r["musicItemRendererDisplayPolicy"] == "MUSIC_ITEM_RENDERER_DISPLAY_POLICY_GREY_OUT";
    let play = p.or_else(|| (!id.is_empty()).then(|| Play { video: id.clone(), ..Default::default() }));
    (!title.is_empty()).then(|| Item { kind, title, thumb: thumb(&r["thumbnail"]), video: id, play, browse: if kind == Kind::Song { None } else { browse(own) }, clip, official, off, explicit: explicit(&r["badges"]), rated: true, ..d })
}
fn explicit(badges: &Value) -> bool {
    list(badges).iter().any(|b| b["musicInlineBadgeRenderer"]["icon"]["iconType"] == "MUSIC_EXPLICIT_BADGE")
}
/// Se é vídeo, e se é o oficial.
fn is_clip(watch: &Value) -> (bool, bool) {
    let t = str(&watch["watchEndpointMusicSupportedConfigs"]["watchEndpointMusicConfig"]["musicVideoType"]);
    (t.contains("OMV") || t.contains("UGC"), t.contains("OMV"))
}
fn card(r: &Value) -> Option<Item> {
    let e = &r["navigationEndpoint"];
    let play = overlay(&r["thumbnailOverlay"]).or_else(|| play(e));
    let (clip, official) = is_clip(&e["watchEndpoint"]);
    Some(Item {
        kind: kind(e).or(play.as_ref().map(|_| Kind::Playlist))?,
        title: text(&r["title"]),
        thumb: thumb(&r["thumbnailRenderer"]),
        video: str(&e["watchEndpoint"]["videoId"]).into(),
        play,
        browse: browse(e),
        clip,
        official,
        explicit: explicit(&r["subtitleBadges"]),
        rated: true,
        ..details(runs(&r["subtitle"]), false)
    })
}
fn top(r: &Value) -> Option<Item> {
    let e = or(&runs(&r["title"]).first().unwrap_or(&Value::Null)["navigationEndpoint"], &r["onTap"]);
    let play = play(e).or_else(|| list(&r["buttons"]).iter().find_map(|b| play(or(&b["buttonRenderer"]["command"], &b["buttonRenderer"]["navigationEndpoint"]))));
    let (clip, official) = is_clip(&e["watchEndpoint"]);
    Some(Item {
        kind: kind(e)?,
        title: text(&r["title"]),
        thumb: thumb(&r["thumbnail"]),
        video: str(&e["watchEndpoint"]["videoId"]).into(),
        play,
        browse: browse(e),
        clip,
        official,
        top: true,
        explicit: explicit(&r["subtitleBadges"]),
        rated: true,
        ..details(runs(&r["subtitle"]), true)
    })
}
fn items(l: &Value, labeled: bool, owner: &str) -> Vec<Item> {
    list(l)
        .iter()
        .filter_map(|c| {
            let (a, b) = (&c["musicResponsiveListItemRenderer"], &c["musicTwoRowItemRenderer"]);
            if a.is_object() { row(a, labeled, owner) } else { card(b) }
        })
        .collect()
}
fn token(o: &Value) -> &str {
    let c = &o["continuations"][0];
    let c = or(&c["nextContinuationData"], &c["nextRadioContinuationData"])["continuation"].as_str();
    c.or_else(|| list(or(&o["contents"], or(&o["items"], &o["continuationItems"]))).iter().find_map(|x| x["continuationItemRenderer"]["continuationEndpoint"]["continuationCommand"]["token"].as_str())).unwrap_or_default()
}
#[derive(Default)]
struct Reader {
    page: Sheet,
    labeled: bool,
    later: String,
    closed: bool,
}
impl Reader {
    fn add(&mut self, title: String, items: Vec<Item>, more: Option<Link>) {
        if items.is_empty() {
            return;
        }
        match self.page.sections.last_mut() {
            Some(l) if title.is_empty() && l.title.is_empty() && !items[0].top => l.items.extend(items),
            _ => self.page.sections.push(Section { title, items, more }),
        }
    }
    fn next(&mut self, t: &str) {
        if self.page.next.is_empty() {
            self.page.next = t.into()
        }
    }
    fn walk(&mut self, o: &Value) {
        if let Value::Array(a) = o {
            if a.iter().any(|x| x["musicResponsiveListItemRenderer"].is_object() || x["musicTwoRowItemRenderer"].is_object()) {
                self.add(String::new(), items(o, self.labeled, ""), None);
                self.next(token(&json!({"contents": a.last()})));
                if let Some(t) = a.iter().find_map(|x| x["continuationItemRenderer"]["continuationEndpoint"]["continuationCommand"]["token"].as_str()) {
                    self.next(t)
                }
            } else {
                a.iter().for_each(|x| self.walk(x))
            }
            return;
        }
        let Value::Object(m) = o else { return };
        for (k, v) in m {
            match k.as_str() {
                "musicCardShelfRenderer" => {
                    let t = top(v);
                    let owner = t.as_ref().filter(|t| t.kind == Kind::Artist).map(|t| t.title.clone()).unwrap_or_default();
                    self.add(String::new(), t.into_iter().collect(), None);
                    self.add(String::new(), items(&v["contents"], self.labeled, &owner), None)
                }
                "musicShelfRenderer" | "musicPlaylistShelfRenderer" | "gridRenderer" | "musicShelfContinuation" | "musicPlaylistShelfContinuation" | "gridContinuation" => {
                    let name = or(&v["title"], &v["header"]["gridHeaderRenderer"]["title"]);
                    let more = browse(or(&v["bottomEndpoint"], &runs(&v["title"]).first().unwrap_or(&Value::Null)["navigationEndpoint"]));
                    self.add(text(name), items(or(&v["contents"], &v["items"]), self.labeled, ""), more);
                    self.next(token(v));
                    self.closed |= k.starts_with("musicPlaylistShelf")
                }
                "musicCarouselShelfRenderer" => {
                    let h = &v["header"]["musicCarouselShelfBasicHeaderRenderer"];
                    let more = browse(or(&runs(&h["title"]).first().unwrap_or(&Value::Null)["navigationEndpoint"], &h["moreContentButton"]["buttonRenderer"]["navigationEndpoint"]));
                    self.add(text(&h["title"]), items(&v["contents"], false, ""), more)
                }
                "musicResponsiveHeaderRenderer" | "musicImmersiveHeaderRenderer" | "musicDetailHeaderRenderer" | "musicVisualHeaderRenderer" => self.header(v),
                "sectionListRenderer" | "sectionListContinuation" => {
                    self.walk(&v["header"]);
                    self.walk(&v["contents"]);
                    if self.later.is_empty() {
                        self.later = token(v).into()
                    }
                }
                "responseContext" | "menu" | "overlay" | "frameworkUpdates" => {}
                _ => self.walk(v),
            }
        }
    }
    fn header(&mut self, v: &Value) {
        let p = &mut self.page;
        if p.title.is_empty() {
            p.title = text(&v["title"])
        }
        if p.sub.is_empty() {
            p.sub = [&v["straplineTextOne"], &v["subtitle"], &v["secondSubtitle"]].map(text).into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("  ·  ")
        }
        if p.thumb.is_empty() {
            p.thumb = Some(thumb(&v["thumbnail"])).filter(|s| !s.is_empty()).unwrap_or_else(|| thumb(&v["foregroundThumbnail"]))
        }
        let buttons = [&v["playButton"], &v["startRadioButton"]].into_iter().chain(list(&v["buttons"])).chain(list(&v["menu"]["menuRenderer"]["topLevelButtons"]));
        for b in buttons {
            if p.play.is_none() {
                p.play = play(or(&b["musicPlayButtonRenderer"]["playNavigationEndpoint"], &b["buttonRenderer"]["navigationEndpoint"]))
            }
        }
        let menus = std::iter::once(&v["menu"]).chain(list(&v["buttons"])).flat_map(|m| list(&m["menuRenderer"]["items"])).map(|m| &m["menuNavigationItemRenderer"]);
        let mixed = menus.into_iter().find(|m| m["icon"]["iconType"] == "MUSIC_SHUFFLE").map_or(&v["shuffleButton"]["buttonRenderer"]["navigationEndpoint"], |m| &m["navigationEndpoint"]);
        if p.shuffle.is_none() {
            p.shuffle = play(mixed)
        }
    }
}
fn sheet(v: &Value, labeled: bool) -> Sheet {
    let mut r = Reader { labeled, ..Default::default() };
    r.walk(v);
    // Numa playlist, o que vem depois das faixas são sugestões, não a continuação dela.
    if !r.closed {
        let t = std::mem::take(&mut r.later);
        r.next(&t)
    }
    if r.page.sections.is_empty() {
        for k in ["musicResponsiveListItemRenderer", "musicTwoRowItemRenderer"] {
            each(v, k, &mut |_| r.page.strange = true)
        }
    }
    r.page
}
fn panel(v: &Value) -> Panel {
    let mut out = Panel::default();
    let mut read = |p: &Value| {
        for c in list(&p["contents"]) {
            let r = or(&c["playlistPanelVideoRenderer"], &c["playlistPanelVideoWrapperRenderer"]["primaryRenderer"]["playlistPanelVideoRenderer"]);
            let video = str(&r["videoId"]);
            if video.is_empty() || r["unplayableText"].is_object() {
                continue;
            }
            if r["selected"] == true {
                out.at = out.items.len()
            }
            let play = Some(Play { video: video.into(), ..Default::default() });
            let (clip, official) = is_clip(&r["navigationEndpoint"]["watchEndpoint"]);
            out.items.push(Item { title: text(&r["title"]), thumb: thumb(r), video: video.into(), play, clip, official, secs: time(&text(&r["lengthText"])).unwrap_or(0.), ..details(runs(&r["longBylineText"]), false) })
        }
        out.next = token(p).into()
    };
    each(v, "playlistPanelRenderer", &mut read);
    each(v, "playlistPanelContinuation", &mut read);
    out
}
fn lyrics(v: &Value) -> Vec<String> {
    let mut out = vec![];
    each(v, "musicDescriptionShelfRenderer", &mut |s| {
        let all: String = runs(&s["description"]).iter().map(|r| str(&r["text"])).collect();
        out.extend(all.lines().map(|l| l.trim().to_owned()));
        let by = text(&s["footer"]);
        if !out.is_empty() && !by.is_empty() {
            out.extend([String::new(), by])
        }
    });
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn times_and_dates() {
        assert_eq!((time("3:45"), time("1:02:03"), time("1994"), time("12:3"), time("a:bc")), (Some(225.), Some(3723.), None, None, None));
        assert_eq!((date(0), date(19_782), date(20_812)), ((1970, 1, 1), (2024, 2, 29), (2026, 12, 25)));
    }
    #[test]
    fn rows() {
        let v = json!({"contents": {"sectionListRenderer": {"contents": [{"musicShelfRenderer": {"title": {"runs": [{"text": "Músicas"}]}, "contents": [{"musicResponsiveListItemRenderer": {
        "playlistItemData": {"videoId": "abc"}, "badges": [{"musicInlineBadgeRenderer": {"icon": {"iconType": "MUSIC_EXPLICIT_BADGE"}}}],
        "flexColumns": [
            {"musicResponsiveListItemFlexColumnRenderer": {"text": {"runs": [{"text": "Nome", "navigationEndpoint": {"watchEndpoint": {"videoId": "abc"}}}]}}},
            {"musicResponsiveListItemFlexColumnRenderer": {"text": {"runs": [{"text": "Música"}, {"text": " • "}, {"text": "Alguém", "navigationEndpoint": {"browseEndpoint": {"browseId": "UC1", "browseEndpointContextSupportedConfigs": {"browseEndpointContextMusicConfig": {"pageType": "MUSIC_PAGE_TYPE_ARTIST"}}}}}, {"text": " • "}, {"text": "4:11"}]}}}
        ]}}]}}]}}});
        let s = sheet(&v, true);
        let i = &s.sections[0].items[0];
        assert_eq!((s.sections[0].title.as_str(), i.title.as_str(), i.artist.as_str(), i.secs, i.video.as_str()), ("Músicas", "Nome", "Alguém", 251., "abc"));
        assert!(i.explicit && i.rated);
        let rate = |title: &str, video: &str| matches!(Job::Rating(Box::new(Item { title: title.into(), artist: "Alguém".into(), video: video.into(), ..Default::default() })).read(&v), Reply::Rating(true));
        assert!(rate("Outro nome", "abc") && rate("Nome (Ao Vivo)", "xyz") && !rate("Outro", "xyz"));
        assert!(!s.strange && sheet(&json!({"a": {"musicTwoRowItemRenderer": {}}}), false).strange);
    }
    #[test]
    fn clips() {
        assert!(same(&words("Skank - Jackie Tequila (Clipe Oficial)"), &words("Jackie Tequila (Ao Vivo)")));
        assert!(!same(&words("Outra coisa"), &words("Jackie Tequila")));
        assert_eq!(words("(Sem Título)"), ["sem", "titulo"]);
    }
    #[test]
    fn only_the_original() {
        let i = |t: &str, a: &str, clip: bool, official: bool| Item { title: t.into(), artist: a.into(), video: format!("{t}{a}"), clip, official, ..Default::default() };
        let creep = i("Creep", "Radiohead", false, false);
        assert!(video_of(&i("Creep", "Radiohead", true, true), &creep) && video_of(&i("Creep (Lyric Video)", "Radiohead", true, true), &creep));
        for (t, a, o) in [("Creep (Live at Buenos Aires)", "Radiohead", true), ("Radiohead - Creep (Lyrics)", "ncekclassic", false), ("Radiohead - Creep", "Outro Canal", true), ("creep (sped up)", "Radiohead", true)] {
            assert!(!video_of(&i(t, a, true, o), &creep), "{t}")
        }
        // Quem é ao vivo de origem continua sendo.
        assert!(video_of(&i("Amor (Ao Vivo)", "Dupla", true, true), &i("Amor (Ao Vivo)", "Dupla", false, false)));
        let songs = [creep.clone(), i("Creep (Live)", "Outra Banda", false, false)];
        let pick = |q: &str, top: Option<&Item>| best(q, top, &songs).unwrap();
        assert_eq!(pick("creep", Some(&i("Creep", "Radiohead", true, true))).video, creep.video, "o áudio vale mais que o vídeo");
        assert_eq!(pick("radiohead creep", Some(&i("Let Down", "Radiohead", false, false))).video, creep.video);
        assert_eq!(pick("creep", Some(&i("Radiohead - Creep (Lyrics)", "GTL", true, false))).video, creep.video);
        assert_eq!(pick("creep live", None).artist, "Outra Banda");
        // Quando só existe ao vivo, a imitação de outro cantor não passa na frente.
        let hit = i("Infiel (Ao Vivo)", "Cantora", false, false);
        assert_eq!(best("infiel", Some(&hit), &[i("Infiel", "Outro", false, false), hit.clone()]).unwrap().video, hit.video);
        let mut list = vec![i("Creep (Karaoke)", "X", false, false), i("Creep (Live)", "Radiohead", false, false), hit, creep.clone()];
        originals_first(&mut list, "creep");
        assert_eq!(list.iter().map(|i| i.title.as_str()).collect::<Vec<_>>(), ["Infiel (Ao Vivo)", "Creep", "Creep (Live)", "Creep (Karaoke)"]);
        assert_eq!(pick("creep", Some(&Item { kind: Kind::Artist, ..i("Creep", "", false, false) })).kind, Kind::Artist);
    }
}
