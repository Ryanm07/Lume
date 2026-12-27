//! A janela do Lume.
mod editor;
mod extras;
mod front;
mod keys;
mod lists;
mod live;
mod planet;
mod atlas;
mod galaxy;
mod settings;
mod shelf;
mod skin;
mod stage;
mod tube;
use egui::{self, *};
use extras::{Faces, Sleep};
use live::Sync;
use lume::lang::{self, LANGS, mark, tr, trf};
use lume::{
    classify::Group,
    covers::{Ask, Cover, Covers},
    design::{self as d, LIGHT, bold, font, hue, ic, r, title},
    engine::{Cmd, Engine, Now, Repeat, outputs},
    library::{self, Library, Prefs, plain},
    mood::Level,
    remote::{Act, Player, Remote},
    scan::{self, Progress, Track, suggestions},
    system::{self, Keys},
    tags,
    web::{self, Clip, Key as Sheets, Link, Lyrics, Web},
    window::Window,
};
use lume::{
    discord::Discord,
    download::{Downloads, Tools},
    look::{self, Rows, Stage, look},
    theme,
};
use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::Ordering::Relaxed,
        mpsc::{self, Receiver},
    },
    time::{Duration, Instant},
};

#[derive(Clone, Debug, PartialEq)]
enum Page {
    Welcome,
    Home,
    Galaxy,
    Music,
    /// Álbum, artista ou playlist do YouTube Music.
    Sheet(Link),
    Login,
    Songs,
    Albums,
    Album(String, String),
    Artists,
    Artist(String),
    Likes,
    Lists,
    Review,
    Players,
    Settings,
    Queue,
    Now,
}

struct Choice {
    name: String,
    path: PathBuf,
    on: bool,
}
enum ReviewRow {
    Folder(PathBuf, usize),
    File(usize),
}
struct Scan {
    progress: Arc<Progress>,
    rx: Receiver<Option<Vec<Track>>>,
    quiet: bool,
}
struct Toast {
    text: String,
    until: f64,
    undo: Option<Vec<(PathBuf, Option<Group>)>>,
}

/// Artistas filtrados e ordenados, com suas músicas.
type Artists = Arc<Vec<(String, Vec<usize>)>>;
/// Arquivos em dúvida, reunidos por pasta.
type Groups = Arc<Vec<(PathBuf, Vec<usize>)>>;

pub struct App {
    dir: PathBuf,
    prefs: Prefs,
    lib: Library,
    update_notice: Option<String>,
    updates: lume::updates::Updates,
    lists: lists::Lists,
    engine: Engine,
    now: Now,
    web: Web,
    /// A barra está com o YouTube Music.
    tube: bool,
    tube_player: Player,
    /// Filtro da busca e prateleira aberta do YouTube Music.
    filter: &'static str,
    shelf: &'static str,
    /// Seções abertas por inteiro.
    open: HashSet<String>,
    /// Lista que está sendo desenhada: tocar uma música dela põe as outras na fila.
    source: Option<Sheets>,
    typed: (String, Instant),
    asked: String,
    signing: Instant,
    calm: Instant,
    web_played: bool,
    local_played: bool,
    remote: Remote,
    players: Vec<Player>,
    player_art: HashMap<String, (u64, Cover)>,
    covers: Covers,
    keys: Option<Keys>,
    /// Teclas de mídia apertadas, para quem estiver na barra.
    pressed: Receiver<Cmd>,
    page: Page,
    back: Vec<Page>,
    query: String,
    choices: Vec<Choice>,
    scan: Option<Scan>,
    toast: Option<Toast>,
    dirty: bool,
    saved: Instant,
    /// Desde quando o player escolhido não aparece.
    lost: Option<Instant>,
    review_ignored: bool,
    closed: HashSet<PathBuf>,
    devices: Vec<String>,
    lyrics: (Option<PathBuf>, Arc<Vec<(f32, String)>>),
    lyric_line: usize,
    started: u64,
    mini: bool,
    full: Vec2,
    /// Estava maximizada antes de virar mini player.
    was_max: bool,
    old_volume: f32,
    tint: Color32,
    mute: bool,
    live: live::Live,
    planet: planet::Planet,
    atlas: atlas::Atlas,
    galaxy: galaxy::Galaxy,
    skin: skin::Skin,
    edit: editor::Edit,
    /// O clipe cobre quase toda a tela; e o tamanho da janela de antes, se não estava maximizada.
    wide: bool,
    before: Option<Vec2>,
    /// Esc apertado com o teclado no clipe.
    esc: bool,
    /// Trocando de conta: falta apagar a de antes.
    swap: bool,
    /// Lista de músicas já filtrada e ordenada: (versão, ordem, busca) e resultado.
    view: ((u64, u8, String), Arc<Vec<usize>>),
    /// Seção aberta nos Ajustes, atalho esperando teclas e lista completa de pastas.
    section: settings::Section,
    capture: Option<&'static str>,
    /// A pessoa está andando pela tela com Tab.
    tabbed: bool,
    choosing: bool,
    reset: Option<Instant>,
    sleep: Sleep,
    /// O motor já soube que é para parar no fim da música.
    sleep_seen: bool,
    discord: Discord,
    downloads: Downloads,
    tools: Option<Tools>,
    rescan: bool,
    faces: Faces,
    mini_volume: Option<Instant>,
    /// Opções abertas no lugar do mini player.
    mini_menu: bool,
    review_view: ((u64, bool, String), Groups),
    artist_view: ((u64, u8, bool, String), Artists),
}

/// Velocidades do clipe, as mesmas do YouTube, e a largura dos botões dele.
const SPEEDS: [f32; 8] = [0.25, 0.5, 0.75, 1., 1.25, 1.5, 1.75, 2.];
const CLIP_TOOLS: f32 = 258.;

/// Pílulas de escolha, encostadas à direita. Devolve a que foi escolhida.
fn choice(ui: &Ui, right: f32, y: f32, names: &[&str], now: u8) -> Option<u8> {
    let mut x = right;
    let mut out = None;
    for (i, s) in names.iter().enumerate().rev() {
        let pw = d::pill_w(ui, s) - 6.;
        x -= pw;
        if d::pill(ui, r(x, y, pw, 34.), s, now == i as u8) && now != i as u8 {
            out = Some(i as u8)
        }
        x -= 6.
    }
    out
}
fn folder_label(p: &Path) -> String {
    p.file_name().map(|x| x.to_string_lossy().into_owned()).unwrap_or_else(|| format!("Disco {}", p.display().to_string().trim_end_matches('\\')))
}

/// Nome de uma pasta sugerida pelo Lume, no idioma em uso. As outras ficam com o nome que têm.
pub(crate) fn place_name(s: &str) -> String {
    if let Some(d) = s.strip_prefix("Disco ").filter(|d| d.len() < 4) {
        return trf("Disco {}", &[&d]);
    }
    match s.split_once(" (") {
        _ if s == "Músicas" => tr("Músicas|pasta").to_owned(),
        Some((a, b)) => format!("{} ({b}", tr(a)),
        None => tr(s).to_owned(),
    }
}
impl App {
    pub fn new(ctx: &Context, dir: PathBuf, mute: bool, open: Vec<PathBuf>) -> Self {
        let ctx = ctx.clone();
        let mut prefs: Prefs = library::prefs(&dir.join("preferencias.json"));
        if prefs.lang.is_empty() && prefs.welcomed {
            // Quem já usava o Lume antes dos idiomas continua em português até escolher.
            prefs.lang = "pt-BR".into()
        }
        lang::set(&prefs.lang);
        look::wear(&prefs.look);
        d::shape(&prefs.look);
        theme::wear(prefs.look.hue(None));
        d::setup(&ctx);
        let tracks: Vec<Track> = library::load(&dir.join("biblioteca.json")).unwrap_or_default();
        let lib = Library::new(tracks, &prefs);
        let wake = ctx.clone();
        let engine = Engine::new(mute, dir.join("volume.json"), move || wake.request_repaint());
        let live = live::Live::new(engine.loud.clone());
        let (key_tx, pressed) = mpsc::channel();
        let keys = if mute {
            None
        } else {
            let c = ctx.clone();
            Keys::new(key_tx, move || c.request_repaint()).ok()
        };
        let covers = Covers::new(dir.join("capas"), ctx.clone());
        let mut choices: Vec<Choice> = suggestions().into_iter().map(|(name, path, on)| Choice { on: if prefs.welcomed { prefs.folders.contains(&path) } else { on }, name, path }).collect();
        for p in &prefs.folders {
            if !choices.iter().any(|c| c.path == *p) {
                choices.push(Choice { name: folder_label(p), path: p.clone(), on: true })
            }
        }
        let mut app = Self {
            view: Default::default(),
            skin: Default::default(),
            edit: Default::default(),
            section: Default::default(),
            capture: None,
            tabbed: false,
            choosing: false,
            reset: None,
            sleep: Sleep::Off,
            sleep_seen: false,
            discord: Discord::default(),
            downloads: Downloads::new(dir.join("baixar")),
            tools: None,
            rescan: false,
            faces: Faces::new(dir.join("artistas.json")),
            mini_volume: None,
            mini_menu: false,
            review_view: Default::default(),
            artist_view: Default::default(),
            wide: false,
            before: None,
            esc: false,
            swap: false,
            web: Web::new(dir.join("youtube"), mute, ctx.clone()),
            tube: false,
            tube_player: Player::default(),
            filter: "",
            shelf: web::EXPLORE,
            open: HashSet::new(),
            typed: (String::new(), Instant::now()),
            asked: String::new(),
            signing: Instant::now(),
            calm: Instant::now(),
            web_played: false,
            local_played: false,
            page: if prefs.welcomed { Page::Home } else { Page::Welcome },
            choices,
            remote: Remote::new(ctx.clone()),
            now: Now::default(),
            players: vec![],
            player_art: HashMap::new(),
            back: vec![],
            query: String::new(),
            scan: None,
            toast: None,
            dirty: false,
            saved: Instant::now(),
            lost: None,
            review_ignored: false,
            closed: HashSet::new(),
            devices: vec![],
            lyrics: Default::default(),
            lyric_line: usize::MAX,
            started: 0,
            mini: false,
            full: vec2(1180., 780.),
            was_max: false,
            old_volume: 0.7,
            tint: hue().ember,
            update_notice: None,
            updates: lume::updates::Updates::new(&dir),
            lists: lists::Lists::new(&dir),
            galaxy: Default::default(),
            atlas: atlas::Atlas::new(&dir),
            dir,
            prefs,
            lib,
            engine,
            covers,
            keys,
            pressed,
            source: None,
            mute,
            live,
            planet: Default::default(),
        };
        app.apply();
        if app.prefs.startup && !system::startup(true, mute) {
            app.say(&ctx, tr("Não foi possível atualizar o início com o Windows"))
        }
        if app.prefs.welcomed && !app.prefs.folders.is_empty() {
            app.start_scan(&ctx, true)
        }
        let files: Vec<PathBuf> = open.into_iter().filter(|p| tags::EXT.contains(&tags::ext(p).as_str())).collect();
        if !files.is_empty() {
            app.engine.send(Cmd::Play(files, 0))
        }
        app
    }

