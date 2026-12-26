//! Timer para dormir, downloads, Discord e fotos dos artistas.
use super::*;
use lume::{
    discord::Card,
    download::Tools,
    tube::{Job, Reply},
    web::Item,
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sleep {
    Off,
    At(Instant),
    /// Quando a música atual acabar.
    Song,
    /// Já parou; o volume volta ao normal daqui a pouco.
    Done(Instant),
}
/// O som some aos poucos neste tempo.
/// Nos testes, um minuto passa em um segundo.
const MINUTE: u64 = if cfg!(feature = "roteiro") { 1 } else { 60 };
const FALL: f32 = if cfg!(feature = "roteiro") { 2. } else { 12. };

/// Fotos dos artistas do PC, achadas pelo nome no YouTube Music.
pub struct Faces {
    path: PathBuf,
    /// Endereço por nome. Vazio: não achou.
    known: HashMap<String, String>,
    asked: HashSet<String>,
    tx: Option<mpsc::Sender<String>>,
    rx: Option<Receiver<(String, String)>>,
    news: bool,
}
impl Faces {
    pub fn new(path: PathBuf) -> Self {
        Self { known: library::load(&path).unwrap_or_default(), path, asked: HashSet::new(), tx: None, rx: None, news: false }
    }
    fn poll(&mut self) {
        if let Some(rx) = &self.rx {
            for (k, u) in rx.try_iter() {
                self.known.insert(k, u);
                self.news = true
            }
        }
    }
    pub fn save(&mut self) {
        if std::mem::take(&mut self.news) {
            let _ = library::store(&self.path, &self.known);
        }
    }
    fn get(&mut self, ctx: &Context, name: &str) -> Option<String> {
        if let Some(u) = self.known.get(name) {
            return (!u.is_empty()).then(|| u.clone());
        }
        if self.asked.insert(name.to_owned()) {
            let tx = self.tx.get_or_insert_with(|| {
                let (tx, jobs) = mpsc::channel::<String>();
                let (out, rx) = mpsc::channel();
                let ctx = ctx.clone();
                std::thread::spawn(move || {
                    for name in jobs {
                        // Sem resposta, a próxima abertura tenta de novo.
                        let Ok(Reply::Sheet(s)) = Job::Search(name.clone(), "artists").run() else { continue };
                        let want = plain(&name);
                        let url = s.sections.iter().flat_map(|s| &s.items).take(4).find(|i| plain(&i.title) == want).map(|i| i.thumb.clone()).unwrap_or_default();
                        if out.send((name, url)).is_err() {
                            return;
                        }
                        ctx.request_repaint();
                        std::thread::sleep(Duration::from_millis(150))
                    }
                });
                self.rx = Some(rx);
                tx
            });
            let _ = tx.send(name.to_owned());
        }
        None
    }
}

impl App {
    // ---- timer

    pub(super) fn set_sleep(&mut self, ctx: &Context, s: Sleep) {
        let song = s == Sleep::Song;
        self.engine.send(Cmd::Last(song));
        self.web.last = song;
        self.engine.send(Cmd::Hush(1.));
        self.web.set_hush(1.);
        self.sleep = s;
        self.sleep_seen = false;
        match s {
            Sleep::At(t) => self.say(ctx, trf("A música para em {} min", &[&((t.saturating_duration_since(Instant::now()).as_secs_f32() / 60.).ceil())])),
            Sleep::Song => self.say(ctx, tr("A música para no fim desta")),
            _ => self.say(ctx, tr("Timer desligado")),
        }
    }
    /// Falta quanto, em poucas letras.
    pub(super) fn sleep_left(&self) -> Option<String> {
        match self.sleep {
            Sleep::At(t) => Some(trf("{} min", &[&((t.saturating_duration_since(Instant::now()).as_secs_f32() / 60.).ceil())])),
            Sleep::Song => Some(tr("no fim da música").into()),
            _ => None,
        }
    }
    fn tick_sleep(&mut self, ctx: &Context) {
        match self.sleep {
            Sleep::Off => {}
            Sleep::At(t) => {
                let left = t.saturating_duration_since(Instant::now()).as_secs_f32();
                if left <= 0. {
                    self.engine.send(Cmd::Pause);
                    self.web.pause();
                    if let Some(id) = &self.remote.chosen {
                        self.remote.act(id, Act::Pause)
                    }
                    #[cfg(feature = "roteiro")]
                    eprintln!("timer: parou, tocando={}/{} pos={:.1} {:?}", self.now.playing, self.web.song.playing, self.now.pos, Instant::now());
                    self.sleep = Sleep::Done(Instant::now());
                    ctx.request_repaint_after(Duration::from_secs(1))
                } else if left < FALL {
                    self.engine.send(Cmd::Hush(left / FALL));
                    self.web.set_hush(left / FALL);
                    ctx.request_repaint_after(Duration::from_millis(100))
                } else {
                    // Acorda na hora de baixar e, com a tela aberta, a cada minuto.
                    ctx.request_repaint_after(Duration::from_secs_f32((left - FALL).clamp(0.02, 30.)))
                }
            }
            Sleep::Song => {
                let waiting = if self.tube { self.web.last } else { self.now.last };
                self.sleep_seen |= waiting;
                if !waiting && self.sleep_seen {
                    #[cfg(feature = "roteiro")]
                    eprintln!("timer: fim da musica, tocando={}/{} pos={:.1} {:?}", self.now.playing, self.web.song.playing, self.now.pos, Instant::now());
                    self.engine.send(Cmd::Last(false));
                    self.web.last = false;
                    self.sleep = Sleep::Off
                }
            }
            Sleep::Done(t) => {
                // Só depois de parar de verdade, senão escaparia um pedaço alto.
                let playing = self.now.playing || self.web.song.playing;
                let ms = t.elapsed().as_millis();
                if ms > 900 && !playing || ms > 4000 {
                    #[cfg(feature = "roteiro")]
                    eprintln!("timer: volume de volta, tocando={}/{} pos={:.1} {:?}", self.now.playing, self.web.song.playing, self.now.pos, Instant::now());
                    self.engine.send(Cmd::Hush(1.));
                    self.web.set_hush(1.);
                    self.sleep = Sleep::Off
                } else {
                    ctx.request_repaint_after(Duration::from_millis(300))
                }
            }
        }
    }
    pub(super) fn sleep_button(&mut self, ui: &mut Ui, p: Pos2) {
        let left = self.sleep_left();
        let mut a = d::tool_hit(ui, p, ic::MOON, tr("Timer para dormir"), left.is_some());
        if let Some(s) = &left {
            a = a.on_hover_text(trf("Para em: {}", &[&s]))
        }
        Popup::menu(&a).gap(10.).show(|ui| {
            ui.set_min_width(180.);
            ui.spacing_mut().button_padding = vec2(8., 6.);
            ui.label(RichText::new(tr("Parar a música")).font(bold(13.)).color(hue().sub));
            for m in [15, 30, 45, 60, 90] {
                if ui.button(trf("Em {} minutos", &[&m])).clicked() {
                    self.set_sleep(ui.ctx(), Sleep::At(Instant::now() + Duration::from_secs(m * MINUTE)))
                }
            }
            if self.remote.chosen.is_none() && ui.button(tr("No fim desta música")).clicked() {
                self.set_sleep(ui.ctx(), Sleep::Song)
            }
            if left.is_some() {
                ui.separator();
                if ui.button(tr("Desligar o timer")).clicked() {
                    self.set_sleep(ui.ctx(), Sleep::Off)
                }
            }
        });
    }

    // ---- downloads

    /// Pasta das músicas baixadas.
    pub(super) fn saves(&self) -> PathBuf {
        if self.prefs.saves.as_os_str().is_empty() { scan::env_dir("USERPROFILE").join("Music").join("Lume") } else { self.prefs.saves.clone() }
    }
    pub(super) fn look_tools(&mut self) {
        if self.tools.as_ref().is_none_or(|t| t.ytdlp.is_none()) {
            self.tools = Some(Tools::look())
        }
    }
    pub(super) fn download(&mut self, ctx: &Context, it: &Item) {
        self.look_tools();
        let tools = self.tools.clone().unwrap_or_default();
        if tools.ytdlp.is_none() {
            self.open_settings(settings::Section::Saves);
            return self.say(ctx, tr("Falta o yt-dlp, o programa que baixa"));
        }
        let to = self.saves();
        match self.downloads.start(&tools, &it.video, &to, self.prefs.save_kind == 1) {
            Ok(()) => self.say(ctx, trf("O yt-dlp abriu em outra janela para baixar “{}”", &[&it.title])),
            Err(e) => self.say(ctx, tr(e)),
        }
    }
    fn tick_downloads(&mut self, ctx: &Context) {
        if self.downloads.waiting() {
            ctx.request_repaint_after(Duration::from_secs(2))
        }
        let done = self.downloads.arrived();
        if let Some(p) = done.last() {
            self.say(ctx, if done.len() > 1 { trf("{} músicas baixadas", &[&(done.len())]) } else { trf("Baixada: {}", &[&(tags::stem(p))]) });
            // Se a pasta ainda não é da biblioteca, passa a ser.
            for dir in done.iter().filter_map(|p| p.parent()) {
                if !self.prefs.folders.iter().any(|f| dir.starts_with(f)) {
                    self.prefs.folders.push(dir.to_path_buf());
                    self.dirty = true;
                    match self.choices.iter_mut().find(|c| c.path == dir) {
                        Some(c) => c.on = true,
                        None => self.choices.push(Choice { name: folder_label(dir), path: dir.to_path_buf(), on: true }),
                    }
                }
            }
            self.rescan = true
        }
        if self.rescan && self.scan.is_none() {
            self.rescan = false;
            self.start_scan(ctx, true)
        }
    }

    // ---- Discord

    fn tick_discord(&mut self) {
        if !self.prefs.discord {
            return self.discord.stop();
        }
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |t| t.as_secs());
        let card = |title: String, artist: String, art: String, pos: f32, secs: f32| {
            let start = now.saturating_sub(pos.max(0.) as u64);
            Card { title, artist, art, start, end: if secs > 1. { start + secs as u64 } else { 0 } }
        };
        let s = &self.web.song;
        let c = if self.tube {
            if s.playing && self.web.loading() {
                // Entre uma música e outra, fica a anterior.
                return;
            }
            (s.playing && !s.ad && !s.title.is_empty()).then(|| card(s.title.clone(), s.artist.clone(), s.thumb.clone(), self.web.pos(), s.secs))
        } else if self.local() && self.now.playing {
            self.now.path.as_ref().map(|p| {
                let (t, a) = self.lib.get(p).map(|t| (t.meta.title.clone(), t.meta.artist.clone())).unwrap_or_else(|| (tags::nice(&tags::stem(p)), String::new()));
                card(t, a, String::new(), self.now.pos, self.now.secs)
            })
        } else {
            None
        };
        self.discord.show(lume::discord::APP, c)
    }

    /// Foto do artista, se a pessoa deixou procurar.
    pub(super) fn face(&mut self, ctx: &Context, name: &str) -> Option<Cover> {
        if !self.prefs.faces {
            return None;
        }
        let url = self.faces.get(ctx, name)?;
        self.covers.url(&url, false)
    }
    pub(super) fn tick_extras(&mut self, ctx: &Context) {
        self.tick_sleep(ctx);
        self.tick_downloads(ctx);
        self.tick_discord();
        self.faces.poll()
    }
}
