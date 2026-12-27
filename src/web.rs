//! YouTube Music por baixo do Lume.
//! Busca e páginas vêm direto do catálogo público. O som sai do player oficial do YouTube, aberto só enquanto toca.
//! A página completa do site abre por instantes para o que é da conta, e só aparece no login, no endereço do próprio Google.
//! Quem tem Premium pode ouvir a faixa alta: se o player leve não a receber, o som sai da página completa, sempre escondida.
//! O Lume não lê senha nem cookies, não mexe nos anúncios e não baixa áudio.
use crate::{
    engine::Repeat,
    lang::{self, mark, tr},
    library,
    tube::{Fail, Job, Reply},
    window::Window,
};
use egui::{Context, Rect};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        mpsc::{self, Receiver},
    },
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use windows::Win32::{Foundation::HWND, UI::Input::KeyboardAndMouse::EnableWindow};
use wry::{WebViewBuilderExtWindows, dpi};

pub use crate::tube::{Item, Kind, Link, Play, Section, Sheet};

const HOME: &str = "https://music.youtube.com/?hl=";
/// A página mais leve do site, para quando o som sai dele.
const STAGE: &str = "https://music.youtube.com/moods_and_genres?hl=";
/// O YouTube pede que cada programa diga quem é ao abrir o player: ele é chamado por esta página do Lume.
const DOOR: &str = "https://lume.localhost/";
/// Nome com que o Windows mostra o som de uma página embutida.
pub const SESSION: &str = "msedgewebview2.exe";
/// Lugar das páginas quando não aparecem. Escondidas de vez, o navegador não começa músicas novas.
const PARKED: Area = (16000, 0, 480, 270);
const PATIENCE: Duration = Duration::from_secs(25);
/// Parada por mais que isso, a música devolve a memória do player.
const IDLE: Duration = Duration::from_secs(if cfg!(feature = "roteiro") { 20 } else { 120 });
/// Páginas públicas são pedidas de novo ao reabrir depois disso; as da conta demoram mais.
const FRESH: Duration = Duration::from_secs(300);
const FRESH_OWN: Duration = Duration::from_secs(12 * 3600);
/// O que é guardado da conta logo depois do login.
pub const EXPLORE: &str = "FEmusic_home";
pub const LIKED: &str = "VLLM";
/// Páginas da própria pessoa: sem a conta, o site só devolve erro.
const PRIVATE: [&str; 2] = ["FEmusic_listen_again", "FEmusic_history"];
const OWN: [&str; 6] = [EXPLORE, "FEmusic_liked_playlists", LIKED, "FEmusic_liked_videos", "FEmusic_liked_albums", "FEmusic_library_corpus_track_artists"];