    #[cfg(feature = "roteiro")]
    pub fn web(&mut self) -> &mut Web {
        &mut self.web
    }
    /// Abre uma página pelo nome, para os testes não dependerem do lugar do menu.
    #[cfg(feature = "roteiro")]
    pub fn show(&mut self, name: &str) {
        let p = match name {
            "inicio" => Page::Home,
            "galaxia" => Page::Galaxy,
            "musicas" => Page::Songs,
            "albuns" => Page::Albums,
            "album" => Page::Album(self.lib.albums[0].name.clone(), self.lib.albums[0].artist.clone()),
            "artistas" => Page::Artists,
            "artista" => Page::Artist(plain(&self.lib.artists[0].0)),
            "curtidas" => Page::Likes,
            "playlists" => Page::Lists,
            "talvez" => Page::Review,
            "youtube" => Page::Music,
            "fila" => Page::Queue,
            "players" => Page::Players,
            "agora" => Page::Now,
            n => {
                if let Ok(n) = n.trim_start_matches("ajustes").parse() {
                    self.nth_section(n)
                }
                Page::Settings
            }
        };
        self.query.clear();
        self.go(p)
    }
    /// Toca a primeira música com esse trecho no nome.
    #[cfg(feature = "roteiro")]
    pub fn start(&mut self, s: &str) {
        let ids = self.lib.songs.clone();
        let at = ids.iter().position(|i| self.lib.all[*i].meta.title.contains(s)).expect("música");
        let ids = self.lib.album_of(ids[at]).map_or(ids.clone(), |n| self.lib.albums[n].tracks.clone());
        let at = ids.iter().position(|i| self.lib.all[*i].meta.title.contains(s)).unwrap();
        self.play(&ids, at)
    }
    /// Troca o visual nos testes: o nome de um tema ou campos soltos em JSON.
    #[cfg(feature = "roteiro")]
    pub fn dress(&mut self, s: &str) {
        if let Some(l) = look::ready().iter().find(|l| l.name == s) {
            self.prefs.look = l.clone()
        } else if let Ok(serde_json::Value::Object(m)) = serde_json::from_str(s) {
            let mut v = serde_json::to_value(&self.prefs.look).unwrap();
            for (k, x) in m {
                v[k] = x
            }
            self.prefs.look = serde_json::from_value(v).expect("visual")
        } else {
            panic!("tema desconhecido: {s}")
        }
    }
    #[cfg(feature = "roteiro")]
    pub fn test_timer(&mut self, ctx: &Context, secs: f32) {
        self.set_sleep(ctx, Sleep::At(Instant::now() + Duration::from_secs_f32(secs)))
    }
    #[cfg(feature = "roteiro")]
    pub fn heard(&self) -> f32 {
        self.engine.now().pos
    }
    #[cfg(feature = "roteiro")]
    pub fn film(&self, from: f32) {
        self.engine.film(from)
    }
    #[cfg(feature = "roteiro")]
    pub fn ready_world(&self) -> bool { self.planet.ready() }
    #[cfg(feature="roteiro")]
    pub fn still_world(&mut self) -> bool {
        self.planet.still = true;
        self.planet.ready()
    }
    #[cfg(feature="roteiro")]
    pub fn test_world(&mut self, phase: u8, clean: bool, low: bool) {
        self.planet.on = true;
        self.planet.phase = Some(phase);
        self.planet.clean = clean;
        self.planet.low = low;
        self.show("agora")
    }
    #[cfg(feature="roteiro")]
    pub fn describe(&self) -> String {
        let n = self.engine.now();
        format!(
            "pagina={:?} musicas={} talvez={} ignoradas={} albuns={} tocando={} pos={:.1}/{:.1} faixa={:?} indice={} fila={} iniciadas={} players={} busca={}",
            self.page,
            self.lib.songs.len(),
            self.lib.maybe.len(),
            self.lib.ignored.len(),
            self.lib.albums.len(),
            n.playing,
            n.pos,
            n.secs,
            n.path.as_deref().map(tags::stem),
            n.index,
            n.queue.len(),
            n.started,
            self.players.len(),
            self.scan.is_some()
        ) + &format!(
            " tube={} web={:?} [{}] login={:?} fila_web={}/{} barra={:?} filtro={:?} volume={} efeitos={:?} batida={:.2} luz={:.2} som={:?} linhas={} teto={} membro={:?} grande={} legenda={}/{} vel={}",
            self.tube,
            self.web.song,
            self.web.describe(),
            self.web.login_host(),
            self.web.at,
            self.web.queue.len(),
            self.external().map(|p| (&p.label, &p.title, p.playing, p.pos, p.secs, p.can)),
            self.filter,
            self.prefs.volume,
            self.level(),
            self.live.pulse.now,
            self.live.lit,
            self.web.quality_now(),
            self.web.lines,
            self.web.best,
            self.web.member,
            self.wide,
            self.web.captions,
            self.web.has_captions,
            self.web.speed
        ) + &format!(" ganho={} giro={:.3} misturando={} timer={:?} discord={:?} volume_web={}", n.track_gain, self.skin.angle / std::f32::consts::TAU, n.mixing, self.sleep, self.discord.state(), self.web.heard())
    }

    // ---- ações

    fn say(&mut self, ctx: &Context, text: impl Into<String>) {
        self.toast = Some(Toast { text: text.into(), until: ctx.input(|i| i.time) + 4., undo: None })
    }
    fn go(&mut self, p: Page) {
        if p != self.page {
            let old = std::mem::replace(&mut self.page, p);
            if old != Page::Welcome {
                self.back.push(old);
                if self.back.len() > 40 {
                    self.back.remove(0);
                }
            }
            if self.page == Page::Settings {
                self.devices = outputs();
                self.capture = None;
                self.look_tools()
            }
            self.lyric_line = usize::MAX
        }
    }
    fn go_back(&mut self) {
        self.page = self.back.pop().unwrap_or(Page::Home)
    }
    fn start_scan(&mut self, ctx: &Context, quiet: bool) {
        if self.scan.is_some() {
            return;
        }
        let progress = Arc::new(Progress::default());
        let (tx, rx) = mpsc::channel();
        let (folders, old, p, c) = (self.prefs.folders.clone(), self.lib.all.clone(), progress.clone(), ctx.clone());
        std::thread::spawn(move || {
            let _ = tx.send(scan::scan(&folders, &old, &p));
            c.request_repaint()
        });
        self.scan = Some(Scan { progress, rx, quiet })
    }
    fn paths(&self, ids: &[usize]) -> Vec<PathBuf> {
        ids.iter().map(|i| self.lib.all[*i].meta.path.clone()).collect()
    }
    fn play(&mut self, ids: &[usize], at: usize) {
        if !ids.is_empty() {
            self.leave_remote(true);
            self.engine.send(Cmd::Play(self.paths(ids), at))
        }
    }
    /// Volta a barra para o Lume. Com `pause`, o outro player para, para não tocarem juntos.
    fn leave_remote(&mut self, pause: bool) {
        self.galaxy.cancel_route();
        if std::mem::take(&mut self.tube) && pause {
            self.web.pause()
        }
        if let Some(id) = self.remote.chosen.take()
            && pause
        {
            self.remote.act(&id, Act::Pause)
        }
    }
    fn decide(&mut self, ctx: &Context, ids: &[usize], g: Group) {
        let mut undo = vec![];
        for i in ids {
            let p = self.lib.all[*i].meta.path.clone();
            undo.push((p.clone(), self.prefs.decided.insert(p, g)))
        }
        self.lib.index(&self.prefs);
        self.dirty = true;
        let n = d::plural(ids.len(), tr("arquivo"), tr("arquivos"));
        self.say(ctx, if g == Group::Music { trf("{} na biblioteca", &[&n]) } else { trf("{} fora da biblioteca", &[&n]) });
        if let Some(t) = &mut self.toast {
            t.undo = Some(undo);
            t.until += 3.
        }
    }
    fn like(&mut self, p: &Path) {
        if !self.prefs.likes.remove(p) {
            self.prefs.likes.insert(p.to_path_buf());
        }
        self.dirty = true
    }
    /// A barra está com uma música do PC, ou com nada.
    fn local(&self) -> bool {
        !self.tube && self.remote.chosen.is_none()
    }
    fn external(&self) -> Option<&Player> {
        if self.tube {
            return Some(&self.tube_player);
        }
        let id = self.remote.chosen.as_ref()?;
        self.players.iter().find(|p| p.id == *id)
    }
    /// Comando para quem está na barra, quando não é o próprio Lume.
    fn act(&mut self, a: Act) {
        if self.tube {
            match a {
                Act::Toggle => self.web.toggle(),
                Act::Pause => self.web.pause(),
                Act::Next => self.web.skip(true),
                Act::Prev => self.web.skip(false),
                Act::Seek(t) => self.web.seek(t),
            }
        } else if let Some(id) = &self.remote.chosen {
            self.remote.act(id, a)
        }
    }
    fn toggle(&mut self) {
        if !self.local() {
            self.act(Act::Toggle)
        } else if self.now.path.is_some() {
            self.engine.send(Cmd::Toggle)
        } else {
            let ids = self.lib.songs.clone();
            self.play(&ids, 0)
        }
    }
    fn skip(&mut self, next: bool) {
        if self.galaxy.in_queue() { return self.skip_neighbor(next); }
        if self.local() { self.engine.send(if next { Cmd::Next } else { Cmd::Prev }) } else { self.act(if next { Act::Next } else { Act::Prev }) }
    }
    fn ask(t: &Track) -> Ask {
        let m = &t.meta;
        Ask { path: m.path.clone(), modified: m.modified, artist: if m.album_artist.is_empty() { m.artist.clone() } else { m.album_artist.clone() }, album: m.album.clone(), title: m.title.clone(), url: String::new() }
    }
    fn cover(&mut self, i: usize, big: bool) -> Option<Cover> {
        self.covers.get(&Self::ask(&self.lib.all[i]), big)
    }
    /// Título, artista e capa do que está na barra.
    fn current(&mut self, big: bool) -> (String, String, Option<Cover>, String) {
        if self.tube {
            let s = self.web.song.clone();
            let art = self.covers.url(&s.thumb, big).or_else(|| self.covers.url(&s.thumb, false));
            let own = if s.title.is_empty() { "YouTube Music".to_owned() } else { s.title.clone() };
            return (own.clone(), if s.artist.is_empty() { "YouTube Music".into() } else { s.artist }, art, own);
        }
        if let Some(p) = self.external() {
            let sub = if p.artist.is_empty() { p.label.clone() } else { p.artist.clone() };
            let art = self.player_art.get(&p.id).map(|x| x.1.clone());
            return (p.title.clone(), sub, art, p.label.clone());
        }
        let Some(p) = self.now.path.clone() else { return Default::default() };
        if let Some(i) = self.lib.by_path.get(&p).copied() {
            let m = &self.lib.all[i].meta;
            let (t, a) = (m.title.clone(), if m.artist.is_empty() { tags::folder_name(&p) } else { m.artist.clone() });
            let own = if m.album.is_empty() { t.clone() } else { m.album.clone() };
            // A miniatura segura o lugar enquanto a capa grande carrega.
            let c = self.cover(i, big).or_else(|| self.cover(i, false));
            (t, a, c, own)
        } else {
            let name = tags::nice(&tags::stem(&p));
            (name.clone(), tags::folder_name(&p), self.covers.get(&Ask { path: p, ..Default::default() }, big), name)
        }
    }
    /// O clipe cobre quase toda a tela, ou volta ao tamanho de antes junto com a janela.
    fn set_wide(&mut self, ctx: &Context, on: bool) {
        self.wide = on;
        if on {
            self.before = ctx.input(|i| i.viewport().maximized != Some(true)).then(|| ctx.content_rect().size());
            if self.before.is_some() {
                ctx.send_viewport_cmd(ViewportCommand::Maximized(true))
            }
        } else if self.before.take().is_some() {
            ctx.send_viewport_cmd(ViewportCommand::Maximized(false))
        }
    }
    fn save(&mut self) {
        let _ = library::store(&self.dir.join("preferencias.json"), &self.prefs);
        self.faces.save();
        self.dirty = false
    }