/// Tempo até procurar de novo a faixa alta depois de não achar.
const AGAIN: u64 = 3 * 86400;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Place {
    Music,
    /// O player, sem o resto do site.
    Embed,
    /// Entrada e consentimento do Google.
    Login,
    Outside,
}
/// Site de um endereço https comum. Endereços disfarçados não têm site.
fn site(url: &str) -> Option<(&str, &str)> {
    let rest = url.strip_prefix("https://")?;
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let (host, path) = rest.split_at(end);
    (!host.is_empty() && host.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-')).then_some((host, path))
}
fn place(url: &str) -> Place {
    let Some((host, path)) = site(url) else { return Place::Outside };
    let country = |name: &str| host.strip_prefix(name).is_some_and(|x| x.len() <= 6 && x.split('.').count() <= 2 && !x.is_empty());
    match host {
        "music.youtube.com" => Place::Music,
        "accounts.youtube.com" | "consent.youtube.com" | "myaccount.google.com" | "gds.google.com" => Place::Login,
        "www.youtube.com" if path.starts_with("/embed/") => Place::Embed,
        "www.youtube.com" if ["/signin", "/accounts", "/channel_switcher", "/getAccountSwitcherEndpoint"].iter().any(|p| path.starts_with(p)) => Place::Login,
        _ if country("accounts.google.") || country("consent.google.") => Place::Login,
        _ => Place::Outside,
    }
}

/// O que está tocando.
#[derive(Clone, Debug, Default)]
pub struct Song {
    pub active: bool,
    pub serial: u64,
    pub title: String,
    pub artist: String,
    pub thumb: String,
    pub video: String,
    pub playing: bool,
    pub pos: f32,
    pub secs: f32,
    pub ad: bool,
}
/// Cores das beiradas do clipe, em volta a partir do canto de cima à esquerda.
pub type Halo = [u32; 16];
/// Aviso do player.
#[derive(Clone, Copy, Debug, Default, Deserialize)]
#[serde(default)]
struct Beat {
    turn: u64,
    ready: bool,
    playing: bool,
    waiting: bool,
    ended: bool,
    /// O som já sumiu no fim da música: a próxima pode entrar.
    near: bool,
    pos: f32,
    secs: f32,
    ad: bool,
    error: u32,
    /// Formato (1 Opus, 2 AAC), kbps e Hz do som.
    sound: Option<[u32; 3]>,
    /// Maior kbps de som que o YouTube ofereceu para este vídeo.
    best: u32,
    /// O vídeo tem legenda.
    captions: bool,
    /// Número da faixa que toca, se ela é a alta e se a alta foi oferecida.
    tag: u32,
    high: bool,
    offer: bool,
    /// A página diz que a conta assina.
    premium: Option<bool>,
    /// Equalizador: 1 ligado, 2 não funcionou aqui.
    eq: u8,
    /// O player reconheceu a conta.
    member: Option<bool>,
    /// Linhas da imagem: 144, 720…
    lines: u32,
}
#[derive(Default, Deserialize)]
#[serde(default)]
struct Message {
    beat: Option<Beat>,
    glow: Option<Halo>,
    esc: bool,
    logged: Option<bool>,
    premium: Option<bool>,
    id: Option<u64>,
    data: Option<Value>,
}
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Key {
    /// Texto e filtro: vazio, songs, videos, albums, artists ou playlists.
    Search(String, &'static str),
    Browse(Link),
}
impl Key {
    pub fn page(id: &str) -> Self {
        Key::Browse(Link { id: id.into(), params: String::new() })
    }
}
#[derive(Clone)]
pub enum Status {
    Loading,
    Ready(Arc<Sheet>),
    /// Sem resposta: internet.
    Offline,
    /// O site está no ar e respondeu com erro.
    Broken,
    /// O site respondeu com erro ou num formato novo.
    Strange,
    /// O site pediu uma pausa.
    Busy,
}
struct Entry {
    status: Status,
    /// Sem hora: guardada de outro dia, já pode ser renovada.
    asked: Option<Instant>,
    used: Instant,
    /// Já há um pedido da continuação.
    growing: bool,
}
/// Para que serve cada resposta esperada.
enum Want {
    Page(Key),
    More(Key),
    /// Fila nova; com `true`, a primeira música começa quando ela chegar.
    Queue(u64, bool, Option<Key>),
    /// Mais músicas no fim da fila.
    Grow(u64),
    Lyrics(String),
    Clip(String),
    /// O clipe da próxima, procurado antes da hora.
    Ahead(String),
    Rating(String),
    Like,
}
struct Asked {
    want: Want,
    job: Job,
    /// Pela página da conta.
    own: bool,
    at: Instant,
}
#[derive(Clone, Copy, PartialEq)]
enum Which {
    Player,
    Account,
    /// Conta, com o navegador completo: é a página em que a pessoa digita.
    Login,
}
struct View {
    web: wry::WebView,
    which: Which,
    /// O player é o da página completa, que nunca aparece.
    page: bool,
    ready: bool,
    born: Instant,
    /// Última vez em que fez falta.
    used: Instant,
    area: Area,
}
#[derive(Default)]
struct Inbox {
    replies: Vec<(u64, Result<Reply, Fail>)>,
    beats: Vec<Beat>,
    glow: Option<Halo>,
    esc: bool,
    logged: Option<bool>,
    premium: Option<bool>,
    /// Resposta da página da conta, ainda por ler.
    raw: Vec<(u64, Option<Value>)>,
    go: Option<String>,
    host: String,
}
type Area = (i32, i32, u32, u32);
/// Por onde chega a faixa alta de quem tem Premium.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
enum Route {
    /// Ainda não se sabe: começa pelo player leve.
    #[default]
    New,
    Light,
    /// O leve não trouxe; está experimentando a página completa.
    Trial,
    Page,
    /// Nenhum dos dois trouxe.
    Nowhere,
}
/// O que fica guardado da conta neste PC.
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Account {
    logged: bool,
    /// Assina o Premium, segundo a página do YouTube Music.
    premium: Option<bool>,
    route: Route,
    /// Músicas seguidas sem a faixa alta, e quando o caminho foi decidido.
    misses: u8,
    judged: u64,
    likes: HashSet<String>,
    /// Página, hora em que foi lida e conteúdo.
    sheets: Vec<(Link, u64, Sheet)>,
}
/// Letra da música que está na tela.
#[derive(Clone, Default)]
pub enum Lyrics {
    #[default]
    Loading,
    /// Tempo e verso; tempo negativo quando não se sabe a hora.
    Ready(crate::lyrics::Timed),
}
/// O clipe da música atual.
#[derive(Clone, Default, PartialEq)]
pub enum Clip {
    #[default]
    Off,
    Looking,
    On,
    Missing,
}

pub struct Web {
    dir: PathBuf,
    mute: bool,
    /// Imagem do clipe: 0 automática, 1 máxima, 2 economia.
    pub quality: u8,
    /// De quantos em quantos milésimos ler as cores do clipe; 0 desliga.
    pub glow: u32,
    glowing: u32,
    sound: Option<[u32; 3]>,
    /// Buscar a faixa alta do Premium.
    pub best_sound: bool,
    /// Já conferiu nesta sessão se a conta assina.
    checked: bool,
    high: bool,
    /// A música atual foi pedida na faixa alta.
    pleaded: bool,
    /// Pedido já avaliado, e quando a música começou a sair.
    judged: u64,
    began: Instant,
    noted: String,
    pub best: u32,
    pub member: Option<bool>,
    pub lines: u32,
    /// Legenda ligada, se o vídeo atual tem alguma, e velocidade do clipe.
    pub captions: bool,
    pub has_captions: bool,
    pub speed: f32,
    /// O que o player já recebeu dos dois, e se o mouse chega nele.
    dressed: (bool, f32),
    open: bool,
    /// Continuar com o clipe ao trocar de música, se a pessoa está vendo e se a tela da música está aberta.
    pub keep: bool,
    watching: bool,
    pub facing: bool,
    /// Espera o clipe da próxima antes de começar o som.
    hold: Option<Instant>,
    /// Clipes já achados, por música. Vazio: não tem.
    clips: HashMap<String, Option<String>>,
    tried: HashSet<String>,
    /// Esconder e pular as explícitas.
    clean: bool,
    /// Parar quando a música atual acabar.
    pub last: bool,
    neighbor: u64,
    pub neighbor_done: u64,
    /// Curva do equalizador, como o player recebe; vazia quando desligado.
    eq: String,
    deaf: bool,
    #[cfg(feature = "roteiro")]
    heard_eq: u8,
    hush: f32,
    /// Idioma com que o navegador embutido abriu: todas as páginas dele precisam do mesmo.
    speaks: std::cell::OnceCell<&'static str>,
    /// Transição pedida, em segundos, e a que o player está usando agora.
    pub fade: f32,
    faded: f32,
    /// A próxima música entra subindo o volume.
    soft: bool,
    ctx: Context,
    /// A pessoa conectou.
    pub on: bool,
    inbox: Arc<Mutex<Inbox>>,
    profile: Option<wry::WebContext>,
    player: Option<View>,
    helper: Option<View>,
    /// O último navegador aberto era o completo, do login.
    full: bool,
    /// A página da conta passou pelo navegador que está tocando e deixou memória ocupada nele.
    worn: bool,
    /// Espera o navegador de antes sair do computador.
    leaving: bool,
    /// Desde quando uma página está para abrir e ainda não abriu.
    opening: Option<Instant>,
    /// Antes disso não adianta tentar abrir de novo.
    retry_at: Option<Instant>,
    /// Resposta de quem está apagando o login.
    wiping: Option<Receiver<bool>>,
    pub error: String,
    notice: Option<&'static str>,

    pages: HashMap<Key, Entry>,
    asks: HashMap<u64, Asked>,
    last_id: u64,
    account: Account,
    signing: bool,
    /// Veio de uma versão que não anotava a conta: confere uma vez se já há alguém dentro.
    unsure: bool,
    /// A página do Google já foi aberta neste login.
    sent: bool,
    words: (String, Lyrics),

    pub song: Song,
    pub queue: Arc<Vec<Item>>,
    pub at: usize,
    /// Muda quando a fila é trocada por outra.
    generation: u64,
    /// Página de onde a fila veio e quantas músicas dela já entraram.
    source: Option<(Key, usize)>,
    /// Lista que começa a tocar quando a página chegar.
    start: Option<(Key, bool)>,
    grow: String,
    /// A fila acabou e espera mais músicas para continuar.
    hungry: bool,
    dry: bool,
    pub repeat: Repeat,
    pub shuffle: bool,
    before: Option<Arc<Vec<Item>>>,

    /// Pedido atual do player e o vídeo dele.
    turn: u64,
    loaded: String,
    /// Vídeo e ponto que esperam o player abrir.
    waiting: Option<(String, f32)>,
    expect: Option<Instant>,
    over: bool,
    failures: u8,
    /// Música parada cujo player foi fechado para economizar.
    asleep: bool,
    pub clip: Clip,
    clip_size: &'static str,
    heard: Instant,
    volume: f32,
}
/// Teste do caminho da página completa sem conta. Nesse modo a faixa alta não é pedida.
fn forced() -> bool {
    cfg!(feature = "roteiro") && std::env::var_os("LUME_PAGINA").is_some()
}
/// Próximo caminho e erros seguidos, depois de ouvir uma música.
fn decide(now: Route, misses: u8, page: bool, high: bool) -> (Route, u8) {
    let misses = misses.saturating_add(1);
    match now {
        _ if high => (if page { Route::Page } else { Route::Light }, 0),
        // A mesma música vai para a página: só assim a comparação é justa.
        Route::New => (Route::Trial, misses - 1),
        // Nem uma nem outra: a música pode não ter a alta. Só desiste depois de três.
        Route::Trial if misses >= 3 => (Route::Nowhere, 0),
        Route::Trial => (Route::New, misses),
        Route::Light | Route::Page if misses >= 8 => (Route::New, 0),
        _ => (now, misses),
    }
}
fn bounds(a: Area) -> wry::Rect {
    wry::Rect { position: dpi::PhysicalPosition::new(a.0, a.1).into(), size: dpi::PhysicalSize::new(a.2, a.3).into() }
}
fn unix() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}
fn mix<T>(l: &mut [T]) {
    use std::hash::{BuildHasher, RandomState};
    for i in (1..l.len()).rev() {
        l.swap(i, (RandomState::new().hash_one(i) % (i as u64 + 1)) as usize)
    }
}

impl Web {
    pub fn new(dir: PathBuf, mute: bool, ctx: Context) -> Self {
        // Termina uma saída que ficou pela metade.
        let mark = dir.with_extension("apagar");
        if mark.exists() && wipe(&dir) {
            let _ = std::fs::remove_file(mark);
        }
        let saved: Option<Account> = library::load(&dir.with_extension("json"));
        let unsure = saved.is_none() && dir.join("EBWebView").exists();
        let account = saved.unwrap_or(Account { logged: unsure, ..Default::default() });
        let now = Instant::now();
        let mut pages = HashMap::new();
        for (l, at, s) in &account.sheets {
            let age = Duration::from_secs(unix().saturating_sub(*at));
            let asked = (age < FRESH_OWN).then(|| now.checked_sub(age)).flatten();
            pages.insert(Key::Browse(l.clone()), Entry { status: Status::Ready(Arc::new(s.clone())), asked, used: now, growing: false });
        }
        Self {
            dir,
            mute,
            quality: 0,
            glow: 0,
            glowing: 0,
            sound: None,
            best_sound: true,
            checked: false,
            high: false,
            pleaded: false,
            judged: 0,
            began: now,
            noted: String::new(),
            best: 0,
            member: None,
            lines: 0,
            captions: false,
            has_captions: false,
            speed: 1.,
            dressed: (false, 1.),
            keep: true,
            watching: false,
            facing: false,
            hold: None,
            clips: HashMap::new(),
            tried: HashSet::new(),
            clean: false,
            last: false,
            neighbor:0, neighbor_done:0,
            eq: String::new(),
            deaf: false,
            #[cfg(feature = "roteiro")]
            heard_eq: 0,
            hush: 1.,
            speaks: Default::default(),
            fade: 0.,
            faded: 0.,
            soft: false,
            open: true,
            ctx,
            on: false,
            inbox: Default::default(),
            profile: None,
            player: None,
            helper: None,
            full: false,
            worn: false,
            leaving: false,
            opening: None,
            retry_at: None,
            wiping: None,
            error: String::new(),
            notice: None,
            pages,
            asks: HashMap::new(),
            last_id: 0,
            account,
            signing: false,
            unsure,
            sent: false,
            words: Default::default(),
            song: Song::default(),
            queue: Default::default(),
            at: 0,
            generation: 0,
            source: None,
            start: None,
            grow: String::new(),
            hungry: false,
            dry: false,
            repeat: Repeat::Off,
            shuffle: false,
            before: None,
            turn: 0,
            loaded: String::new(),
            waiting: None,
            expect: None,
            over: false,
            failures: 0,
            asleep: false,
            clip: Clip::Off,
            clip_size: "tiny",
            heard: now,
            volume: 0.7,
        }
    }
    fn js(v: &Option<View>, call: &str) {
        if let Some(v) = v {
            let _ = v.web.evaluate_script(&format!("window.__lume&&__lume.{call}"));
        }
    }
    #[cfg(feature = "roteiro")]
    pub fn probe(&self, js: String) {
        for v in [&self.player, &self.helper].into_iter().flatten() {
            let _ = v.web.evaluate_script_with_callback(&js, |r| eprintln!("resposta: {}", r.chars().take(9000).collect::<String>()));
        }
    }
    #[cfg(feature = "roteiro")]
    pub fn focus(&self) {
        if let Some(v) = self.helper.as_ref().or(self.player.as_ref()) {
            let _ = v.web.focus();
        }
    }
    #[cfg(feature = "roteiro")]
    pub fn describe(&self) -> String {
        let v = |v: &Option<View>| v.as_ref().map(|v| (v.ready, v.area));
        format!(
            "caminho={:?} pagina={} premium={:?} player={:?} conta={:?} turno={} video={} espera={} pedidos={} clipe={} aleatorio={} repetir={:?} dormindo={} erro={:?}",
            self.account.route,
            self.player.as_ref().is_some_and(|p| p.page),
            self.account.premium,
            v(&self.player),
            v(&self.helper),
            self.turn,
            self.loaded,
            self.expect.is_some(),
            self.asks.len(),
            match self.clip {
                Clip::Off => "nao",
                Clip::Looking => "procurando",
                Clip::On => "sim",
                Clip::Missing => "nao achou",
            },
            self.shuffle,
            self.repeat,
            self.asleep,
            self.error
        )
    }
    /// Devolve o teclado à janela do Lume depois de um clique fora da página.
    pub fn unfocus(&self) {
        for v in [&self.player, &self.helper].into_iter().flatten() {
            let _ = v.web.focus_parent();
        }
    }
    /// Uma vez, o que a pessoa precisa saber.
    pub fn notice(&mut self) -> Option<&'static str> {
        self.notice.take()
    }

    // ---- fila

    /// Toca uma música, que puxa parecidas para a fila, ou uma lista inteira.
    pub fn play(&mut self, p: &Play, shown: &Item) {
        let video = if p.video.is_empty() { shown.video.clone() } else { p.video.clone() };
        self.fresh();
        if video.is_empty() {
            self.song = Song { title: shown.title.clone(), artist: shown.artist.clone(), thumb: shown.thumb.clone(), playing: true, ..Default::default() };
            self.expect = Some(Instant::now());
            Self::js(&self.player, "pause()");
            let page = shown.browse.clone().map(Key::Browse);
            self.ask(Want::Queue(self.generation, true, page), Job::Queue(p.clone()), false);
            return;
        }
        let first = Item { video: video.clone(), kind: Kind::Song, ..shown.clone() };
        self.queue = Arc::new(vec![first]);
        self.go(0);
        let list = if p.list.is_empty() || !p.list.starts_with("RD") { format!("RDAMVM{video}") } else { p.list.clone() };
        self.ask(Want::Queue(self.generation, false, None), Job::Queue(Play { video, list, params: String::new() }), false)
    }
    /// Toca as músicas de uma página a partir de uma delas. As que faltam carregar entram depois.
    pub fn play_page(&mut self, key: &Key, video: &str, mixed: bool) {
        self.fresh();
        self.shuffle |= mixed;
        let ready = self.pages.get(key).and_then(|e| if let Status::Ready(s) = &e.status { Some(s.clone()) } else { None });
        let Some(s) = ready else {
            self.start = Some((key.clone(), mixed));
            self.expect = Some(Instant::now());
            self.song = Song { playing: true, ..Default::default() };
            self.sheet(key);
            return;
        };
        let all = s.songs().count();
        let mut list: Vec<Item> = s.songs().filter(|i| self.fits(i)).cloned().collect();
        if list.is_empty() {
            self.song = Song::default();
            self.expect = None;
            self.notice = Some(if all > 0 { mark("Essa lista só tem músicas explícitas, e elas estão escondidas") } else { mark("Essa lista não tem músicas que toquem aqui") });
            return;
        }
        for i in &mut list {
            // Num álbum as faixas usam a capa e o artista dele.
            if i.thumb.is_empty() {
                i.thumb = s.thumb.clone()
            }
            if i.artist.is_empty() {
                i.artist = s.sub.split("  ·  ").next().unwrap_or_default().to_owned()
            }
            if let (None, Key::Browse(l)) = (&i.on, key)
                && l.id.starts_with("MPREb")
            {
                i.on = Some(l.clone())
            }
        }
        self.source = Some((key.clone(), all));
        let mut at = list.iter().position(|i| i.video == video).unwrap_or(0);
        if self.shuffle {
            self.before = Some(Arc::new(list.clone()));
            if mixed && video.is_empty() {
                mix(&mut list);
                at = 0
            } else {
                list.swap(0, at);
                mix(&mut list[1..]);
                at = 0
            }
        }
        self.queue = Arc::new(list);
        self.go(at)
    }
    /// Uma faixa da vizinhança não pede uma rádio ao site.
    pub fn neighbor(&mut self,item:Item,token:u64){
        self.fresh();
        self.neighbor=token;
        self.queue=Arc::new(vec![item]);
        self.dry=true;
        self.go(0);
    }
    fn fresh(&mut self) {
        self.neighbor=0;
        self.generation += 1;
        self.queue = Default::default();
        self.at = 0;
        self.source = None;
        self.start = None;
        self.before = None;
        self.grow.clear();
        self.hungry = false;
        self.dry = false;
        self.failures = 0
    }
    /// Toca a música `n` da fila.
    fn go(&mut self, n: usize) {
        let Some(i) = self.queue.get(n).cloned() else { return };
        self.at = n;
        // Quem está vendo clipes continua vendo; de resto o vídeo só volta se a pessoa pedir.
        let known = self.clips.get(&i.video).cloned();
        self.watching &= self.facing && (i.clip || self.keep);
        self.clip = match known {
            _ if !self.watching => Clip::Off,
            _ if i.clip => Clip::On,
            Some(Some(_)) => Clip::On,
            Some(None) => Clip::Missing,
            None => Clip::Looking,
        };
        if self.clip != Clip::On && self.clip != Clip::Looking {
            self.speed = 1.
        }
        self.song = Song { serial: self.song.serial.wrapping_add(1), title: i.title, artist: i.artist, thumb: i.thumb, video: i.video.clone(), secs: i.secs, playing: true, ..Default::default() };
        if self.clip == Clip::Looking {
            // Espera um instante pelo clipe, para a música não começar duas vezes.
            Self::js(&self.player, "pause()");
            self.loaded = i.video.clone();
            self.over = true;
            self.expect = Some(Instant::now());
            self.hold = self.expect;
            return self.ask(Want::Clip(i.video.clone()), Job::Clip(Box::new(self.queue[n].clone())), false);
        }
        let clip = known.flatten().filter(|_| self.clip == Clip::On && !i.clip);
        self.load(clip.unwrap_or(i.video), 0.)
    }
    /// Pode aparecer e tocar, conforme o filtro de explícitas.
    pub fn fits(&self, i: &Item) -> bool {
        !(self.clean && i.explicit && i.kind == Kind::Song)
    }
    pub fn set_clean(&mut self, on: bool) {
        self.clean = on;
        for n in (0..self.queue.len()).rev() {
            if !self.fits(&self.queue[n]) {
                self.remove(n)
            }
        }
    }
    /// A pessoa está vendo clipes, mesmo que a música atual não tenha.
    pub fn watching(&self) -> bool {
        self.watching && self.keep
    }
    /// Volume que chega ao player.
    pub fn heard(&self) -> f32 {
        self.volume * self.hush
    }
    /// Prepara as próximas: o clipe, para quem está vendo, e a classificação, para quem filtra.
    fn ahead(&mut self) {
        if self.watching
            && self.keep
            && self.facing
            && matches!(self.clip, Clip::On | Clip::Missing)
            && let Some(i) = self.queue.get(self.at + 1)
            && !i.clip
            && !self.clips.contains_key(&i.video)
            && !self.tried.contains(&i.video)
        {
            let i = i.clone();
            self.tried.insert(i.video.clone());
            self.ask(Want::Ahead(i.video.clone()), Job::Clip(Box::new(i)), false)
        }
        if self.clean {
            let new: Vec<Item> = self.queue.iter().skip(self.at).take(4).filter(|i| !i.rated && !self.tried.contains(&format!("E{}", i.video))).cloned().collect();
            for i in new {
                self.tried.insert(format!("E{}", i.video));
                self.ask(Want::Rating(i.video.clone()), Job::Rating(Box::new(i)), false)
            }
        }
    }
    fn rate(&mut self, video: &str, explicit: bool) {
        if !self.queue.iter().any(|i| i.video == video) {
            return;
        }
        for i in Arc::make_mut(&mut self.queue).iter_mut().filter(|i| i.video == video) {
            (i.rated, i.explicit) = (true, explicit)
        }
        if self.clean && explicit {
            for n in (0..self.queue.len()).rev() {
                if self.queue[n].video == video {
                    self.remove(n)
                }
            }
            if self.queue[self.at].video == video && self.song.playing {
                self.notice = Some(mark("Pulei uma música explícita"));
                self.advance()
            }
        }
    }
    pub fn jump(&mut self, n: usize) {
        self.failures = 0;
        self.go(n)
    }
    pub fn skip(&mut self, next: bool) {
        self.failures = 0;
        if next {
            self.advance()
        } else if self.pos() > 4. || self.at == 0 {
            self.seek(0.)
        } else {
            self.go(self.at - 1)
        }
    }
    fn advance(&mut self) {
        if self.neighbor!=0 {return self.stop()}
        if self.queue.is_empty() {
        } else if self.at + 1 < self.queue.len() {
            self.go(self.at + 1)
        } else if self.repeat == Repeat::All {
            self.go(0)
        } else if self.dry {
            self.stop()
        } else {
            self.hungry = true;
            self.song.playing = true;
            self.expect = Some(Instant::now())
        }
    }
    fn stop(&mut self) {
        if self.neighbor!=0 {self.neighbor_done=std::mem::take(&mut self.neighbor);}
        self.song.playing = false;
        self.expect = None;
        self.hungry = false
    }
    /// Põe na fila que está tocando.
    pub fn add(&mut self, i: &Item, next: bool) {
        let to = if next { (self.at + 1).min(self.queue.len()) } else { self.queue.len() };
        Arc::make_mut(&mut self.queue).insert(to, i.clone())
    }
    pub fn remove(&mut self, n: usize) {
        if n < self.queue.len() && n != self.at {
            let gone = Arc::make_mut(&mut self.queue).remove(n);
            if let Some(b) = &mut self.before {
                Arc::make_mut(b).retain(|i| i.video != gone.video)
            }
            self.at -= (n < self.at) as usize
        }
    }
    pub fn set_shuffle(&mut self, on: bool) {
        if on == self.shuffle {
            return;
        }
        self.shuffle = on;
        if on {
            self.before = Some(self.queue.clone());
            if self.at + 1 < self.queue.len() {
                mix(&mut Arc::make_mut(&mut self.queue)[self.at + 1..])
            }
        } else if let Some(b) = self.before.take() {
            // Volta à ordem de antes, com o que entrou depois no fim.
            let known: HashSet<&str> = b.iter().map(|i| i.video.as_str()).collect();
            let mut list = (*b).clone();
            list.extend(self.queue.iter().filter(|i| !known.contains(i.video.as_str())).cloned());
            self.at = list.iter().position(|i| i.video == self.song.video).unwrap_or(0);
            self.queue = Arc::new(list)
        }
    }
    /// Mantém músicas à frente: o resto da lista e, depois dela, o rádio da última.
    fn feed(&mut self) {
        if let Some((key, taken)) = self.source.clone() {
            let Some(Entry { status: Status::Ready(s), growing, .. }) = self.pages.get(&key) else { return self.source = None };
            let (s, growing) = (s.clone(), *growing);
            let mut new: Vec<Item> = s.songs().skip(taken).cloned().collect();
            if !new.is_empty() {
                self.source = Some((key.clone(), taken + new.len()));
                new.retain(|i| self.fits(i));
                if let Some(b) = &mut self.before {
                    Arc::make_mut(b).extend(new.iter().cloned())
                }
                if self.shuffle {
                    mix(&mut new)
                }
                Arc::make_mut(&mut self.queue).extend(new)
            }
            if growing {
            } else if s.next.is_empty() || self.queue.len() > 2000 {
                self.source = None
            } else {
                self.more(&key)
            }
            return;
        }
        let near = self.at + 3 >= self.queue.len() && self.repeat == Repeat::Off;
        let asked = self.asks.values().any(|a| matches!(a.want, Want::Grow(g) | Want::Queue(g, ..) if g == self.generation));
        if (near || self.hungry)
            && !asked
            && !self.dry
            && !self.asleep
            && let Some(last) = self.queue.last()
        {
            let job = if self.grow.is_empty() { Job::Queue(Play { video: last.video.clone(), list: format!("RDAMVM{}", last.video), params: String::new() }) } else { Job::MoreQueue(self.grow.clone()) };
            self.ask(Want::Grow(self.generation), job, false)
        }
    }

    // ---- som

    fn load(&mut self, video: String, at: f32) {
        self.over = false;
        self.asleep = false;
        self.expect = Some(Instant::now());
        self.heard = Instant::now();
        self.pleaded = false;
        self.high = false;
        self.hold = None;
        if self.account.route == Route::Nowhere && unix().saturating_sub(self.account.judged) > AGAIN {
            self.account.route = Route::New
        }
        if self.account.route == Route::Trial && video != self.loaded {
            // Outra música no meio da comparação: recomeça pelo player leve.
            self.account.route = Route::New
        }
        let page = self.by_page();
        if self.player.as_ref().is_some_and(|p| p.page != page) {
            self.player = None
        }
        if self.worn && self.helper.is_none() && self.clip == Clip::Off {
            // Entre uma música e outra, começa num navegador limpo.
            self.worn = false;
            self.leaving = true;
            self.player = None;
            self.profile = None
        }
        self.loaded = video.clone();
        let rich = if self.rich() { format!(",{}", !forced()) } else { String::new() };
        let soft = if std::mem::take(&mut self.soft) { if rich.is_empty() { ",undefined,true" } else { ",true" } } else { "" };
        match &mut self.player {
            Some(p) if p.ready => {
                p.used = Instant::now();
                self.turn += 1;
                self.pleaded = !rich.is_empty();
                let call = format!("load({},{at},{}{rich}{soft})", json!(video), self.turn);
                Self::js(&self.player, &call)
            }
            _ => {
                self.waiting = Some((video, at));
                // Quem abre o player é o próximo quadro.
                self.ctx.request_repaint()
            }
        }
    }
    /// Vale pedir a faixa alta: a conta assina e a pessoa quer.
    fn rich(&self) -> bool {
        self.best_sound && self.account.logged && self.account.premium == Some(true)
    }
    /// O som deve sair da página completa. O clipe sempre usa o player leve, sem a cara do site.
    fn by_page(&self) -> bool {
        self.rich() && self.clip != Clip::On && matches!(self.account.route, Route::Trial | Route::Page)
    }
    /// Falta saber se a conta assina.
    fn curious(&self) -> bool {
        self.best_sound && self.account.logged && self.account.premium.is_none() && !self.checked && !self.signing
    }
    /// Liga ou desliga a faixa alta. Vale já na música que está tocando.
    pub fn set_best(&mut self, on: bool) {
        self.best_sound = on;
        self.checked = false;
        if on && self.account.route == Route::Nowhere {
            self.account.route = Route::New;
            self.account.misses = 0
        }
        if self.song.playing && self.account.premium == Some(true) && !self.loaded.is_empty() {
            let at = self.pos();
            self.load(self.loaded.clone(), at)
        }
    }
    /// Decide por onde vem a faixa alta, olhando o que o YouTube mandou de verdade.
    fn judge(&mut self, b: &Beat) {
        let page = self.player.as_ref().is_some_and(|p| p.page);
        let was = self.account.route;
        let (route, misses) = decide(was, self.account.misses, page, b.high);
        // Oferecida mas ainda não tocando: o player costuma subir nos primeiros segundos.
        if !b.high && b.offer && self.began.elapsed() < Duration::from_secs(12) {
            return;
        }
        self.judged = self.turn;
        self.account.misses = misses;
        if route != was {
            self.account.route = route;
            self.account.judged = unix();
            self.save()
        }
        if was == Route::New && route == Route::Trial {
            let at = self.pos();
            self.load(self.loaded.clone(), at)
        }
    }
    /// Anota num arquivo local a qualidade que está tocando: nada da conta nem da música.
    fn note(&mut self, b: &Beat) {
        let Some([_, kbps, hz]) = b.sound else { return };
        let page = self.player.as_ref().is_some_and(|p| p.page);
        let t = format!(
            "fonte={} faixa={} kbps={kbps} hz={hz} alta={} oferecida={} melhor={} premium={:?} conta_no_player={:?} caminho={:?}\n",
            if page { "pagina" } else { "leve" },
            b.tag,
            b.high,
            b.offer,
            b.best,
            self.account.premium,
            b.member,
            self.account.route
        );
        if t != self.noted {
            let _ = std::fs::write(self.dir.with_extension("som.txt"), &t);
            self.noted = t
        }
    }
    /// O que dizer sobre a qualidade nos Ajustes.
    pub fn sound_note(&self) -> &'static str {
        match (self.account.premium, self.account.route) {
            _ if self.high => mark("É a alta do Premium."),
            _ if !self.best_sound => mark("A alta do Premium está desligada."),
            _ if !self.account.logged => mark("A alta precisa de conta Premium."),
            (Some(false), _) => mark("A alta precisa do Premium, e o YouTube diz que esta conta não tem."),
            (None, _) => mark("Ainda não deu para saber se a conta tem Premium."),
            _ if self.clip == Clip::On => mark("Com o clipe aberto, vale o som do clipe."),
            (_, Route::New | Route::Trial) => mark("Procurando a alta do Premium."),
            (_, Route::Nowhere) => mark("O YouTube não mandou a alta do Premium para o Lume."),
            _ => mark("Esta música não veio na alta."),
        }
    }
    pub fn loading(&self) -> bool {
        self.expect.is_some()
    }
    pub fn toggle(&mut self) {
        if self.song.playing {
            self.pause()
        } else if !self.queue.is_empty() {
            self.song.playing = true;
            if self.asleep || self.over || self.player.is_none() {
                let at = if self.over { 0. } else { self.song.pos };
                self.load(self.loaded.clone(), at)
            } else {
                self.heard = Instant::now();
                Self::js(&self.player, "play()")
            }
        }
    }
    pub fn pause(&mut self) {
        if self.waiting.take().is_some() {
            // O pedido ainda não começou: não deixa começar depois.
            self.asleep = true
        }
        self.song.pos = self.pos();
        let pending=std::mem::take(&mut self.neighbor);
        self.stop();
        self.neighbor=pending;
        Self::js(&self.player, "pause()")
    }
    pub fn seek(&mut self, t: f32) {
        self.song.pos = t;
        self.heard = Instant::now();
        if self.over && self.song.playing { self.load(self.loaded.clone(), t) } else { Self::js(&self.player, &format!("seek({t})")) }
    }
    pub fn set_volume(&mut self, v: f32) {
        self.volume = v;
        self.voice()
    }
    /// Volume extra, de 0 a 1, para o som sumir aos poucos.
    pub fn set_hush(&mut self, k: f32) {
        if self.hush != k {
            self.hush = k;
            self.voice()
        }
    }
    fn voice(&self) {
        Self::js(&self.player, &format!("volume({})", (self.volume * self.hush * 100.).round()))
    }
    /// Curva do equalizador: volume de segurança e as dez faixas. `None` desliga.
    pub fn set_eq(&mut self, curve: Option<(f32, crate::eq::Gains)>) {
        self.eq = curve.map(|(guard, g)| json!(std::iter::once(guard).chain(g).collect::<Vec<_>>()).to_string()).unwrap_or_default();
        self.deaf = false;
        self.tune()
    }
    fn tune(&self) {
        Self::js(&self.player, &format!("tune({})", if self.eq.is_empty() { "null" } else { &self.eq }))
    }
    /// Posição agora: o player avisa de tempos em tempos e o Lume completa.
    pub fn pos(&self) -> f32 {
        let run = if self.song.playing && self.expect.is_none() { self.heard.elapsed().as_secs_f32().min(1.5) * self.dressed.1 } else { 0. };
        if self.song.secs > 0. { (self.song.pos + run).min(self.song.secs) } else { self.song.pos }
    }
    /// Mostra o clipe da música ou volta para a capa. O som continua o mesmo ao voltar.
    pub fn toggle_clip(&mut self) {
        let Some(i) = self.queue.get(self.at).cloned() else { return };
        self.watching = !matches!(self.clip, Clip::On | Clip::Looking);
        if !self.watching {
            self.clip = Clip::Off;
            self.speed = 1.;
            if self.hold.is_some() {
                // Desistiu do clipe antes de ele chegar: toca a música.
                self.load(self.song.video.clone(), 0.)
            }
        } else if i.clip || self.loaded != i.video {
            self.clip = Clip::On;
            if self.player.is_none() {
                self.toggle()
            } else if self.player.as_ref().is_some_and(|p| p.page) && !self.loaded.is_empty() {
                // A página completa nunca aparece: o clipe abre no player leve, do mesmo ponto.
                let at = self.pos();
                self.load(self.loaded.clone(), at)
            }
        } else {
            self.clip = Clip::Looking;
            self.ask(Want::Clip(i.video.clone()), Job::Clip(Box::new(i)), false)
        }
    }
    /// O clipe da próxima ainda está chegando.
    pub fn holding(&self) -> bool {
        self.hold.is_some() && self.clip == Clip::Looking
    }
    /// Processo do navegador do player, o dono do som no Windows.
    pub fn pid(&self) -> Option<u32> {
        use wry::WebViewExtWindows;
        let mut id = 0;
        unsafe { self.player.as_ref()?.web.webview().BrowserProcessId(&mut id) }.ok()?;
        (id > 0).then_some(id)
    }
    /// Minimizado, ninguém vê a luz do clipe: o player para de ler as cores.
    pub fn dim(&mut self) {
        if self.glowing != 0 {
            self.glowing = 0;
            Self::js(&self.player, "glow(0)")
        }
    }
    /// Cores novas das beiradas do clipe, se chegaram.
    pub fn halo(&mut self) -> Option<Halo> {
        self.inbox.lock().unwrap().glow.take()
    }
    /// Apertaram Esc com o teclado no clipe.
    pub fn escaped(&mut self) -> bool {
        std::mem::take(&mut self.inbox.lock().unwrap().esc)
    }
    /// O som que o YouTube está mandando.
    pub fn quality_now(&self) -> Option<String> {
        let [kind, kbps, hz] = self.sound?;
        let name = ["", "Opus", "AAC"].get(kind as usize).copied().filter(|s| !s.is_empty()).unwrap_or(tr("Áudio"));
        Some(format!("{name}  ·  {kbps} kbps  ·  {:.1} kHz", hz as f32 / 1000.))
    }
    pub fn kbps(&self) -> u32 {
        self.sound.map_or(0, |s| s[1])
    }
    /// Letra da música atual, pedida quando a tela dela abre.
    pub fn lyrics(&mut self) -> Lyrics {
        let v = self.song.video.clone();
        if v.is_empty() {
            return Lyrics::Loading;
        }
        if self.words.0 != v {
            self.words = (v.clone(), Lyrics::Loading);
            self.ask(Want::Lyrics(v.clone()), Job::Lyrics(v), false)
        }
        self.words.1.clone()
    }

    // ---- páginas

    fn ask(&mut self, want: Want, job: Job, own: bool) {
        self.last_id += 1;
        let id = self.last_id;
        if own {
            if self.helper.as_ref().is_some_and(|h| h.ready) {
                self.send(id, &job)
            }
        } else {
            let (inbox, ctx, j) = (self.inbox.clone(), self.ctx.clone(), job.clone());
            std::thread::spawn(move || {
                let r = j.run();
                inbox.lock().unwrap().replies.push((id, r));
                ctx.request_repaint()
            });
        }
        self.asks.insert(id, Asked { want, job, own, at: Instant::now() });
    }
    fn send(&self, id: u64, job: &Job) {
        let (path, body) = job.request();
        Self::js(&self.helper, &format!("ask({id},{},{body})", json!(path)))
    }
    pub fn logged(&self) -> bool {
        self.account.logged
    }
    /// Páginas que só a conta enxerga.
    fn own(&self, key: &Key) -> bool {
        matches!(key, Key::Browse(l) if self.account.logged && (OWN.contains(&l.id.as_str()) || PRIVATE.contains(&l.id.as_str()) || self.account.sheets.iter().any(|s| s.0 == *l)))
    }
    /// Conteúdo de uma busca ou página. Pede na primeira vez.
    pub fn sheet(&mut self, key: &Key) -> Status {
        let now = Instant::now();
        let own = self.own(key);
        if let Some(e) = self.pages.get_mut(key) {
            // Reabrir a página mais tarde atualiza; enquanto ela está na tela, nada muda sozinho.
            let stale = e.asked.is_none_or(|t| t.elapsed() > if own { FRESH_OWN } else { FRESH }) && (own || e.used.elapsed() > Duration::from_secs(2));
            e.used = now;
            if !stale {
                return e.status.clone();
            }
        }
        self.reload(key)
    }
    /// O que já está guardado, sem abrir a página da conta só para atualizar.
    pub fn peek(&mut self, key: &Key) -> Status {
        match self.pages.get(key) {
            Some(e) if self.own(key) && matches!(e.status, Status::Ready(_)) => e.status.clone(),
            _ => self.sheet(key),
        }
    }
    /// Pede de novo, mostrando o que já havia enquanto isso.
    pub fn reload(&mut self, key: &Key) -> Status {
        let now = Instant::now();
        let own = self.own(key);
        let kept = self.pages.remove(key).map(|e| e.status).filter(|s| matches!(s, Status::Ready(_)));
        let status = kept.unwrap_or(Status::Loading);
        self.pages.insert(key.clone(), Entry { status: status.clone(), asked: Some(now), used: now, growing: false });
        if self.pages.len() > 60 {
            let old = self.pages.iter().filter(|x| !self.own(x.0)).min_by_key(|x| x.1.used).map(|x| x.0.clone());
            old.and_then(|k| self.pages.remove(&k));
        }
        let job = match key {
            Key::Search(q, f) => Job::Search(q.clone(), f),
            Key::Browse(l) => Job::Browse(l.clone()),
        };
        self.ask(Want::Page(key.clone()), job, own);
        status
    }
    /// Traz a continuação de uma lista longa.
    pub fn more(&mut self, key: &Key) {
        let own = self.own(key);
        let Some(e) = self.pages.get_mut(key) else { return };
        let Status::Ready(s) = &e.status else { return };
        if e.growing || s.next.is_empty() {
            return;
        }
        e.growing = true;
        let job = Job::More(s.next.clone(), matches!(key, Key::Search(..)));
        self.ask(Want::More(key.clone()), job, own)
    }
    /// O idioma mudou: as páginas guardadas são pedidas de novo quando forem abertas.
    pub fn relearn(&mut self) {
        self.pages.values_mut().for_each(|e| e.asked = None)
    }
    /// Tenta de novo o que falhou.
    pub fn retry(&mut self) {
        self.pages.retain(|_, e| matches!(e.status, Status::Ready(_)))
    }
    /// Está falando com a página da conta.
    pub fn syncing(&self) -> bool {
        self.asks.values().any(|a| a.own)
    }
    pub fn liked(&self) -> bool {
        self.account.likes.contains(&self.song.video)
    }
    pub fn like(&mut self) {
        let v = self.song.video.clone();
        if v.is_empty() {
            return;
        }
        let on = !self.account.likes.remove(&v);
        if on {
            self.account.likes.insert(v.clone());
        }
        self.save();
        self.ask(Want::Like, Job::Like(v, on), true)
    }
    fn save(&self) {
        let _ = library::store(&self.dir.with_extension("json"), &self.account);
    }
    fn answer(&mut self, id: u64, r: Result<Reply, Fail>) {
        let Some(a) = self.asks.remove(&id) else { return };
        #[cfg(feature = "roteiro")]
        eprintln!("{:?} {}", a.at.elapsed(), format!("{:?}", a.job).chars().take(90).collect::<String>());
        #[cfg(feature = "roteiro")]
        if let Err(e) = &r {
            eprintln!("pedido {:?} falhou: {e:?}", a.job)
        }
        match (a.want, r) {
            (Want::Page(key), r) => {
                // Vazia ou com erro para quem está fora da conta: pode ser uma página particular. Pede uma vez pela
                // conta. Se o site pediu uma pausa ou a internet caiu, não insiste.
                let shut = match &r {
                    Ok(Reply::Sheet(s)) => s.sections.is_empty(),
                    Err(e) => matches!(e, Fail::Broken | Fail::Refused),
                    _ => false,
                };
                if shut && !a.own && self.account.logged && matches!(key, Key::Browse(_)) {
                    return self.ask(Want::Page(key), a.job, true);
                }
                let new = match r {
                    Ok(Reply::Sheet(s)) => {
                        if s.strange {
                            Status::Strange
                        } else {
                            Status::Ready(Arc::new(s))
                        }
                    }
                    Err(Fail::Offline) => Status::Offline,
                    Err(Fail::Broken) => Status::Broken,
                    Err(Fail::Busy) => Status::Busy,
                    _ => Status::Strange,
                };
                if a.own {
                    self.keep(&key, &new)
                }
                if let Some(e) = self.pages.get_mut(&key)
                    && (matches!(new, Status::Ready(_)) || !matches!(e.status, Status::Ready(_)))
                {
                    e.status = new.clone()
                }
                if let Some((k, mixed)) = self.start.take_if(|s| s.0 == key) {
                    if let Status::Ready(_) = new { self.play_page(&k, "", mixed) } else { self.fail(mark("Não deu para abrir essa lista agora")) }
                }
            }
            (Want::More(key), r) => {
                let Some(e) = self.pages.get_mut(&key) else { return };
                e.growing = false;
                let Status::Ready(s) = &mut e.status else { return };
                let s = Arc::make_mut(s);
                let new = if let Ok(Reply::Sheet(n)) = r { n } else { Sheet::default() };
                // Sem continuação nova, fica com o que já tem.
                s.next = if new.sections.is_empty() || new.next == s.next { String::new() } else { new.next };
                for part in new.sections {
                    match s.sections.last_mut() {
                        Some(l) if part.title.is_empty() || part.title == l.title => l.items.extend(part.items),
                        _ => s.sections.push(part),
                    }
                }
            }
            (Want::Queue(g, begin, page), r) if g == self.generation => {
                let p = if let Ok(Reply::Panel(p)) = r { p } else { Default::default() };
                if !begin {
                    // A música já toca: entram as próximas, sem repetir as que a pessoa pôs na fila.
                    self.grow = p.next;
                    self.extend(p.items);
                    if std::mem::take(&mut self.hungry) {
                        self.advance()
                    }
                } else if !p.items.is_empty() {
                    self.grow = p.next;
                    let first = p.items.get(p.at).map(|i| i.video.clone()).unwrap_or_default();
                    let mut list: Vec<Item> = p.items.into_iter().filter(|i| self.fits(i)).collect();
                    if list.is_empty() {
                        return self.fail(mark("Essa lista só tem músicas explícitas, e elas estão escondidas"));
                    }
                    let at = list.iter().position(|i| i.video == first).unwrap_or(0);
                    if self.shuffle {
                        self.before = Some(Arc::new(list.clone()));
                        mix(&mut list)
                    }
                    self.queue = Arc::new(list);
                    self.go(if self.shuffle { 0 } else { at })
                } else if let Some(k) = page {
                    self.play_page(&k, "", false)
                } else {
                    self.fail(mark("Não deu para tocar essa lista agora"))
                }
            }
            (Want::Grow(g), r) if g == self.generation => {
                let p = if let Ok(Reply::Panel(p)) = r { p } else { Default::default() };
                self.grow = p.next;
                let had = self.queue.len();
                self.extend(p.items);
                self.dry = self.queue.len() == had;
                if std::mem::take(&mut self.hungry) {
                    self.advance()
                }
            }
            (Want::Lyrics(v), r) => {
                if self.words.0 == v {
                    self.words.1 = Lyrics::Ready(Arc::new(if let Ok(Reply::Lyrics(l)) = r { l.into_iter().map(|l| (-1., l)).collect() } else { vec![] }))
                }
            }
            (Want::Ahead(v), Ok(Reply::Clip(c))) => {
                // Nos testes, finge que a próxima não tem clipe.
                #[cfg(feature = "roteiro")]
                let c = c.filter(|_| std::env::var_os("LUME_SEM_CLIPE").is_none());
                self.clips.insert(v, c.map(|c| c.video));
            }
            (Want::Rating(v), Ok(Reply::Rating(x))) => self.rate(&v, x),
            (Want::Clip(v), r) => {
                if let Ok(Reply::Clip(c)) = &r {
                    self.clips.insert(v.clone(), c.as_ref().map(|c| c.video.clone()));
                }
                let waited = self.hold.is_some();
                if self.song.video != v || self.clip != Clip::Looking {
                } else if let Ok(Reply::Clip(Some(c))) = r {
                    self.clip = Clip::On;
                    self.song.pos = 0.;
                    if waited && !self.song.playing {
                        // Pausada durante a espera: fica pronta para o play.
                        self.hold = None;
                        self.loaded = c.video
                    } else {
                        self.song.playing = true;
                        self.load(c.video, 0.)
                    }
                } else {
                    // Não ter clipe é uma resposta; falhar não é: o botão continua valendo, e as próximas não insistem.
                    let busy = matches!(r, Err(Fail::Busy));
                    self.clip = if r.is_ok() { Clip::Missing } else { Clip::Off };
                    self.watching &= r.is_ok();
                    if !waited || busy {
                        self.notice = Some(if busy {
                            mark("O YouTube pediu uma pausa. Tente o clipe mais tarde")
                        } else if r.is_ok() {
                            mark("Não achei um clipe dessa música")
                        } else {
                            mark("Não consegui procurar o clipe agora")
                        })
                    }
                    if !waited {
                    } else if self.song.playing {
                        self.load(v, 0.)
                    } else {
                        self.hold = None
                    }
                }
            }
            (Want::Like, Err(_)) => self.notice = Some(mark("A curtida ficou no Lume, mas não chegou à sua conta")),
            _ => {}
        }
    }
    fn extend(&mut self, items: Vec<Item>) {
        let known: HashSet<String> = self.queue.iter().map(|i| i.video.clone()).collect();
        let mut new: Vec<Item> = items.into_iter().filter(|i| !known.contains(&i.video) && self.fits(i)).collect();
        if self.shuffle {
            mix(&mut new)
        }
        Arc::make_mut(&mut self.queue).extend(new)
    }
    fn fail(&mut self, why: &'static str) {
        self.stop();
        self.notice = Some(why);
        if self.queue.is_empty() {
            self.song = Song::default()
        }
    }
    /// Guarda no PC o que veio da conta, para abrir na hora da próxima vez.
    fn keep(&mut self, key: &Key, s: &Status) {
        let (Key::Browse(l), Status::Ready(s)) = (key, s) else { return };
        if l.id == LIKED {
            self.account.likes.extend(s.songs().map(|i| i.video.clone()))
        }
        self.account.sheets.retain(|x| x.0 != *l);
        self.account.sheets.push((l.clone(), unix(), (**s).clone()));
        if self.account.sheets.len() > 40 {
            let old = self.account.sheets.iter().position(|x| !OWN.contains(&x.0.id.as_str()));
            old.map(|n| self.account.sheets.remove(n));
        }
        self.save()
    }

    // ---- conta

    /// Endereço de login aberto agora, para a pessoa saber onde está digitando.
    pub fn login_host(&self) -> Option<String> {
        let g = self.inbox.lock().unwrap();
        (self.signing && !g.host.is_empty() && g.host != "music.youtube.com").then(|| g.host.clone())
    }
    /// Abre a entrada do Google. A página só é mostrada quando estiver lá.
    pub fn login(&mut self) {
        // As outras páginas usam um navegador reduzido, que precisa fechar antes.
        if self.song.playing {
            self.pause()
        }
        self.asleep = !self.queue.is_empty();
        self.close();
        self.on = true;
        self.signing = true;
        self.sent = false;
        self.error.clear()
    }
    pub fn signing(&self) -> bool {
        self.signing
    }
    pub fn cancel_login(&mut self) {
        self.signing = false;
        self.helper = None
    }
    /// Voltou do Google sem entrar na conta.
    pub fn gave_up(&self) -> bool {
        self.signing && self.sent && self.login_host().is_none() && self.helper.as_ref().is_some_and(|h| h.ready)
    }
    fn close(&mut self) {
        self.player = None;
        self.helper = None;
        self.profile = None;
        self.waiting = None;
        let mut g = self.inbox.lock().unwrap();
        g.beats.clear();
        g.host.clear();
        g.logged = None
    }
    /// Começa a apagar o login e os dados do site guardados neste PC. O fim chega por `forgotten`.
    pub fn forget(&mut self, ctx: &Context) {
        if self.wiping.is_some() {
            return;
        }
        // Fecha o navegador embutido, que segura os arquivos por alguns instantes.
        self.close();
        self.on = false;
        self.signing = false;
        self.fresh();
        self.song = Song::default();
        self.expect = None;
        self.asleep = false;
        self.clip = Clip::Off;
        self.speed = 1.;
        self.pages.clear();
        self.asks.clear();
        self.account = Account::default();
        self.unsure = false;
        self.checked = false;
        self.high = false;
        let _ = std::fs::remove_file(self.dir.with_extension("json"));
        let _ = std::fs::remove_file(self.dir.with_extension("som.txt"));
        let (tx, rx) = mpsc::channel();
        let (dir, c) = (self.dir.clone(), ctx.clone());
        self.wiping = Some(rx);
        std::thread::spawn(move || {
            let mark = dir.with_extension("apagar");
            let _ = std::fs::write(&mark, "");
            let done = (0..40).any(|_| {
                std::thread::sleep(Duration::from_millis(250));
                wipe(&dir)
            });
            if done {
                let _ = std::fs::remove_file(mark);
            }
            let _ = tx.send(done);
            c.request_repaint()
        });
    }
    /// Uma vez, quando a saída termina: verdadeiro se tudo foi mesmo apagado.
    pub fn forgotten(&mut self) -> Option<bool> {
        let done = self.wiping.as_ref()?.try_recv().ok()?;
        self.wiping = None;
        Some(done)
    }

    // ---- janela

    fn create(&mut self, window: &Window, which: Which, page: bool, url: &str) -> Result<View, String> {
        if self.dir.with_extension("apagar").exists() {
            return Err(tr("O login anterior ainda está sendo apagado. Feche e abra o Lume para terminar.").into());
        }
        std::fs::create_dir_all(&self.dir).map_err(|e| e.to_string())?;
        let dir = self.dir.clone();
        let profile = self.profile.get_or_insert_with(|| wry::WebContext::new(Some(dir)));
        // Diferente do padrão da biblioteca, mantém ligada a proteção contra páginas falsas.
        // Quem fala com as teclas de mídia é o Lume, não a página.
        let mut args = format!("--disable-features=msWebOOUI,msPdfOOUI,HardwareMediaKeyHandling,MediaSessionService,AudioServiceOutOfProcess --autoplay-policy=no-user-gesture-required --lang={0} --accept-lang={0}", self.speaks.get_or_init(lang::code));
        if which != Which::Login {
            args += " --disable-gpu --js-flags=--lite-mode --enable-features=NetworkServiceInProcess2"
        }
        if self.mute {
            args += " --mute-audio"
        }
        #[cfg(feature = "roteiro")]
        if let Ok(x) = std::env::var("LUME_WEB_ARGS") {
            args += " ";
            args += &x
        }
        let (nav, fresh, post, c, c2, c3) = (self.inbox.clone(), self.inbox.clone(), self.inbox.clone(), self.ctx.clone(), self.ctx.clone(), self.ctx.clone());
        let home = if which == Which::Player && !page { Place::Embed } else { Place::Music };
        let door = format!("<!doctype html><title>Lume</title><script>location.replace({})</script>", json!(url));
        let web = wry::WebViewBuilder::new_with_web_context(profile)
            .with_https_scheme(true)
            .with_custom_protocol("lume".into(), move |_, _| wry::http::Response::builder().header("Content-Type", "text/html").body(door.clone().into_bytes().into()).unwrap_or_default())
            .with_bounds(bounds(PARKED))
            .with_additional_browser_args(args)
            .with_theme(wry::Theme::Dark)
            .with_background_color((17, 15, 18, 255))
            .with_focused(false)
            .with_devtools(false)
            .with_browser_accelerator_keys(false)
            .with_browser_extensions_enabled(false)
            .with_general_autofill_enabled(false)
            .with_permission_handler(|_| wry::PermissionResponse::Deny)
            .with_download_started_handler(|_, _| false)
            .with_initialization_script(if which == Which::Player { format!("window.__volume={};window.__lang='{}';{}", (self.volume * 100.).round(), lang::code(), include_str!("player.js")) } else { include_str!("account.js").to_owned() })
            .with_ipc_handler(move |r| {
                // Só a página esperada fala com o Lume.
                if place(&r.uri().to_string()) != home || r.body().len() > 24_000_000 {
                    return;
                }
                if let Ok(m) = serde_json::from_str::<Message>(r.body()) {
                    let mut g = post.lock().unwrap();
                    if let (Some(c), Which::Player) = (m.glow, which) {
                        // Quem desenha já está redesenhando por conta própria.
                        g.glow = Some(c);
                        return;
                    }
                    if let (Some(b), Which::Player) = (m.beat, which) {
                        g.beats.push(b)
                    } else if m.esc && which == Which::Player {
                        g.esc = true
                    } else if which != Which::Player {
                        g.logged = m.logged.or(g.logged);
                        g.premium = m.premium.or(g.premium);
                        if let Some(id) = m.id {
                            g.raw.push((id, m.data))
                        }
                    }
                    c3.request_repaint()
                }
            })
            .with_new_window_req_handler(move |url, _| {
                if page {
                    // Escondida, ela não abre nada por conta própria.
                } else if which == Which::Player || place(&url) == Place::Outside {
                    outside(&url)
                } else {
                    fresh.lock().unwrap().go = Some(url);
                    c2.request_repaint()
                }
                wry::NewWindowResponse::Deny
            })
            .with_navigation_handler(move |url| {
                let to = place(&url);
                let ok = if page {
                    matches!(to, Place::Music | Place::Login)
                } else if which == Which::Player {
                    to == Place::Embed || url == DOOR
                } else {
                    matches!(to, Place::Music | Place::Login)
                };
                if !ok {
                    if !page {
                        outside(&url)
                    }
                } else if which != Which::Player {
                    nav.lock().unwrap().host = site(&url).map(|x| x.0.to_owned()).unwrap_or_default()
                }
                c.request_repaint();
                ok
            })
            .with_url(if which == Which::Player && !page { "lume://localhost/" } else { url })
            .build_as_child(window)
            .map_err(|e| e.to_string())?;
        let now = Instant::now();
        Ok(View { web, which, page, ready: false, born: now, used: now, area: PARKED })
    }
    /// Abre as páginas que fazem falta agora e fecha as que não fazem mais. Funciona com a janela minimizada.
    pub fn keep_up(&mut self, window: &Window) {
        if !self.on || self.wiping.is_some() {
            return;
        }
        if self.helper.as_ref().is_some_and(|h| h.born.elapsed() > PATIENCE) {
            self.checked = true
        }
        let own = self.asks.values().any(|a| a.own) || self.curious();
        // O navegador do login sai logo se houver música esperando: ela usa o reduzido.
        if self.helper.as_ref().is_some_and(|h| !self.signing && !own && (h.used.elapsed() > Duration::from_secs(8) || h.which == Which::Login && self.waiting.is_some())) {
            self.helper = None;
            self.worn = self.player.is_some()
        }
        if own && let Some(h) = &mut self.helper {
            h.used = Instant::now()
        }
        let idle = self.player.as_ref().is_some_and(|p| !self.song.playing && self.expect.is_none() && p.used.elapsed() > IDLE);
        if idle {
            // Parada há um tempo: fecha o player e continua do mesmo ponto quando a pessoa voltar.
            self.player = None;
            self.asleep = true
        } else if self.song.playing
            && let Some(p) = &mut self.player
        {
            p.used = Instant::now()
        }
        let which = if self.signing { Which::Login } else { Which::Account };
        let full = self.helper.as_ref().is_some_and(|h| h.which == Which::Login);
        let next = if (own || self.signing) && self.helper.is_none() {
            Some((which, HOME.to_owned() + lang::code(), 0.))
        } else if !full
            && self.player.is_none()
            && let Some((v, at)) = &self.waiting
        {
            let id: String = v.chars().filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_')).collect();
            // Na faixa alta quem começa a música é o Lume, com o pedido completo.
            let auto = u8::from(!self.rich());
            Some((
                Which::Player,
                if self.by_page() { STAGE.to_owned() + lang::code() } else { format!("https://www.youtube.com/embed/{id}?autoplay={auto}&controls=0&disablekb=1&fs=0&iv_load_policy=3&rel=0&playsinline=1&hl={}&start={}", lang::code(), *at as u32) },
                *at,
            ))
        } else {
            None
        };
        let Some((which, url, at)) = next else { return self.opening = None };
        if !self.error.is_empty() {
            return;
        }
        let since = *self.opening.get_or_insert_with(Instant::now);
        // O navegador reduzido e o completo não convivem: espera o outro terminar de fechar.
        // Ele segura este arquivo enquanto vive.
        let other = (self.leaving || self.full != (which == Which::Login)) && self.player.is_none() && self.helper.is_none();
        if other && since.elapsed() < Duration::from_secs(15) && self.dir.join("EBWebView/lockfile").exists() {
            self.profile = None;
            return self.ctx.request_repaint_after(Duration::from_millis(200));
        }
        if self.retry_at.is_some_and(|t| t > Instant::now()) {
            return;
        }
        self.retry_at = None;
        self.leaving = false;
        self.full = which == Which::Login;
        let page = which == Which::Player && self.by_page();
        match self.create(window, which, page, &url) {
            Ok(v) => {
                self.opening = None;
                if which == Which::Player {
                    self.inbox.lock().unwrap().beats.clear();
                    self.turn = 0;
                    self.judged = 0;
                    if !self.rich() {
                        self.waiting = None
                    }
                    self.expect = Some(Instant::now());
                    self.song.pos = at;
                    self.clip_size = "tiny";
                    self.dressed = (false, 1.);
                    self.faded = 0.;
                    self.open = true;
                    self.glowing = 0;
                    self.sound = None;
                    self.player = Some(v)
                } else {
                    let mut g = self.inbox.lock().unwrap();
                    g.logged = None;
                    g.premium = None;
                    drop(g);
                    self.helper = Some(v)
                }
            }
            // Outro Lume, ou o navegador de antes, ainda usa a mesma pasta.
            Err(_) if since.elapsed() < Duration::from_secs(12) && self.dir.join("EBWebView/lockfile").exists() => {
                self.profile = None;
                self.retry_at = Some(Instant::now() + Duration::from_secs(1));
                self.ctx.request_repaint_after(Duration::from_secs(1))
            }
            Err(e) => {
                self.opening = None;
                self.waiting = None;
                self.signing = false;
                self.stop();
                self.error = e
            }
        }
        #[cfg(feature = "roteiro")]
        eprintln!("abrir {}: {:?}", if which == Which::Player { "player" } else { "conta" }, since.elapsed());
    }
    /// Escolhe onde cada página aparece. Sem lugar, fora da tela.
    pub fn place(&mut self, ctx: &Context, login: Option<Rect>, clip: Option<Rect>) {
        let px = ctx.pixels_per_point();
        let clip = clip.filter(|_| self.clip == Clip::On && !self.player.as_ref().is_some_and(|p| p.page));
        for (v, area) in [(&mut self.helper, login), (&mut self.player, clip)] {
            let Some(v) = v else { continue };
            let a = area.map(|q| ((q.left() * px).round() as i32, (q.top() * px).round() as i32, (q.width() * px).round() as u32, (q.height() * px).round() as u32)).filter(|a| a.2 > 0 && a.3 > 0).unwrap_or(PARKED);
            if v.area != a {
                let _ = v.web.set_bounds(bounds(a));
                v.area = a;
                if a == PARKED {
                    let _ = v.web.focus_parent();
                }
            }
        }
        // O mouse fica com o Lume: por cima do clipe não aparecem os botões do site. No anúncio ele volta para o player.
        let open = self.song.ad;
        if self.open != open
            && let Some(p) = &self.player
        {
            use wry::WebViewExtWindows;
            let mut h = Default::default();
            if unsafe { p.web.controller().ParentWindow(&mut h) }.is_ok() {
                let _ = unsafe { EnableWindow(HWND(h.0), open) };
                self.open = open;
                // Se a pessoa clicou no anúncio, o teclado volta para o Lume.
                if !open && clip.is_some() {
                    let _ = p.web.focus_parent();
                }
            }
        }
        // Fora do clipe a música toca sempre na velocidade normal.
        let dress = if clip.is_some() { (self.captions, self.speed) } else { (false, 1.) };
        if self.player.as_ref().is_some_and(|p| p.ready) && self.dressed != dress {
            // A posição na tela é estimada pela velocidade antiga até aqui.
            self.song.pos = self.pos();
            self.heard = Instant::now();
            self.dressed = dress;
            Self::js(&self.player, &format!("dress({},{})", dress.0, dress.1))
        }
        // A imagem só vem grande enquanto aparece.
        let size = match clip {
            None => "tiny",
            Some(_) if self.quality == 1 => "hd1080",
            Some(_) if self.quality == 2 => "small",
            Some(q) if q.height() * px > 500. => "hd720",
            Some(_) => "large",
        };
        let glow = if clip.is_some() { self.glow } else { 0 };
        if self.player.as_ref().is_some_and(|p| p.ready) && self.glowing != glow {
            self.glowing = glow;
            Self::js(&self.player, &format!("glow({glow})"))
        }
        if self.player.as_ref().is_some_and(|p| p.ready) && self.clip_size != size {
            self.clip_size = size;
            Self::js(&self.player, &format!("size('{size}')"))
        }
    }
    /// Recebe o que chegou da internet e das páginas. Funciona com a janela minimizada.
    pub fn tick(&mut self) {
        let (replies, raw, beats, logged, go) = {
            let mut g = self.inbox.lock().unwrap();
            (std::mem::take(&mut g.replies), std::mem::take(&mut g.raw), std::mem::take(&mut g.beats), g.logged.take(), g.go.take())
        };
        for b in beats {
            self.hear(b)
        }
        for (id, r) in replies {
            self.answer(id, r)
        }
        for (id, v) in raw {
            let r = self.asks.get(&id).map(|a| v.as_ref().map(|v| a.job.read(v)).ok_or(Fail::Refused));
            if let Some(r) = r {
                self.answer(id, r)
            }
        }
        if let (Some(url), Some(h)) = (go, &self.helper) {
            let _ = h.web.load_url(&url);
        }
        if let Some(l) = logged {
            self.entered(l)
        }
        self.late();
        self.blend();
        if !self.queue.is_empty() && self.on {
            self.feed();
            self.ahead()
        }
        if !self.asks.is_empty() || self.expect.is_some() || self.opening.is_some() {
            self.ctx.request_repaint_after(Duration::from_millis(500))
        } else if self.player.is_some() && !self.song.playing || self.helper.is_some() {
            // Acorda para fechar o que ficou sem uso.
            self.ctx.request_repaint_after(Duration::from_secs(5))
        }
    }
    /// A página da conta abriu, com ou sem alguém dentro.
    fn entered(&mut self, logged: bool) {
        let Some(h) = &mut self.helper else { return };
        h.ready = true;
        h.used = Instant::now();
        self.checked = true;
        let premium = self.inbox.lock().unwrap().premium.take();
        let first = std::mem::take(&mut self.unsure);
        if self.signing || first && logged {
            if logged {
                self.signing = false;
                self.account = Account { logged: true, premium, ..Default::default() };
                self.pages.clear();
                for id in OWN {
                    self.reload(&Key::page(id));
                }
                self.save()
            } else if !self.sent {
                self.sent = true;
                Self::js(&self.helper, "login()")
            }
            return;
        }
        if !logged {
            // O Google encerrou o login guardado.
            self.account.logged = false;
            self.save();
            if !first {
                self.notice = Some(mark("Sua conta saiu do YouTube Music. Entre de novo quando quiser."))
            }
            let own: Vec<u64> = self.asks.iter().filter(|a| a.1.own).map(|a| *a.0).collect();
            for id in own {
                // O que também existe para quem está de fora vem de lá.
                match self.asks.remove(&id) {
                    Some(Asked { want: want @ Want::Page(_), job, .. }) => self.ask(want, job, false),
                    Some(a) => {
                        self.asks.insert(id, a);
                        self.answer(id, Err(Fail::Refused))
                    }
                    None => {}
                }
            }
            return;
        }
        if premium.is_some() && premium != self.account.premium {
            self.account.premium = premium;
            self.save()
        }
        let wait: Vec<(u64, Job)> = self.asks.iter().filter(|a| a.1.own).map(|a| (*a.0, a.1.job.clone())).collect();
        for (id, job) in wait {
            self.send(id, &job)
        }
    }
    /// Transição entre uma música e outra. São duas metades: uma some, a outra aparece. O YouTube não deixa tocar
    /// duas ao mesmo tempo, então elas não se misturam como as do PC.
    fn blend(&mut self) {
        if self.expect.is_some() || self.song.secs <= 0. {
            // Ainda não se sabe o tamanho da que está entrando: segue como estava.
            return;
        }
        let more = self.at + 1 < self.queue.len() || self.repeat == Repeat::All || !self.dry;
        let fits = more && !self.last && self.repeat != Repeat::One && self.clip != Clip::On && self.song.secs > self.fade * 2. + 2.;
        let want = if fits { self.fade } else { 0. };
        if want != self.faded && self.player.as_ref().is_some_and(|p| p.ready) {
            self.faded = want;
            Self::js(&self.player, &format!("fade({want})"))
        }
    }
    /// O que passou da hora.
    fn late(&mut self) {
        let old: Vec<u64> = self.asks.iter().filter(|a| a.1.at.elapsed() > PATIENCE * 2).map(|a| *a.0).collect();
        for id in old {
            self.answer(id, Err(Fail::Offline))
        }
        if self.hold.is_some_and(|t| t.elapsed() > Duration::from_secs(4)) && self.song.playing {
            // O clipe demorou: segue só com a música. A próxima tenta de novo.
            self.clip = Clip::Off;
            self.speed = 1.;
            self.load(self.song.video.clone(), 0.)
        }
        if self.expect.is_some_and(|t| t.elapsed() > Duration::from_secs(20)) && !self.song.ad {
            #[cfg(feature = "roteiro")]
            eprintln!("passou da hora: {}", self.describe());
            // Uma página que não respondeu nem uma vez não vai responder: a próxima tentativa abre outra.
            if self.player.as_ref().is_some_and(|p| !p.ready && p.born.elapsed() > Duration::from_secs(15)) {
                self.player = None
            }
            if self.player.as_ref().is_none_or(|p| p.page) && self.by_page() {
                // A página completa não respondeu: segue no player leve e tenta de novo daqui a uma hora.
                self.account.route = Route::Nowhere;
                self.account.judged = unix().saturating_sub(AGAIN - 3600);
                self.save();
                let at = self.waiting.take().map_or(self.song.pos, |w| w.1);
                return self.load(self.loaded.clone(), at);
            }
            self.asleep = true;
            self.waiting = None;
            self.fail(mark("Essa música não começou. Confira a internet ou tente outra."))
        }
    }
    fn hear(&mut self, b: Beat) {
        let Some(p) = &mut self.player else { return };
        if b.ready && !p.ready && p.page && b.premium != Some(true) && !forced() {
            // A página diz que a conta não assina: volta ao player leve antes de tocar qualquer coisa.
            self.account.premium = Some(false);
            self.save();
            let (v, at) = self.waiting.take().unwrap_or((self.loaded.clone(), self.song.pos));
            return if self.song.playing {
                self.load(v, at)
            } else {
                self.player = None;
                self.asleep = true
            };
        }
        if b.ready && !p.ready {
            p.ready = true;
            self.voice();
            if !self.eq.is_empty() {
                self.tune()
            }
            if let Some((v, at)) = self.waiting.take() {
                return self.load(v, at);
            }
            if !self.song.playing {
                Self::js(&self.player, "pause()")
            }
        }
        if b.turn != self.turn || self.over || self.asleep {
            return;
        }
        if b.error > 0 {
            #[cfg(feature = "roteiro")]
            eprintln!("player recusou {}: {}", self.loaded, b.error);
            self.over = true;
            self.failures += 1;
            if self.clip == Clip::On && self.loaded != self.song.video {
                // O clipe não toca fora do site: volta para a música.
                self.clip = Clip::Missing;
                self.notice = Some(mark("Esse clipe só toca no site do YouTube"));
                let v = self.song.video.clone();
                return self.load(v, 0.);
            }
            self.notice = Some(mark("Essa música só toca no site do YouTube"));
            return if self.failures < 4 { self.advance() } else { self.stop() };
        }
        self.song.ad = b.ad;
        self.song.active = b.playing && !b.waiting && !b.ad && !b.ended;
        let blend = b.near && self.faded > 0.;
        if (b.ended || blend) && !b.ad && self.expect.is_none() {
            self.over = true;
            self.song.pos = self.song.secs;
            if std::mem::take(&mut self.last) {
                self.neighbor=0;
                return self.stop();
            }
            if self.neighbor!=0 {return self.stop()}
            return if self.repeat == Repeat::One {
                self.song.pos = 0.;
                self.load(self.loaded.clone(), 0.)
            } else {
                self.soft = self.faded > 0.;
                self.advance()
            };
        }
        if self.expect.is_some() {
            if !(b.playing && (b.pos > 0.05 || b.ad)) {
                return;
            }
            self.expect = None;
            self.began = Instant::now();
            self.failures = 0
        }
        self.heard = Instant::now();
        // Entre uma parte e outra o player para por instantes: isso não é pausa.
        self.song.playing = b.playing || b.waiting && self.song.playing;
        self.song.pos = b.pos;
        self.sound = b.sound.or(self.sound);
        self.high = b.high;
        self.best = b.best;
        self.member = b.member;
        self.lines = b.lines;
        self.has_captions = b.captions;
        #[cfg(feature = "roteiro")]
        if b.eq != self.heard_eq {
            self.heard_eq = b.eq;
            eprintln!("equalizador na página: {} em {} {:.1}s", b.eq, self.song.video, b.pos)
        }
        if b.eq == 2 && !self.deaf {
            self.deaf = true;
            self.notice = Some(mark("O equalizador não funcionou no player do YouTube. As músicas do PC continuam com ele."))
        }
        if b.secs > 0. && !b.ad {
            self.song.secs = b.secs
        }
        if b.playing && !b.ad && b.sound.is_some() {
            self.note(&b);
            if self.pleaded && self.rich() && self.clip != Clip::On && self.loaded == self.song.video && self.judged != self.turn {
                self.judge(&b)
            }
        }
    }
}
fn wipe(dir: &Path) -> bool {
    let _ = std::fs::remove_dir_all(dir);
    !dir.exists()
}
/// Links de fora do YouTube Music abrem no navegador da pessoa.
fn outside(url: &str) {
    #[cfg(feature = "roteiro")]
    eprintln!("fora: {}", url.split('?').next().unwrap_or_default());
    #[cfg(not(feature = "roteiro"))]
    if site(url).is_some() {
        crate::system::open(url)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn places() {
        for u in ["https://music.youtube.com/search?q=a", "https://music.youtube.com"] {
            assert_eq!(place(u), Place::Music, "{u}")
        }
        assert_eq!(place("https://www.youtube.com/embed/abc?autoplay=1"), Place::Embed);
        for u in ["https://accounts.google.com/v3/signin", "https://accounts.google.com.br/accounts/SetSID", "https://accounts.youtube.com/accounts/SetSID", "https://www.youtube.com/signin?action=x"] {
            assert_eq!(place(u), Place::Login, "{u}")
        }
        for u in [
            "http://music.youtube.com/",
            "https://music.youtube.com.falso.org/",
            "https://music.youtube.com@falso.org/",
            "https://accounts.google.falso.org/",
            "https://accounts.google.com:444/",
            "file:///c:/x",
            "javascript:alert(1)",
            "https://www.youtube.com/watch?v=1",
            "https://accounts.google.",
            "https://falso.org/embed/a",
        ] {
            assert_eq!(place(u), Place::Outside, "{u}")
        }
    }
    fn web(n: usize) -> Web {
        let mut w = Web::new(std::env::temp_dir().join("lume-teste-que-nao-existe"), true, Context::default());
        w.queue = Arc::new((0..n).map(|i| Item { video: i.to_string(), title: i.to_string(), ..Default::default() }).collect());
        w
    }
    fn order(w: &Web) -> Vec<&str> {
        w.queue.iter().map(|i| i.video.as_str()).collect()
    }
    #[test]
    fn neighbor_pauses_and_advances_once(){
        let mut w=web(0);
        let item=Item{video:"mock".into(),title:"A".into(),..Default::default()};
        w.neighbor(item.clone(),42);
        assert_eq!(w.queue.len(),1);
        assert!(w.asks.is_empty());
        w.pause();
        assert_eq!(w.neighbor_done,0);
        w.advance();
        assert_eq!(w.neighbor_done,42);
        w.neighbor(item,43);
        w.fail("offline");
        assert_eq!(w.neighbor_done,43);
        assert!(!w.song.playing);
    }
    #[test]
    fn queue_moves() {
        let mut w = web(4);
        w.jump(1);
        w.add(&Item { video: "a".into(), ..Default::default() }, true);
        w.add(&Item { video: "b".into(), ..Default::default() }, false);
        assert_eq!(order(&w), ["0", "1", "a", "2", "3", "b"]);
        w.remove(0);
        assert_eq!((w.at, w.queue[w.at].video.as_str()), (0, "1"));
        w.remove(0); // a que toca fica
        assert_eq!(w.queue.len(), 5);
        w.skip(true);
        assert_eq!(w.song.video, "a");
        w.skip(false);
        assert_eq!(w.song.video, "1");
        w.jump(4);
        w.repeat = Repeat::All;
        w.skip(true);
        assert_eq!(w.song.video, "1");
        w.jump(4);
        w.repeat = Repeat::Off;
        w.skip(true);
        assert!(w.hungry && w.song.video == "b")
    }
    #[test]
    fn shuffle_returns_to_order() {
        let mut w = web(30);
        w.jump(3);
        w.set_shuffle(true);
        assert_eq!((&order(&w)[..4], w.song.video.as_str()), (&["0", "1", "2", "3"][..], "3"));
        assert_ne!(order(&w), order(&web(30)));
        w.jump(10);
        let now = w.song.video.clone();
        let gone = w.queue[20].video.clone();
        w.remove(20);
        w.set_shuffle(false);
        let all = web(30);
        let left: Vec<&str> = order(&all).into_iter().filter(|v| *v != gone).collect();
        assert_eq!((order(&w), w.queue[w.at].video.clone()), (left, now));
    }
    #[test]
    fn best_sound_path() {
        use Route::*;
        assert_eq!(decide(New, 0, false, true), (Light, 0));
        assert_eq!(decide(New, 0, false, false), (Trial, 0));
        assert_eq!(decide(Trial, 1, true, true), (Page, 0));
        assert_eq!(decide(New, 2, false, false), (Trial, 2));
        assert_eq!(decide(Trial, 1, true, false), (New, 2));
        assert_eq!(decide(Trial, 2, true, false), (Nowhere, 0));
        assert_eq!(decide(Page, 3, true, false), (Page, 4));
        assert_eq!(decide(Page, 7, true, false), (New, 0));
        assert_eq!(decide(Nowhere, 0, false, false), (Nowhere, 1));
        // Sem Premium confirmado pelo Google, nada é pedido.
        let mut w = web(1);
        w.account.route = Page;
        for (logged, premium, want) in [(false, Some(true), false), (true, None, false), (true, Some(false), false), (true, Some(true), true)] {
            w.account.logged = logged;
            w.account.premium = premium;
            assert_eq!((w.rich(), w.by_page()), (want, want));
        }
        // Pular no meio da comparação volta ao player leve; repetir a mesma música não.
        w.account.route = Trial;
        w.loaded = "a".into();
        w.load("a".into(), 5.);
        assert!(w.account.route == Trial && w.by_page() && !w.pleaded);
        w.load("b".into(), 0.);
        assert!(w.account.route == New && !w.by_page());
        w.account.route = Page;
        w.clip = Clip::On;
        assert!(w.rich() && !w.by_page());
        w.best_sound = false;
        assert!(!w.rich())
    }
    #[test]
    fn clips_go_on() {
        let mut w = web(5);
        w.jump(0);
        assert!(w.clip == Clip::Off && w.loaded == "0");
        // Ligou o clipe: a próxima já conhecida segue em clipe, a sem clipe mostra a capa e a outra espera a resposta.
        (w.clip, w.watching, w.facing) = (Clip::On, true, true);
        w.clips.extend([("1".to_owned(), Some("c1".to_owned())), ("2".to_owned(), None)]);
        w.speed = 1.5;
        w.skip(true);
        assert!(w.clip == Clip::On && w.loaded == "c1" && w.song.video == "1" && w.speed == 1.5);
        w.jump(2);
        assert!(w.clip == Clip::Missing && w.loaded == "2" && w.speed == 1.);
        w.jump(3);
        assert!(w.holding() && w.over && w.song.playing);
        w.hold = Some(Instant::now() - Duration::from_secs(9));
        w.late();
        assert!(!w.holding() && w.clip == Clip::Off && w.loaded == "3" && !w.over && w.watching);
        // Saiu da tela da música: volta a ser só som.
        w.facing = false;
        w.jump(1);
        assert!(w.clip == Clip::Off && w.loaded == "1" && !w.watching);
        (w.clip, w.watching, w.facing, w.keep) = (Clip::On, true, true, false);
        w.jump(2);
        assert!(w.clip == Clip::Off)
    }
    #[test]
    fn private_pages_go_through_the_account() {
        let mut w = web(0);
        w.account.logged = true;
        // As que já se sabe que são da pessoa vão direto.
        w.sheet(&Key::page("FEmusic_listen_again"));
        assert!(w.asks.len() == 1 && w.asks.values().all(|a| a.own));
        w.asks.clear();
        let key = Key::page("FEmusic_outra");
        let put = |w: &mut Web| {
            w.pages.insert(key.clone(), Entry { status: Status::Loading, asked: Some(Instant::now()), used: Instant::now(), growing: false });
            let Key::Browse(l) = &key else { unreachable!() };
            w.asks.insert(1, Asked { want: Want::Page(key.clone()), job: Job::Browse(l.clone()), own: false, at: Instant::now() });
            w.last_id = 1
        };
        // Erro sem a conta: pergunta mais uma vez, pela conta. Outro erro encerra.
        put(&mut w);
        w.answer(1, Err(Fail::Broken));
        assert!(w.asks.len() == 1 && w.asks[&2].own && matches!(w.pages[&key].status, Status::Loading));
        w.answer(2, Err(Fail::Broken));
        assert!(w.asks.is_empty() && matches!(w.pages[&key].status, Status::Broken));
        // Pausa pedida pelo site e falta de internet não são contornadas.
        for (e, busy) in [(Fail::Busy, true), (Fail::Offline, false)] {
            put(&mut w);
            w.answer(1, Err(e));
            assert!(w.asks.is_empty() && if busy { matches!(w.pages[&key].status, Status::Busy) } else { matches!(w.pages[&key].status, Status::Offline) })
        }
        // Sem conta, não há para quem perguntar.
        w.account.logged = false;
        put(&mut w);
        w.answer(1, Err(Fail::Broken));
        assert!(w.asks.is_empty())
    }
    #[test]
    fn explicit_songs_leave() {
        let mut w = web(6);
        w.jump(1);
        w.rate("3", true);
        assert_eq!(w.queue.len(), 6);
        w.set_clean(true);
        assert_eq!(order(&w), ["0", "1", "2", "4", "5"]);
        w.rate("4", true);
        assert_eq!(order(&w), ["0", "1", "2", "5"]);
        w.rate("1", true);
        assert_eq!(w.song.video, "2");
        w.extend(vec![Item { video: "a".into(), explicit: true, ..Default::default() }, Item { video: "b".into(), ..Default::default() }]);
        assert_eq!(order(&w).last(), Some(&"b"));
        w.last = true;
        assert!(w.fits(&Item { kind: Kind::Album, explicit: true, ..Default::default() }))
    }
    #[test]
    fn beats() {
        let mut w = web(3);
        w.jump(0);
        // Sem player aberto, avisos atrasados não mudam nada.
        w.hear(Beat { ended: true, ..Default::default() });
        assert!(w.at == 0 && w.song.playing && w.loading());
        w.pause();
        assert!(!w.song.playing && w.asleep && w.waiting.is_none());
        w.toggle();
        assert!(w.song.playing && w.waiting.is_some())
    }
}