    // ---- telas

    fn header(&mut self, ui: &mut Ui, x: f32, w: f32, name: &str, sub: &str) {
        d::text(ui, x, 48., w - 300., name, title(29.), hue().text);
        if !sub.is_empty() {
            d::text(ui, x, 78., w - 300., sub, font(14.), hue().sub);
        }
    }
    fn search(&mut self, ui: &mut Ui, right: f32) {
        self.search_box(ui, r(right - 280., 30., 280., 38.), tr("Buscar na biblioteca"));
    }
    /// Devolve se a pessoa confirmou com Enter.
    fn search_box(&mut self, ui: &mut Ui, q: Rect, hint: &str) -> bool {
        d::fill(ui, q, (q.height() / 2.) as u8, hue().well());
        d::icon(ui, pos2(q.left() + 21., q.center().y), ic::SEARCH, 14., hue().sub);
        let id = Id::unique("busca");
        let a = ui.put(
            r(q.left() + 40., q.center().y - 11., q.width() - 76., 22.),
            TextEdit::singleline(&mut self.query).id(id).frame(Frame::NONE).margin(Margin::ZERO).hint_text(RichText::new(hint).color(hue().sub)).font(font(14.)).char_limit(120).desired_width(q.width() - 76.),
        );
        if a.has_focus() {
            d::edge(ui, q, (q.height() / 2.) as u8, Stroke::new(1.5, hue().ember));
        }
        if !self.query.is_empty() && d::tool(ui, pos2(q.right() - 19., q.center().y), ic::CLOSE, tr("Limpar busca"), false, true) {
            self.query.clear()
        }
        a.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) && !self.query.trim().is_empty()
    }
    fn sorted_songs(&mut self) -> Arc<Vec<usize>> {
        let key = (self.lib.version, self.prefs.sort, self.query.clone());
        if self.view.0 != key {
            let words: Vec<String> = plain(&self.query).split_whitespace().map(str::to_owned).collect();
            let base = if self.prefs.sort == 2 { &self.lib.newest } else { &self.lib.songs };
            let mut ids: Vec<usize> = base.iter().copied().filter(|i| self.lib.matches(*i, &words)).collect();
            if self.prefs.sort == 1 {
                ids.sort_by_cached_key(|i| plain(&self.lib.all[*i].meta.title))
            }
            self.view = (key, Arc::new(ids))
        }
        self.view.1.clone()
    }

    /// Linha de música. Clique toca; o botão direito abre as opções.
    fn row(&mut self, ui: &mut Ui, q: Rect, ids: &[usize], n: usize, numbered: bool) {
        let i = ids[n];
        let t = self.lib.all[i].clone();
        let m = &t.meta;
        let playing = self.now.path.as_ref() == Some(&m.path) && self.local();
        let liked = self.prefs.likes.contains(&m.path);
        let a = ui.interact(q, ui.scope_id().with(("faixa", n, i)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        a.widget_info(|| WidgetInfo::labeled(Role::Button, true, trf("Tocar {}, {}", &[&m.title, &m.artist])));
        let heart = pos2(q.right() - 82., q.center().y);
        let over = a.hovered() || a.has_focus() || a.context_menu_opened() || ui.rect_contains_pointer(q);
        let k = ui.ctx().animate_bool_with_time(a.id, over, 0.1);
        if a.has_focus() {
            d::edge(ui, q.shrink(1.), 9, Stroke::new(1.5, hue().ember));
        }
        if look().rows != Rows::Cozy {
            let tight = look().rows == Rows::Tight;
            let art = if tight { None } else { self.cover(i, false).map(|c| (c.tex.id(), c.tex.size_vec2())) };
            let number = if numbered && m.track > 0 { m.track as usize } else { n + 1 };
            let who = if m.artist.is_empty() { tags::folder_name(&m.path) } else { m.artist.clone() };
            shelf::slip(
                ui,
                q,
                &shelf::Slip {
                    number,
                    art,
                    own: if m.album.is_empty() { &m.title } else { &m.album },
                    name: &m.title,
                    sub: &who,
                    album: if numbered { "" } else { &m.album },
                    secs: m.secs,
                    on: playing,
                    live: self.now.playing,
                    over,
                    k,
                    off: false,
                    keep: if tight || over || liked { 106. } else { 60. },
                },
            )
        } else {
            d::fill(ui, q.shrink2(vec2(0., 1.)), 9, hue().veil(if playing { 17. } else { 12. * k }));
            let art = r(q.left() + 8., q.center().y - 21., 42., 42.);
            if numbered {
                if !over && !playing {
                    let s = if m.track > 0 { m.track.to_string() } else { (n + 1).to_string() };
                    d::centered(ui, art.center().x, q.center().y, 40., &s, font(14.), hue().sub)
                }
            } else {
                let c = self.cover(i, false);
                d::art(ui, art, c.map(|c| (c.tex.id(), c.tex.size_vec2())), 6, if m.album.is_empty() { &m.title } else { &m.album })
            }
            if over || playing {
                if !numbered {
                    d::fill(ui, art, 6, Color32::from_black_alpha(140))
                }
                if playing && !over {
                    d::bars(ui, art.center(), ui.input(|i| i.time), self.now.playing, if numbered { hue().ember } else { hue().spark })
                } else {
                    d::icon(ui, art.center(), if playing && self.now.playing { ic::PAUSE } else { ic::PLAY }, 15., if numbered { hue().text } else { LIGHT })
                }
            }
            let x = q.left() + 64.;
            let album_w = if q.width() > 760. && !numbered { q.width() * 0.3 } else { 0. };
            let tw = q.width() - 64. - album_w - 130.;
            d::text(ui, x, q.center().y - 9.5, tw, &m.title, bold(14.5), if playing { hue().ember } else { hue().text });
            let sub = if m.artist.is_empty() { tags::folder_name(&m.path) } else { m.artist.clone() };
            d::text(ui, x, q.center().y + 10.5, tw, &sub, font(13.), hue().sub);
            if album_w > 0. {
                d::text(ui, x + tw + 14., q.center().y, album_w - 30., &m.album, font(13.), hue().sub);
            }
            d::text(ui, q.right() - 56., q.center().y, 50., &d::time(m.secs), font(13.), hue().sub);
        }
        if (over || liked) && d::tool(ui, heart, if liked { ic::HEART_ON } else { ic::HEART }, if liked { tr("Descurtir") } else { tr("Curtir") }, false, true) {
            self.like(&m.path)
        }
        if a.clicked() {
            if playing { self.toggle() } else { self.play(ids, n) }
        }
        a.context_menu(|ui| {
            ui.set_min_width(210.);
            if !matches!(self.page, Page::Album(..) | Page::Albums) {
                self.add_menu(ui, &m.path)
            }
            if ui.button(tr("Tocar a seguir")).clicked() {
                self.engine.send(Cmd::Enqueue(m.path.clone(), true));
                self.say(ui.ctx(), tr("Vai tocar a seguir"))
            }
            if ui.button(tr("Colocar no fim da fila")).clicked() {
                self.engine.send(Cmd::Enqueue(m.path.clone(), false));
                self.say(ui.ctx(), tr("Adicionada à fila"))
            }
            if ui.button(if liked { tr("Descurtir") } else { tr("Curtir") }).clicked() {
                self.like(&m.path)
            }
            ui.separator();
            if !m.artist.is_empty() && ui.button(tr("Ir para o artista")).clicked() {
                self.go(Page::Artist(plain(library::main_artist(&m.artist))))
            }
            if ui.button(tr("Mostrar na pasta")).clicked() {
                system::show_in_folder(&m.path)
            }
            if ui.button(tr("Não é música")).clicked() {
                self.decide(ui.ctx(), &[i], Group::Ignored)
            }
        });
    }

    fn list(&mut self, ui: &mut Ui, q: Rect, ids: &[usize], numbered: bool, salt: &str) {
        ui.scope_builder(UiBuilder::new().max_rect(q), |ui| {
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            let (h, cols) = (shelf::row_h(), shelf::columns(q.width()));
            ScrollArea::vertical().id_salt(salt).auto_shrink([false, false]).show_rows(ui, h, ids.len().div_ceil(cols), |ui, range| {
                for line in range {
                    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width() - 14., h), Sense::hover());
                    let cw = rect.width() / cols as f32;
                    for c in 0..cols {
                        let n = line * cols + c;
                        if n < ids.len() && ids[n] < self.lib.all.len() {
                            self.row(ui, r(rect.left() + c as f32 * cw, rect.top(), cw, h), ids, n, numbered)
                        }
                    }
                }
            });
        });
    }
    fn empty(&mut self, ui: &mut Ui, q: Rect, head: &str, body: &str, button: Option<&str>) -> bool {
        let c = q.center() - vec2(0., 40.);
        d::mark(ui, c - vec2(26., 54.), 52., hue().tinted(0.33));
        d::centered(ui, c.x, c.y, q.width(), head, title(20.), hue().text);
        let g = ui.painter().layout(body.to_owned(), font(14.), hue().sub, 430.);
        let size = g.size();
        ui.painter().galley(pos2(c.x - size.x / 2., c.y + 22.), g, hue().sub);
        button.is_some_and(|b| {
            let w = d::pill_w(ui, b);
            d::pill(ui, r(c.x - w / 2., c.y + 40. + size.y, w, 38.), b, true)
        })
    }
    /// Botões grandes de tocar e embaralhar uma lista.
    fn play_all(&mut self, ui: &Ui, x: f32, y: f32, ids: &[usize]) {
        if d::pill(ui, r(x, y, 104., 38.), tr("Tocar"), true) {
            if self.prefs.shuffle {
                self.prefs.shuffle = false;
                self.engine.send(Cmd::Shuffle(false))
            }
            self.play(ids, 0)
        }
        if d::pill(ui, r(x + 114., y, 128., 38.), tr("Embaralhar"), false) && !ids.is_empty() {
            self.prefs.shuffle = true;
            self.dirty = true;
            self.engine.send(Cmd::Shuffle(true));
            let k = (ui.input(|i| i.time) * 1000.) as usize % ids.len();
            self.play(ids, k)
        }
    }

    fn songs(&mut self, ui: &mut Ui, x: f32, w: f32, b: f32) {
        let ids = self.sorted_songs();
        self.header(ui, x, w, tr("Músicas"), &d::plural(ids.len(), tr("música"), tr("músicas")));
        self.search(ui, x + w);
        if self.lib.songs.is_empty() {
            return self.no_music(ui, r(x, 100., w, b - 100.));
        }
        self.play_all(ui, x, 104., &ids);
        let mut right = x + w;
        for (k, s) in [(2, tr("Mais novas")), (1, tr("Título")), (0, tr("Artista"))] {
            let pw = d::pill_w(ui, s);
            right -= pw;
            if d::pill(ui, r(right, 106., pw, 34.), s, false) {
                self.prefs.sort = k;
                self.dirty = true
            }
            if self.prefs.sort == k {
                d::edge(ui, r(right, 106., pw, 34.), 17, Stroke::new(1.5, hue().ember));
            }
            right -= 8.
        }
        if ids.is_empty() {
            self.empty(ui, r(x, 150., w, b - 150.), tr("Nada com esse nome"), tr("Tente parte do título, do artista ou do álbum."), None);
            return;
        }
        self.list(ui, r(x - 8., 158., w + 16., b - 158.), &ids, false, &format!("musicas{}", self.prefs.sort))
    }
    fn no_music(&mut self, ui: &mut Ui, q: Rect) {
        if self.scan.is_some() {
            self.empty(ui, q, tr("Procurando suas músicas"), tr("Elas aparecem aqui assim que a busca terminar."), None);
        } else if self.empty(ui, q, tr("Nenhuma música por aqui"), tr("Escolha as pastas onde o Lume pode procurar. Os arquivos continuam onde estão."), Some(tr("Escolher pastas"))) {
            self.choosing = true;
            self.open_settings(settings::Section::Content)
        }
    }

    /// Cartão de álbum. Devolve se foi aberto.
    fn album_card(&mut self, ui: &mut Ui, q: Rect, n: usize) {
        let al = self.lib.albums[n].clone();
        let side = q.width() - 20.;
        let a = d::hit(ui, q, &trf("Abrir álbum {}", &[&al.name]), n);
        let k = d::hover(ui, &a);
        d::fill(ui, q, 14, hue().veil(14. * k));
        let art = r(q.left() + 10., q.top() + 10., side, side);
        d::shadow(ui, art, 10, 5, 16, hue().shade(90));
        let c = self.cover(al.tracks[0], false);
        d::art(ui, art, c.map(|c| (c.tex.id(), c.tex.size_vec2())), 10, &al.name);
        d::text(ui, art.left(), art.bottom() + 19., side, &al.name, bold(14.5), hue().text);
        d::text(ui, art.left(), art.bottom() + 39., side, &al.artist, font(13.), hue().sub);
        let p = art.right_bottom() - vec2(28., 28.);
        if (k > 0.05 || ui.rect_contains_pointer(q)) && d::play_button(ui, p, 20., false, true) {
            self.play(&al.tracks, 0)
        } else if a.clicked() {
            self.query.clear();
            self.go(Page::Album(al.name, al.artist))
        }
    }
    fn albums(&mut self, ui: &mut Ui, x: f32, w: f32, b: f32) {
        let words = plain(&self.query);
        let ids: Vec<usize> = (0..self.lib.albums.len()).filter(|i| plain(&format!("{} {}", self.lib.albums[*i].name, self.lib.albums[*i].artist)).contains(&words)).collect();
        self.header(ui, x, w, tr("Álbuns"), &d::plural(ids.len(), tr("álbum"), tr("álbuns")));
        self.search(ui, x + w);
        if ids.is_empty() {
            let head = if self.query.is_empty() { tr("Nenhum álbum ainda") } else { tr("Nada com esse nome") };
            self.empty(ui, r(x, 100., w, b - 100.), head, tr("Os álbuns vêm das informações gravadas nas próprias músicas."), None);
            return;
        }
        ui.scope_builder(UiBuilder::new().max_rect(r(x - 10., 104., w + 20., b - 104.)), |ui| {
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            let cols = ((w + 6.) / 176.).floor().max(3.);
            let cw = (w + 6.) / cols;
            let rows = ids.len().div_ceil(cols as usize);
            ScrollArea::vertical().id_salt("albuns").auto_shrink([false, false]).show_rows(ui, cw + 58., rows, |ui, range| {
                for row in range {
                    let (q, _) = ui.allocate_exact_size(vec2(w + 6., cw + 58.), Sense::hover());
                    for c in 0..cols as usize {
                        if let Some(n) = ids.get(row * cols as usize + c) {
                            self.album_card(ui, r(q.left() + c as f32 * cw, q.top(), cw - 4., cw + 52.), *n)
                        }
                    }
                }
            });
        });
    }
    fn album(&mut self, ui: &mut Ui, x: f32, w: f32, b: f32, name: &str, artist: &str) {
        let Some(al) = self.lib.albums.iter().find(|a| a.name == name && a.artist == artist).cloned() else { return self.go_back() };
        let c = self.cover(al.tracks[0], true).or_else(|| self.cover(al.tracks[0], false));
        if let Some(c) = &c {
            d::glow(ui, self.across(440.), c.tint, 0.5)
        }
        if d::tool(ui, pos2(x + 8., 36.), ic::BACK, tr("Voltar"), false, true) {
            self.go_back()
        }
        let art = r(x, 66., 190., 190.);
        d::shadow(ui, art, 12, 10, 34, hue().shade(130));
        d::art(ui, art, c.map(|c| (c.tex.id(), c.tex.size_vec2())), 12, &al.name);
        let tx = art.right() + 28.;
        let tw = x + w - tx;
        d::text(ui, tx, 118., tw, &al.name, title(if al.name.chars().count() > 30 { 25. } else { 32. }), hue().text);
        d::text(ui, tx, 152., tw, &al.artist, bold(15.5), hue().text);
        let secs: f32 = al.tracks.iter().map(|i| self.lib.all[*i].meta.secs).sum();
        let year = if al.year > 0 { format!("{}  ·  ", al.year) } else { String::new() };
        d::text(ui, tx, 177., tw, &trf("{}{}  ·  {} min", &[&year, &(d::plural(al.tracks.len(), tr("música"), tr("músicas"))), &((secs / 60.).round())]), font(13.5), hue().sub);
        self.play_all(ui, tx, 214., &al.tracks);
        self.list(ui, r(x - 8., 280., w + 16., b - 280.), &al.tracks, true, &al.name)
    }
    fn sorted_artists(&mut self) -> Artists {
        let key = (self.lib.version, self.prefs.artist_sort, self.prefs.artist_albums, plain(self.query.trim()));
        if self.artist_view.0 != key {
            let mut l: Vec<_> = self.lib.artists.iter().filter(|a| plain(&a.0).contains(&key.3) && (!key.2 || a.1.iter().any(|i| self.lib.album_of(*i).is_some()))).cloned().collect();
            match key.1 {
                1 => l.sort_by_key(|a| std::cmp::Reverse(a.1.len())),
                2 => l.sort_by_key(|a| std::cmp::Reverse(a.1.iter().map(|i| self.lib.all[*i].meta.modified).max())),
                _ => {}
            }
            self.artist_view = (key, Arc::new(l))
        }
        self.artist_view.1.clone()
    }
    fn likes(&mut self, ui: &mut Ui, x: f32, w: f32, b: f32) {
        let ids: Vec<usize> = self.lib.songs.iter().copied().filter(|i| self.prefs.likes.contains(&self.lib.all[*i].meta.path)).collect();
        self.header(ui, x, w, tr("Curtidas"), &d::plural(ids.len(), tr("música"), tr("músicas")));
        if ids.is_empty() {
            self.empty(ui, r(x, 100., w, b - 100.), tr("Nada curtido ainda"), tr("Passe o mouse em uma música e clique no coração."), None);
            return;
        }
        self.play_all(ui, x, 104., &ids);
        self.list(ui, r(x - 8., 158., w + 16., b - 158.), &ids, false, "curtidas")
    }

    fn review(&mut self, ui: &mut Ui, x: f32, w: f32, b: f32) {
        self.header(ui, x, w, tr("Talvez sejam músicas"), tr("Escolha pasta por pasta. Nenhum arquivo é apagado ou movido."));
        self.search_box(ui, r(x + w - 280., 30., 280., 38.), tr("Buscar arquivo ou pasta"));
        let filtered = !self.query.trim().is_empty();
        for (k, (s, on)) in [(trf("Em dúvida ({})", &[&(self.lib.maybe.len())]), !self.review_ignored), (trf("Ignorados ({})", &[&(self.lib.ignored.len())]), self.review_ignored)].into_iter().enumerate() {
            if d::pill(ui, r(x + k as f32 * 168., 104., 158., 36.), &s, on) {
                self.review_ignored = k == 1
            }
        }
        let ids = if self.review_ignored { &self.lib.ignored } else { &self.lib.maybe };
        if ids.is_empty() {
            self.empty(ui, r(x, 150., w, b - 150.), tr("Tudo resolvido"), tr("Quando o Lume ficar em dúvida sobre um arquivo, ele aparece aqui."), None);
            return;
        }
        let key = (self.lib.version, self.review_ignored, plain(self.query.trim()));
        if self.review_view.0 != key {
            let mut groups: HashMap<PathBuf, Vec<usize>> = HashMap::new();
            let words: Vec<&str> = key.2.split_whitespace().collect();
            for i in ids {
                if filtered && !self.lib.matches_file(*i, &words) {
                    continue;
                }
                groups.entry(self.lib.all[*i].meta.path.parent().unwrap_or(Path::new("")).to_path_buf()).or_default().push(*i)
            }
            let mut groups: Vec<_> = groups.into_iter().collect();
            groups.sort_by(|a, b| b.1.len().cmp(&a.1.len()).then_with(|| a.0.cmp(&b.0)));
            self.review_view = (key, Arc::new(groups))
        }
        let groups = self.review_view.1.clone();
        if groups.is_empty() {
            let other = if self.review_ignored { tr("Em dúvida") } else { tr("Ignorados") };
            self.empty(ui, r(x, 150., w, b - 150.), tr("Nada com esse nome"), &trf("Tente outra parte do nome ou procure em {}.", &[&other]), None);
            return;
        }
        let mut rows = vec![];
        for (n, (p, l)) in groups.iter().enumerate() {
            rows.push(ReviewRow::Folder(p.clone(), n));
            // Os ignorados começam fechados: podem ser milhares.
            // Buscando, tudo o que foi achado fica à vista.
            if filtered || self.closed.contains(p) == self.review_ignored {
                rows.extend(l.iter().map(|i| ReviewRow::File(*i)))
            }
        }
        let mut decision: Option<(Vec<usize>, Group)> = None;
        ui.scope_builder(UiBuilder::new().max_rect(r(x - 8., 156., w + 16., b - 156.)), |ui| {
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            ScrollArea::vertical().id_salt(("talvez", self.review_ignored, filtered)).auto_shrink([false, false]).show_rows(ui, 54., rows.len(), |ui, range| {
                for row in &rows[range] {
                    let (q, _) = ui.allocate_exact_size(vec2(w + 2., 54.), Sense::hover());
                    let cy = q.center().y;
                    match row {
                        ReviewRow::Folder(p, n) => {
                            let q = q.shrink2(vec2(0., 3.));
                            d::fill(ui, q, 10, hue().card);
                            // Com busca, os botões valem só para o que está na tela.
                            let many = groups[*n].1.len();
                            let (yes, no) = if filtered { (trf("São músicas ({})", &[&many]), trf("Ignorar ({})", &[&many])) } else { (tr("São músicas").into(), tr("Ignorar").into()) };
                            let (yw, nw) = (d::pill_w(ui, &yes), if self.review_ignored { 0. } else { d::pill_w(ui, &no) + 8. });
                            let buttons = yw + nw + 16.;
                            let a = d::hit(ui, Rect::from_min_max(q.min, pos2(q.right() - buttons, q.max.y)), &trf("Abrir ou fechar {}", &[&(p.display())]), n);
                            if a.clicked() && !self.closed.remove(p) {
                                self.closed.insert(p.clone());
                            }
                            d::icon(ui, pos2(q.left() + 24., cy), ic::FOLDER, 16., hue().ember);
                            let name = p.file_name().map(|x| x.to_string_lossy().into_owned()).unwrap_or_else(|| p.display().to_string());
                            let l = &groups[*n].1;
                            let used = d::text(ui, q.left() + 46., cy - 9., q.width() - buttons - 130., &name, bold(14.), hue().text);
                            d::text(ui, q.left() + 54. + used, cy - 9., 80., &l.len().to_string(), font(13.), hue().sub);
                            d::text(ui, q.left() + 46., cy + 9.5, q.width() - buttons - 60., &p.display().to_string(), font(12.), hue().sub);
                            if d::pill(ui, r(q.right() - yw - nw - 8., cy - 16., yw, 32.), &yes, !self.review_ignored) {
                                decision = Some((l.clone(), Group::Music))
                            }
                            if !self.review_ignored && d::pill(ui, r(q.right() - nw, cy - 16., nw - 8., 32.), &no, false) {
                                decision = Some((l.clone(), Group::Ignored))
                            }
                        }
                        ReviewRow::File(i) => {
                            let t = self.lib.all[*i].clone();
                            let on = self.now.path.as_ref() == Some(&t.meta.path) && self.now.playing && self.remote.chosen.is_none();
                            if d::tool(ui, pos2(q.left() + 28., cy), if on { ic::PAUSE } else { ic::PLAY }, if on { tr("Pausar") } else { tr("Ouvir") }, false, true) {
                                if self.now.path.as_ref() == Some(&t.meta.path) { self.toggle() } else { self.play(&[*i], 0) }
                            }
                            d::text(ui, q.left() + 56., cy - 9., q.width() - 240., &t.meta.path.file_name().unwrap_or_default().to_string_lossy(), font(14.), if on { hue().ember } else { hue().text });
                            d::text(ui, q.left() + 56., cy + 9.5, q.width() - 240., &t.why.split(", ").map(tr).collect::<Vec<_>>().join(", "), font(12.), hue().sub);
                            d::text(ui, q.right() - 150., cy, 60., &d::time(t.meta.secs), font(13.), hue().sub);
                            if d::tool(ui, pos2(q.right() - 68., cy), ic::CHECK, tr("É música"), false, true) {
                                decision = Some((vec![*i], Group::Music))
                            }
                            if !self.review_ignored && d::tool(ui, pos2(q.right() - 26., cy), ic::CLOSE, tr("Não é música"), false, true) {
                                decision = Some((vec![*i], Group::Ignored))
                            }
                        }
                    }
                }
            });
        });
        if let Some((ids, g)) = decision {
            self.decide(ui.ctx(), &ids, g)
        }
    }

    fn players_page(&mut self, ui: &mut Ui, x: f32, w: f32, b: f32) {
        if d::pill(ui, r(x + w - 90., 30., 90., 36.), tr("Voltar"), false) {
            self.go_back()
        }
        self.header(ui, x, w, tr("Outros players"), tr("O som e o login ficam no aplicativo oficial. O Lume só controla."));
        if !self.prefs.other_players {
            if self.empty(ui, r(x, 100., w, b - 100.), tr("Controle desligado"), tr("Com ele ligado, o Lume lê pelo Windows o que está tocando em outros players, como título e capa. Nada sai do seu PC."), Some(tr("Ligar controle"))) {
                self.prefs.other_players = true;
                self.dirty = true
            }
            return;
        }
        for (k, (s, link)) in [(tr("Abrir Spotify"), "spotify:")].into_iter().enumerate() {
            if d::pill(ui, r(x + k as f32 * 190., 104., 180., 38.), s, false) {
                system::open(link)
            }
        }
        let list = self.players.clone();
        if list.is_empty() {
            let head = if self.remote.ready() { tr("Nenhum player tocando agora") } else { tr("Procurando players") };
            self.empty(ui, r(x, 150., w, b - 150.), head, tr("Abra o Spotify, ou outro player, e dê play em uma música. Ele aparece aqui sozinho."), None);
            return;
        }
        ui.scope_builder(UiBuilder::new().max_rect(r(x, 162., w + 10., b - 162.)), |ui| {
            ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                ui.spacing_mut().item_spacing = vec2(0., 12.);
                for p in list {
                    let (q, _) = ui.allocate_exact_size(vec2(w, 112.), Sense::hover());
                    let on = self.remote.chosen.as_ref() == Some(&p.id);
                    d::card(ui, q, 14, hue().card);
                    if on {
                        d::edge(ui, q, 14, Stroke::new(1.5, hue().ember));
                    }
                    let art = r(q.left() + 14., q.top() + 14., 84., 84.);
                    d::art(ui, art, self.player_art.get(&p.id).map(|c| (c.1.tex.id(), c.1.tex.size_vec2())), 9, &p.label);
                    let tx = art.right() + 20.;
                    let tw = q.right() - tx - 320.;
                    d::text(ui, tx, q.top() + 28., tw, &p.label, bold(13.), hue().ember);
                    d::text(ui, tx, q.top() + 54., tw, &p.title, bold(16.5), hue().text);
                    d::text(ui, tx, q.top() + 80., tw, &p.artist, font(14.), hue().sub);
                    let cy = q.center().y;
                    if d::tool(ui, pos2(q.right() - 288., cy), ic::PREV, tr("Anterior"), false, p.can[0]) {
                        self.remote.act(&p.id, Act::Prev)
                    }
                    if d::play_button(ui, pos2(q.right() - 240., cy), 21., p.playing, p.can[1]) {
                        self.remote.act(&p.id, Act::Toggle)
                    }
                    if d::tool(ui, pos2(q.right() - 192., cy), ic::NEXT, tr("Próxima"), false, p.can[2]) {
                        self.remote.act(&p.id, Act::Next)
                    }
                    if d::pill(ui, r(q.right() - 156., cy - 19., 140., 38.), if on { tr("Soltar") } else { tr("Usar no Lume") }, !on) {
                        if on {
                            self.leave_remote(false)
                        } else {
                            self.engine.send(Cmd::Pause);
                            self.remote.chosen = Some(p.id.clone())
                        }
                    }
                }
            });
        });
    }

    fn folder_choice(&mut self, ui: &Ui, q: Rect, i: usize) {
        let c = &mut self.choices[i];
        let a = d::hit(ui, q, &trf("Procurar em {}", &[&place_name(&c.name)]), i);
        a.widget_info(|| WidgetInfo::selected(Role::CheckBox, true, c.on, place_name(&c.name)));
        let k = d::hover(ui, &a);
        d::fill(ui, q, 10, d::mix(hue().card, hue().over(hue().card, 0.075), k));
        d::check(ui, r(q.left() + 14., q.center().y - 10., 20., 20.), c.on);
        d::text(ui, q.left() + 48., q.center().y - 9., q.width() - 60., &place_name(&c.name), bold(14.), hue().text);
        d::text(ui, q.left() + 48., q.center().y + 10., q.width() - 60., &c.path.display().to_string(), font(12.), hue().sub);
        if a.clicked() {
            c.on = !c.on
        }
    }
    fn pick_folder(&mut self) {
        if let Some(p) = rfd::FileDialog::new().set_title(tr("Pasta com músicas")).pick_folder() {
            match self.choices.iter_mut().find(|c| c.path == p) {
                Some(c) => c.on = true,
                None => self.choices.push(Choice { name: folder_label(&p), path: p, on: true }),
            }
        }
    }
    fn whole_pc(&mut self) {
        for d in scan::drives() {
            match self.choices.iter_mut().find(|c| c.path == d) {
                Some(c) => c.on = true,
                None => self.choices.push(Choice { name: format!("Disco {}", d.display().to_string().trim_end_matches('\\')), path: d, on: true }),
            }
        }
    }
    fn apply_folders(&mut self, ctx: &Context) {
        self.prefs.folders = self.choices.iter().filter(|c| c.on).map(|c| c.path.clone()).collect();
        if let Some(s) = self.scan.take() {
            s.progress.cancel.store(true, Relaxed)
        }
        self.dirty = true;
        self.start_scan(ctx, false)
    }

    /// Troca o idioma de tudo na hora.
    pub(crate) fn speak(&mut self, ctx: &Context, code: &str) {
        self.prefs.lang = code.to_owned();
        self.dirty = true;
        if lang::set(code) {
            // Chinês e japonês pedem outras letras.
            d::setup(ctx);
            self.lib.index(&self.prefs);
            self.web.relearn()
        }
    }
    /// Botão com o idioma em uso, que abre a lista dos outros.
    fn language_button(&mut self, ui: &mut Ui, right: f32, y: f32) {
        let name = LANGS.iter().find(|l| l.0 == lang::code()).map_or("", |l| l.1);
        let pw = d::pill_w(ui, name) + 22.;
        let q = r(right - pw, y, pw, 34.);
        let a = d::hit(ui, q, name, "idioma");
        let k = d::hover(ui, &a);
        d::fill(ui, q, 17, d::mix(hue().card, hue().over(hue().card, 0.075), k));
        d::icon(ui, pos2(q.left() + 20., q.center().y), "\u{e774}", 14., hue().ember);
        d::text(ui, q.left() + 36., q.center().y - 0.5, pw - 40., name, bold(13.5), hue().text);
        Popup::menu(&a).gap(8.).show(|ui| {
            ui.set_min_width(180.);
            ui.spacing_mut().button_padding = vec2(8., 6.);
            for (code, name) in LANGS {
                if ui.button(name).clicked() {
                    self.speak(ui.ctx(), code)
                }
            }
        });
    }
    fn welcome(&mut self, ui: &mut Ui, w: f32, h: f32) {
        d::glow(ui, r(0., 0., w, h), hue().ember, 0.34);
        let cw = (w - 100.).min(860.);
        let x = (w - cw) / 2.;
        d::mark(ui, pos2(x, 62.), 34., hue().ember);
        d::text(ui, x + 48., 60., 300., "Lume", title(29.), hue().text);
        self.language_button(ui, x + cw, 43.);
        d::text(ui, x, 124., cw, tr("Onde estão suas músicas?"), title(33.), hue().text);
        d::para(ui, x, 152., cw.min(640.), tr("O Lume só procura nas pastas marcadas. Ele separa o que parece música, deixa efeitos e gravações de fora e não muda nenhum arquivo."), 15., hue().sub);
        let top = 216.;
        let bottom = h - 210.;
        ui.scope_builder(UiBuilder::new().max_rect(r(x, top, cw + 12., bottom - top)), |ui| {
            ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                ui.spacing_mut().item_spacing = Vec2::ZERO;
                let half = (cw - 10.) / 2.;
                let rows = self.choices.len().div_ceil(2);
                let (q, _) = ui.allocate_exact_size(vec2(cw, rows as f32 * 66.), Sense::hover());
                for i in 0..self.choices.len() {
                    self.folder_choice(ui, r(q.left() + (i % 2) as f32 * (half + 10.), q.top() + (i / 2) as f32 * 66., half, 58.), i)
                }
            });
        });
        if d::pill(ui, r(x, bottom + 8., 150., 36.), tr("Outra pasta"), false) {
            self.pick_folder()
        }
        if d::pill(ui, r(x + 160., bottom + 8., 124., 36.), tr("PC inteiro"), false) {
            self.whole_pc()
        }
        let y = bottom + 74.;
        if d::switch(ui, pos2(x + 23., y), self.prefs.online_covers, tr("Buscar capas na internet")) {
            self.prefs.online_covers = !self.prefs.online_covers;
            self.covers.online.store(self.prefs.online_covers, Relaxed)
        }
        d::text(ui, x + 60., y - 10., cw - 280., tr("Buscar na internet as capas que faltarem"), bold(14.), hue().text);
        d::text(ui, x + 60., y + 10., cw - 280., tr("Envia só artista e álbum (ou título) ao MusicBrainz."), font(12.5), hue().sub);
        let any = self.choices.iter().any(|c| c.on);
        if any && d::pill(ui, r(x + cw - 200., y - 24., 200., 48.), tr("Procurar músicas"), true) {
            self.prefs.welcomed = true;
            self.apply_folders(ui.ctx());
            self.page = Page::Home
        }
        if !any {
            let q = r(x + cw - 200., y - 24., 200., 48.);
            d::fill(ui, q, 24, hue().card);
            d::centered(ui, q.center().x, q.center().y, 180., tr("Marque uma pasta"), bold(13.5), hue().sub)
        }
        let q = r(x + cw - 200., y + 34., 200., 30.);
        let a = d::hit(ui, q, tr("Agora não"), 0);
        d::centered(ui, q.center().x, q.center().y, 190., tr("Agora não"), font(13.5), if a.hovered() { hue().text } else { hue().sub });
        if a.clicked() {
            self.prefs.welcomed = true;
            self.dirty = true;
            self.page = Page::Home
        }
    }

    /// Linha da fila. Devolve se foi escolhida.
    #[allow(clippy::too_many_arguments)]
    fn queue_row(&self, ui: &Ui, q: Rect, n: usize, at: usize, art: Option<(TextureId, Vec2)>, name: &str, who: &str, secs: f32, moving: bool) -> bool {
        let on = n == at;
        // Em uma playlist não há faixas passadas na fila.
        let past = at != usize::MAX && n < at;
        let a = d::hit(ui, q, &trf("Tocar {}", &[&name]), n);
        let k = d::hover(ui, &a);
        if look().rows != Rows::Cozy {
            let over = a.hovered() || a.has_focus();
            let keep = if look().rows == Rows::Tight || ui.rect_contains_pointer(q) { 106. } else { 60. };
            shelf::slip(ui, q, &shelf::Slip { number: n + 1, art, own: name, name, sub: who, album: "", secs, on, live: moving, over, k, off: past, keep });
            return a.clicked();
        }
        d::fill(ui, q.shrink(1.), 9, hue().veil(if on { 17. } else { 12. * k }));
        d::centered(ui, q.left() + 24., q.center().y, 40., &(n + 1).to_string(), font(13.), if on { hue().ember } else { hue().sub });
        let c = r(q.left() + 48., q.center().y - 21., 42., 42.);
        d::art(ui, c, art, 6, name);
        if on || k > 0.05 {
            d::fill(ui, c, 6, Color32::from_black_alpha(if on { 140 } else { (140. * k) as u8 }));
            if on { d::bars(ui, c.center(), ui.input(|i| i.time), moving, hue().spark) } else { d::icon(ui, c.center(), ic::PLAY, 15., LIGHT.gamma_multiply(k)) }
        }
        d::text(
            ui,
            q.left() + 104.,
            q.center().y - 9.,
            q.width() - 230.,
            name,
            bold(14.5),
            if on {
                hue().ember
            } else if past {
                hue().sub
            } else {
                hue().text
            },
        );
        d::text(ui, q.left() + 104., q.center().y + 11., q.width() - 230., who, font(13.), hue().sub);
        if secs > 0. {
            d::text(ui, q.right() - 56., q.center().y, 50., &d::time(secs), font(13.), hue().sub);
        }
        a.clicked()
    }
    fn queue(&mut self, ui: &mut Ui, x: f32, w: f32, b: f32) {
        if self.galaxy.in_queue() { return self.neighbor_queue(ui, x, w, b); }
        if self.tube {
            return self.tube_queue(ui, x, w, b);
        }
        let queue = self.now.queue.clone();
        self.header(ui, x, w, tr("Fila"), &d::plural(queue.len(), tr("música"), tr("músicas")));
        if queue.is_empty() {
            self.empty(ui, r(x, 100., w, b - 100.), tr("A fila está vazia"), tr("Toque uma música e o resto da lista entra aqui."), None);
            return;
        }
        ui.scope_builder(UiBuilder::new().max_rect(r(x - 8., 104., w + 16., b - 104.)), |ui| {
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            ScrollArea::vertical().id_salt("fila").auto_shrink([false, false]).show_rows(ui, shelf::queue_h(), queue.len(), |ui, range| {
                for n in range {
                    let (q, _) = ui.allocate_exact_size(vec2(w + 2., shelf::queue_h()), Sense::hover());
                    let p = &queue[n];
                    let (name, who, secs) = self.lib.get(p).map(|t| (t.meta.title.clone(), t.meta.artist.clone(), t.meta.secs)).unwrap_or_else(|| (tags::nice(&tags::stem(p)), String::new(), 0.));
                    let art = match self.lib.by_path.get(p).copied() {
                        Some(i) => self.cover(i, false),
                        None => self.covers.get(&Ask { path: p.clone(), ..Default::default() }, false),
                    };
                    let art = art.map(|c| (c.tex.id(), c.tex.size_vec2()));
                    if self.queue_row(ui, q, n, self.now.index, art, &name, &who, secs, self.now.playing) {
                        self.leave_remote(true);
                        self.engine.send(Cmd::Jump(n))
                    }
                }
            });
        });
    }

    /// Legenda e velocidade do clipe, a partir da esquerda. Ocupa `CLIP_TOOLS` de largura.
    fn clip_tools(&mut self, ui: &mut Ui, x: f32, y: f32) {
        let has = self.web.has_captions;
        let on = has && self.prefs.captions;
        if d::pill(ui, r(x, y, 118., 34.), if has { tr("Legenda") } else { tr("Sem legenda") }, on) && has {
            self.prefs.captions = !self.prefs.captions;
            self.web.captions = self.prefs.captions;
            self.dirty = true
        }
        let at = SPEEDS.iter().position(|s| *s == self.web.speed).unwrap_or(3);
        let q = r(x + 126., y, 132., 34.);
        d::fill(ui, q, 17, hue().card);
        if d::step(ui, pos2(q.left() + 19., q.center().y), "−", tr("Mais devagar"), at > 0) {
            self.web.speed = SPEEDS[at - 1]
        }
        if d::step(ui, pos2(q.right() - 19., q.center().y), "+", tr("Mais rápido"), at + 1 < SPEEDS.len()) {
            self.web.speed = SPEEDS[at + 1]
        }
        let label = format!("{}x", self.web.speed).replace('.', ",");
        if d::hit(ui, q.shrink2(vec2(38., 0.)), tr("Velocidade normal"), "vel").on_hover_text(tr("Velocidade. Clique para voltar ao normal")).clicked() {
            self.web.speed = 1.
        }
        d::centered(ui, q.center().x, q.center().y - 0.5, 56., &label, bold(13.5), if self.web.speed == 1. { hue().text } else { hue().ember })
    }
    /// Um clique no clipe pausa ou continua; dois ampliam ou reduzem.
    fn clip_click(&mut self, ui: &mut Ui, q: Rect) {
        let a = d::hit(ui, q, tr("Pausar ou continuar o clipe"), "clipe");
        if a.double_clicked() {
            self.set_wide(ui.ctx(), !self.wide)
        }
        if a.clicked() {
            self.toggle()
        }
    }
    /// A música em tela cheia. Devolve o lugar do clipe, quando ele está ligado.
    fn now_page(&mut self, ui: &mut Ui, w: f32, b: f32) -> Option<Rect> {
        let (name, who, art, own) = self.current(true);
        d::glow(ui, r(0., 0., w, b), self.tint, 0.62);
        self.cast(ui.ctx(), skin::Show { art: art.clone(), own: own.clone(), name: name.clone(), who: who.clone() });
        let esc = ui.input(|i| i.key_pressed(Key::Escape)) || std::mem::take(&mut self.esc);
        if self.planet_page(ui, w, b, esc) { return None; }
        let clip = self.tube && self.web.clip == Clip::On;
        if self.wide && !clip {
            // Entre um clipe e outro a tela continua ampliada.
            let h = (b - 200.).max(120.);
            let q = Rect::from_center_size(pos2(w / 2., 60. + h / 2.), Vec2::splat(h));
            d::art(ui, q, art.map(|c| (c.tex.id(), c.tex.size_vec2())), 18, &own);
            d::centered(ui, w / 2., q.bottom() + 44., w - 160., &name, title(27.), hue().text);
            let s = if self.web.clip == Clip::Missing { trf("{}  ·  Sem clipe", &[&who]) } else { trf("{}  ·  Procurando o clipe…", &[&who]) };
            d::centered(ui, w / 2., q.bottom() + 76., w - 160., &s, font(16.), d::mix(hue().sub, hue().text, 0.35));
            if d::tool(ui, pos2(38., 30.), ic::DOWN, tr("Reduzir (Esc)"), false, true) || d::pill(ui, r(w - 114., 13., 90., 34.), tr("Reduzir"), false) || esc {
                self.set_wide(ui.ctx(), false)
            }
            return None;
        }
        if self.wide {
            // Quase toda a tela é do clipe; sobra um filete para a luz e a faixa de cima, que vem por cima dela.
            let room = Rect::from_min_max(pos2(20., 60.), pos2(w - 20., b - 16.));
            let h = room.height().min(room.width() * 9. / 16.);
            let q = Rect::from_center_size(room.center(), vec2(h * 16. / 9., h));
            self.draw_halo(ui, q);
            d::fill(ui, q, 0, Color32::BLACK);
            if d::tool(ui, pos2(38., 30.), ic::DOWN, tr("Reduzir (Esc)"), false, true) || d::pill(ui, r(w - 114., 13., 90., 34.), tr("Reduzir"), false) || esc {
                self.set_wide(ui.ctx(), false)
            }
            d::text(ui, 68., 30., w - 224. - CLIP_TOOLS, &format!("{name}  ·  {who}"), bold(14.5), hue().text);
            self.clip_tools(ui, w - 130. - CLIP_TOOLS, 13.);
            self.clip_click(ui, q);
            return Some(q);
        }
        let local = self.local();
        if local && self.lyrics.0 != self.now.path {
            self.lyrics = (self.now.path.clone(), Arc::new(self.now.path.as_deref().map(tags::lyrics).unwrap_or_default()))
        }
        let mut lines = if local {
            self.lyrics.1.clone()
        } else if self.tube && !clip {
            match self.web.lyrics() {
                Lyrics::Ready(l) => l,
                Lyrics::Loading => Default::default(),
            }
        } else {
            Default::default()
        };
        let mut sync = Sync::Missing;
        if (local || self.tube && !clip) && !lines.iter().any(|l| l.0 >= 0.) {
            sync = self.timed(ui.ctx());
            if let Sync::Found(l) = &sync {
                lines = l.clone()
            }
        }
        let with_lyrics = !lines.is_empty();
        if !clip && look().stage != Stage::Cover {
            self.show_stage(ui, w, b, &lines, &sync);
            if d::tool(ui, pos2(38., 38.), ic::DOWN, tr("Fechar"), false, true) || esc {
                self.go_back()
            }
            return None;
        }
        if !clip {
            self.strip_meter(ui, w, b)
        }
        let side = (b - 230.).min(if with_lyrics { w * 0.38 } else { w - 160. }).max(180.);
        let cx = if with_lyrics { w * 0.27 } else { w / 2. };
        let foot = if self.tube { 150. } else { 96. };
        let side = if self.tube { side.min(b - 270.).max(180.) } else { side };
        // O clipe tem o formato de vídeo e ocupa o que a janela permitir.
        let size = if clip {
            let h = (b - 250.).min((w - 120.) * 9. / 16.).max(170.);
            vec2(h * 16. / 9., h)
        } else {
            Vec2::splat(side)
        };
        let q = Rect::from_min_size(pos2(cx - size.x / 2., (b - size.y - foot) / 2.), size);
        let beat = self.live.pulse.now;
        if clip {
            self.draw_halo(ui, q)
        } else {
            d::shadow(ui, q, 18, 18, 60, hue().shade(150));
            if beat > 0. {
                ui.painter().add(epaint::Shadow { offset: [0, 0], blur: 70, spread: 4, color: self.tint.gamma_multiply(0.45 * beat) }.as_shape(q, d::rd(18)));
            }
        }
        if clip {
            d::fill(ui, q, 0, Color32::BLACK);
            self.clip_click(ui, q)
        } else {
            // No nível completo a capa respira com a batida.
            let big = if self.level() == Level::Full { q.expand(q.width() * 0.012 * beat) } else { q };
            self.piece(ui, q, &|ui, s, wide| d::art(ui, stage::narrow(big, wide), s.tex(), 18, &s.own));
            if d::hit(ui, q, tr("Fechar"), "capa").on_hover_text(tr("Clique para voltar")).clicked() {
                self.go_back()
            }
        }
        self.tube_tools(ui, cx, q.bottom() + 116., false, clip);
        let tw = if with_lyrics { w * 0.46 } else { w - 160. };
        d::centered(ui, cx, q.bottom() + 40., tw, &name, title(27.), hue().text);
        d::centered(ui, cx, q.bottom() + 71., tw, &who, font(16.), d::mix(hue().sub, hue().text, 0.35));
        d::centered(ui, cx, q.bottom() + 97., tw, &self.detail(), font(12.5), hue().sub);
        if with_lyrics {
            self.words(ui, r(w * 0.54, 60., w * 0.42, b - 80.), &lines, &sync, 26., look().centered)
        }
        if d::tool(ui, pos2(38., 38.), ic::DOWN, tr("Fechar"), false, true) || esc {
            self.go_back()
        }
        clip.then_some(q)
    }

    fn set_volume(&mut self, v: f32) {
        self.prefs.volume = v;
        self.web.set_volume(v);
        self.engine.send(Cmd::Volume(v));
        self.dirty = true
    }
    fn show_toast(&mut self, ui: &mut Ui, x: f32, w: f32, b: f32) {
        let Some(t) = &self.toast else { return };
        let left = t.until - ui.input(|i| i.time);
        if left <= 0. {
            self.toast = None;
            return;
        }
        ui.ctx().request_repaint_after(Duration::from_secs_f64(left));
        let undo = t.undo.is_some();
        let need = ui.painter().layout_no_wrap(t.text.clone(), font(14.), hue().text).size().x + 40. + if undo { 104. } else { 0. };
        let q = r(x + (w - need.min(w)) / 2., b - 62., need.min(w), 46.);
        d::shadow(ui, q, 23, 6, 24, hue().shade(140));
        d::fill(ui, q, 23, hue().over(hue().card, 0.16));
        d::text(ui, q.left() + 20., q.center().y, q.width() - 40. - if undo { 104. } else { 0. }, &t.text, font(14.), hue().text);
        if undo && d::pill(ui, r(q.right() - 106., q.top() + 6., 100., 34.), tr("Desfazer"), true) {
            for (p, old) in self.toast.take().and_then(|t| t.undo).unwrap_or_default() {
                match old {
                    Some(g) => self.prefs.decided.insert(p, g),
                    None => self.prefs.decided.remove(&p),
                };
            }
            self.lib.index(&self.prefs);
            self.dirty = true
        }
    }

    fn poll(&mut self, ctx: &Context) {
        self.covers.begin(ctx);
        self.now = self.engine.now();
        if self.planet.on && self.local() && self.page == Page::Now && !self.mini {
            self.planet.update(&self.now);
        }
        if let Some(e) = self.engine.take_error() {
            self.say(ctx, e)
        }
        if self.now.started != self.started {
            self.started = self.now.started;
            if let Some(p) = self.now.path.clone() {
                self.prefs.recent.retain(|x| *x != p);
                self.prefs.recent.insert(0, p);
                self.prefs.recent.truncate(60);
                self.dirty = true
            }
        }
        if let Some(s) = &self.scan
            && let Ok(done) = s.rx.try_recv()
        {
            let quiet = s.quiet;
            self.scan = None;
            match done {
                Some(all) => {
                    let _ = library::store(&self.dir.join("biblioteca.json"), &all);
                    let before = self.lib.songs.len();
                    self.lib = Library::new(all, &self.prefs);
                    self.analyze();
                    let n = self.lib.songs.len();
                    if !quiet {
                        self.say(ctx, trf("{} na biblioteca", &[&(d::plural(n, tr("música"), tr("músicas")))]))
                    } else if n > before && before > 0 {
                        self.say(ctx, d::plural(n - before, tr("música nova"), tr("músicas novas")))
                    }
                }
                None => self.say(ctx, tr("Busca interrompida. A biblioteca ficou como estava.")),
            }
        }
        // Outros players
        self.web.tick();
        self.observe_worlds(ctx);
        self.poll_galaxy(ctx);
        while let Ok(c) = self.pressed.try_recv() {
            match c {
                Cmd::Next | Cmd::Prev if self.galaxy.in_queue() => self.skip(matches!(c,Cmd::Next)),
                _ if !self.tube => self.engine.send(c),
                Cmd::Next => self.web.skip(true),
                Cmd::Prev => self.web.skip(false),
                Cmd::Pause => self.web.pause(),
                _ if !self.web.song.playing => self.web.toggle(),
                _ => {}
            }
        }
        self.esc = self.web.escaped();
        if let Some(done) = self.web.forgotten() {
            if done { self.atlas.clear(); }
            let swap = std::mem::take(&mut self.swap);
            if swap && done {
                self.sign_in()
            } else if swap {
                self.prefs.tube = false
            }
            self.say(
                ctx,
                if swap && done {
                    tr("Agora entre com a outra conta")
                } else if done {
                    tr("Dados do YouTube Music apagados deste PC")
                } else {
                    tr("Falta pouco: feche e abra o Lume para terminar de apagar")
                },
            )
        }
        if let Some(s) = self.web.notice() {
            self.say(ctx, tr(s))
        }
        if self.page != Page::Login && !self.web.error.is_empty() {
            #[cfg(feature = "roteiro")]
            eprintln!("motor: {}", self.web.error);
            self.web.error.clear();
            self.say(ctx, tr("O player do YouTube não abriu. Ele usa o WebView2 da Microsoft, que já vem no Windows 11."))
        }
        let playing = self.web.song.playing;
        if playing != self.web_played {
            self.web_played = playing;
            if playing {
                // Um de cada vez: o YouTube Music começou, a música do PC para.
                self.engine.send(Cmd::Pause);
                if !self.tube {
                    self.leave_remote(true);
                    self.tube = true
                }
            }
        }
        if self.now.playing != self.local_played {
            self.local_played = self.now.playing;
            if self.now.playing && self.tube && !self.web.loading() {
                self.leave_remote(true)
            }
        }
        if self.tube {
            let s = &self.web.song;
            self.tube_player =
                Player { id: "youtube".into(), label: "YouTube Music".into(), title: s.title.clone(), artist: s.artist.clone(), playing: s.playing, pos: self.web.pos(), secs: s.secs, can: [true, true, true, !s.ad && !self.web.loading()], ..Default::default() }
        }
        let watch = self.prefs.other_players && (self.page == Page::Players || self.remote.chosen.is_some());
        self.remote.watch(watch);
        if watch {
            let mut list = self.remote.list();
            // A página do YouTube Music já é do Lume.
            list.retain(|p| !(p.id.starts_with(web::SESSION) && self.web.on && (p.title == self.web.song.title || self.web.song.ad)));
            if let Some(id) = &self.remote.chosen {
                // Ao trocar de faixa alguns players somem por um instante; espera antes de desistir.
                if list.iter().any(|p| p.id == *id) {
                    self.lost = None
                } else if self.lost.get_or_insert_with(Instant::now).elapsed() < Duration::from_secs(5) {
                    list.extend(self.players.iter().find(|p| p.id == *id).cloned());
                    ctx.request_repaint_after(Duration::from_secs(1))
                }
            } else {
                self.lost = None
            }
            self.players = list;
            for p in &self.players {
                if let Some(c) = &p.cover
                    && self.player_art.get(&p.id).is_none_or(|x| x.0 != p.cover_id)
                {
                    let tex = ctx.load_texture("player", c.0.clone(), TextureOptions::LINEAR);
                    self.player_art.insert(p.id.clone(), (p.cover_id, Cover { tex, tint: c.1, soft: c.2.clone() }));
                } else if p.cover.is_none() {
                    self.player_art.remove(&p.id);
                }
            }
            if self.remote.chosen.is_some() && self.external().is_none() {
                self.remote.chosen = None;
                self.say(ctx, tr("O outro player foi fechado"))
            }
            if self.remote.refused() {
                self.say(ctx, tr("O outro player não aceitou esse comando"))
            }
        }
        if let Some(mut k) = self.keys.take() {
            if self.tube {
                let s = &self.web.song;
                k.update(&s.title, &s.artist, &s.thumb, s.playing)
            } else if self.now.path.is_some() {
                let p = self.now.path.clone().unwrap();
                let (t, a) = self.lib.get(&p).map(|t| (t.meta.title.clone(), t.meta.artist.clone())).unwrap_or_else(|| (tags::nice(&tags::stem(&p)), String::new()));
                k.update(&t, &a, "", self.now.playing)
            }
            self.keys = Some(k)
        }
    }
    /// Pastas e músicas soltas em cima da janela.
    fn dropped(&mut self, ctx: &Context) {
        let dropped: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).collect());
        if !dropped.is_empty() {
            let (dirs, files): (Vec<_>, Vec<_>) = dropped.into_iter().partition(|p| p.is_dir());
            if !dirs.is_empty() {
                for p in dirs {
                    if !self.choices.iter().any(|c| c.path == p) {
                        self.choices.push(Choice { name: folder_label(&p), path: p, on: true })
                    }
                }
                if self.page != Page::Welcome {
                    self.apply_folders(ctx)
                }
            }
            let files: Vec<_> = files.into_iter().filter(|p| tags::EXT.contains(&tags::ext(p).as_str())).collect();
            if !files.is_empty() {
                if self.page == Page::Lists && self.add_files(ctx, &files) {
                    return;
                }
                self.leave_remote(true);
                self.engine.send(Cmd::Play(files, 0))
            }
        }
    }
}

impl lume::window::App for App {
    fn logic(&mut self, ctx: &Context, window: &Window) {
        self.poll(ctx);
        if let Some(message) = self.updates.poll(ctx, self.prefs.updates) {
            self.update_notice = Some(message)
        }
        self.tick_extras(ctx);
        self.web.keep_up(window);
        if window.is_minimized() == Some(true) || window.is_visible() == Some(false) {
            self.unseen()
        }
        // Relógio próprio: o da tela não anda com a janela minimizada.
        if self.dirty && self.saved.elapsed() > Duration::from_secs(2) {
            self.save();
            self.saved = Instant::now()
        }
        if self.dirty {
            ctx.request_repaint_after(Duration::from_secs(2))
        }
    }
    fn ui(&mut self, root: &mut Ui, _: &Window) {
        let ctx = root.ctx().clone();
        self.shortcuts(&ctx);
        if !self.mini
            && !matches!(self.page, Page::Welcome | Page::Now | Page::Login)
            && let Some(message) = self.update_notice.take()
        {
            self.say(&ctx, message)
        }
        if self.web.on && ctx.input(|i| i.pointer.any_pressed()) {
            self.web.unfocus()
        }
        let mut area = None;
        CentralPanel::default().frame(Frame::NONE.fill(hue().bg)).show(root, |ui| {
            let size = ctx.content_rect().size();
            let (w, h) = (size.x, size.y);
            self.ambient(&ctx, self.page == Page::Now && !self.mini && self.tube && self.web.clip == Clip::On);
            // A luz acompanha a música que está tocando.
            let (_, _, art, own) = self.current(false);
            let goal = self.clip_tint().unwrap_or_else(|| art.as_ref().map_or_else(|| if own.is_empty() { look::color(self.prefs.look.ember) } else { d::own_color(&own) }, |c| c.tint));
            self.lean_to(&ctx, goal);
            self.dress_up(&ctx);
            self.web.facing = self.page == Page::Now && !self.mini;
            let now = matches!(self.page,Page::Now|Page::Galaxy) && !self.mini;
            self.skin.places = look::places(&look(), size, now);
            self.tick_skin(&ctx);
            if self.clean_photo(ui){return}
            #[cfg(feature="roteiro")]
            if self.planet.clean && (self.local() || self.tube) && self.planet.on {
                return self.planet.scene(ui, ctx.content_rect(), &self.engine.loud,self.now.playing)
            }
            self.backdrop(ui, Rect::from_min_size(Pos2::ZERO, size), art.as_ref());
            if self.mini {
                return self.mini_view(ui, w, h);
            }
            if self.page == Page::Welcome {
                return self.welcome(ui, w, h);
            }
            area = self.stage_page(ui);
            if !now {
                self.menu(ui)
            }
            self.bar(ui);
            self.grain(&ctx)
        });
        // O clipe fica por cima de tudo: sai do caminho enquanto um menu está aberto.
        if self.page == Page::Now && Popup::is_any_open(&ctx) {
            area = None
        }
        if self.wide && !(self.page == Page::Now && self.tube && (self.web.clip == Clip::On || self.web.watching())) {
            self.set_wide(&ctx, false)
        }
        if self.page != Page::Login && self.web.signing() {
            // Saiu no meio da entrada.
            self.web.cancel_login()
        }
        let (login, clip) = if self.page == Page::Login { (area, None) } else { (None, area) };
        self.web.place(&ctx, login, clip);
        // Só redesenha sozinho enquanto algo se move na tela.
        let playing = self.external().map_or(self.now.playing, |p| p.playing);
        if playing && ctx.input(|i| i.viewport().minimized != Some(true)) {
            ctx.request_repaint_after(Duration::from_millis(if self.local() { 100 } else { 500 }))
        }
    }
    fn repaint_all(&mut self, _: &Context) {
        self.covers.reload();
        self.player_art.clear();
        self.skin.reload()
    }
    fn tray_enabled(&self) -> bool {
        self.prefs.tray
    }
    fn tray_action(&mut self, a: lume::tray::Action) {
        use lume::tray::Action;
        // Comandos da bandeja nunca são encaminhados a sessões de outros aplicativos.
        if self.remote.chosen.is_some() {
            return;
        }
        match a {
            Action::Toggle => self.toggle(),
            Action::Next => self.skip(true),
            Action::Prev => self.skip(false),
            _ => {}
        }
    }
    fn on_exit(&mut self) {
        self.galaxy.close();
        self.atlas.save();
        self.lists.retry();
        if self.dirty || self.mute || self.prefs.tray {
            self.save()
        }
        self.engine.finish()
    }
}
