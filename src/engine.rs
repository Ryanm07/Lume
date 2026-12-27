//! Fila e som em uma thread própria: a música troca sozinha mesmo com a janela minimizada.
use crate::lang::tr;
use crate::planet::history::{History, Listening};
use crate::{
    eq::{Eq, Shaper},
    mood::Loud,
    tags::{self, ext},
};
use cpal::traits::{DeviceTrait, HostTrait};
use rodio::{Decoder, DeviceSinkBuilder, Source};
use std::{
    fs::File,
    io::BufReader,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering::Relaxed},
        mpsc::{self, Receiver, Sender},
    },
    time::Duration,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Repeat {
    #[default]
    Off,
    All,
    One,
}

#[derive(Clone, Debug)]
pub enum Cmd {
    Play(Vec<PathBuf>, usize),
    Neighbor(PathBuf, u64),
    Jump(usize),
    Enqueue(PathBuf, bool),
    Toggle,
    Pause,
    Resume,
    Next,
    Prev,
    Seek(f32),
    Volume(f32),
    Normalize(bool),
    Analyze(Vec<PathBuf>),
    Finish(Sender<()>),
    Shuffle(bool),
    Repeat(Repeat),
    Output(String, bool),
    /// Segundos em que o fim de uma música se mistura com o começo da outra. Zero desliga.
    Fade(f32),
    /// Volume extra, de 0 a 1, para o som sumir aos poucos sem mexer no volume da pessoa.
    Hush(f32),
    /// Para quando a música atual acabar.
    Last(bool),
}

#[derive(Clone, Default)]
pub struct Now {
    pub listening: Listening,
    pub path: Option<PathBuf>,
    pub queue: Arc<Vec<PathBuf>>,
    pub index: usize,
    pub pos: f32,
    pub secs: f32,
    pub playing: bool,
    pub error: Option<String>,
    pub detail: String,
    /// Aumenta a cada faixa iniciada.
    pub started: u64,
    /// Duas músicas ao mesmo tempo, na passagem de uma para a outra.
    pub mixing: bool,
    #[cfg(feature = "roteiro")]
    pub track_gain: f32,
    /// Vai parar no fim desta música.
    pub last: bool,
    pub neighbor_done: u64,
}

type Wake = Arc<dyn Fn() + Send + Sync>;

pub struct Engine {
    /// Volume da música do PC a cada instante.
    pub loud: Loud,
    pub eq: Eq,
    tx: Sender<Cmd>,
    now: Arc<Mutex<Now>>,
}

pub fn outputs() -> Vec<String> {
    cpal::default_host().output_devices().into_iter().flatten().filter_map(|d| d.description().ok().map(|x| x.name().to_owned())).collect()
}

pub type Decoded = Decoder<BufReader<File>>;
pub fn decode(p: &Path) -> Result<Decoded, String> {
    let file = File::open(p).map_err(|_| tr("Arquivo não encontrado. Ele pode ter mudado de pasta."))?;
    let len = file.metadata().map_err(|e| e.to_string())?.len();
    Decoder::builder().with_data(BufReader::with_capacity(128 * 1024, file)).with_hint(&ext(p)).with_byte_len(len).with_seekable(true).with_gapless(true).build().map_err(|_| tr("O Lume não conseguiu abrir o áudio deste arquivo.").into())
}

/// Mede o volume enquanto a música passa e aplica o equalizador, se estiver ligado.
struct Tap {
    listening: Listening,
    interval: u64,
    src: Decoded,
    eq: Shaper,
    loud: Loud,
    /// Graves já separados, o maior deles e quantas amostras faltam para o próximo aviso.
    deep: f32,
    top: f32,
    left: u32,
    keep: f32,
    /// Soma dos canais da amostra atual, para o medidor.
    sum: f32,
    channel: u16,
}
impl Tap {
    fn new(src: Decoded, loud: Loud, eq: Eq) -> Self {
        let rate = src.sample_rate().get() as f32 * src.channels().get() as f32;
        let chunk = rate as u64 / 60;
        Self { listening: Default::default(), interval: chunk * 1_000_000_000 / (rate as u64).max(1), src, eq: Shaper::new(eq), loud, deep: 0., top: 0., left: 0, sum: 0., channel: 0, keep: 1. - (-std::f32::consts::TAU * 180. / rate).exp() }
    }
}
impl Iterator for Tap {
    type Item = rodio::Sample;
    fn next(&mut self) -> Option<rodio::Sample> {
        let x = self.src.next()?;
        self.deep += (x - self.deep) * self.keep;
        self.top = self.top.max(self.deep.abs());
        if self.loud.watched() {
            self.sum += x;
            self.channel += 1;
            let n = self.src.channels().get();
            if self.channel >= n {
                self.loud.push(self.sum / n as f32, self.src.sample_rate().get());
                self.sum = 0.;
                self.channel = 0
            }
        }
        if self.left == 0 {
            self.loud.set(self.top);
            self.top = 0.;
            // 60 vezes por segundo.
            self.left = self.src.sample_rate().get() * self.src.channels().get() as u32 / 60;
            self.eq.refresh(self.src.sample_rate().get(), self.src.channels().get() as usize)
        }
        self.left = self.left.saturating_sub(1);
        if self.left == 0 {
            self.listening.add(self.interval)
        }
        Some(self.eq.run(x))
    }
}
/// Gravação quadro a quadro: a música anda junto com a imagem, não com o relógio.
#[cfg(feature = "roteiro")]
pub static FILM: Mutex<Option<Film>> = Mutex::new(None);
#[cfg(feature = "roteiro")]
pub struct Film {
    pos: f32,
    tap: Tap,
}
#[cfg(feature = "roteiro")]
impl Engine {
    pub fn film(&self, from: f32) {
        self.send(Cmd::Pause);
        let path = self.now.lock().unwrap().path.clone().expect("música");
        let mut f = Film { pos: 0., tap: Tap::new(decode(&path).unwrap(), self.loud.clone(), self.eq.clone()) };
        f.step(from);
        *FILM.lock().unwrap() = Some(f)
    }
}
#[cfg(feature = "roteiro")]
impl Film {
    pub fn step(&mut self, secs: f32) {
        let per = self.tap.src.sample_rate().get() as f64 * self.tap.src.channels().get() as f64;
        let n = |t: f32| (t as f64 * per).round() as usize;
        for _ in n(self.pos)..n(self.pos + secs) {
            self.tap.next();
        }
        self.pos += secs
    }
}
impl Source for Tap {
    fn current_span_len(&self) -> Option<usize> {
        self.src.current_span_len()
    }
    fn channels(&self) -> rodio::ChannelCount {
        self.src.channels()
    }
    fn sample_rate(&self) -> rodio::SampleRate {
        self.src.sample_rate()
    }
    fn total_duration(&self) -> Option<Duration> {
        self.src.total_duration()
    }
}

struct Core {
    history: History,
    listening: Listening,
    loud: Loud,
    eq: Eq,
    now: Arc<Mutex<Now>>,
    wake: Wake,
    queue: Vec<PathBuf>,
    /// Ordem de execução: índices da fila.
    order: Vec<usize>,
    at: usize,
    shuffle: bool,
    repeat: Repeat,
    volume: f32,
    mute: bool,
    normalize: bool,
    analysis: crate::volume::Volume,
    bus: Option<rodio::mixer::Mixer>,
    track_gain: f32,
    device: String,
    original: bool,
    out: Option<(rodio::MixerDeviceSink, u32, String)>,
    player: Option<rodio::Player>,
    /// A música anterior, sumindo enquanto a atual aparece.
    old: Option<rodio::Player>,
    fade: f32,
    hush: f32,
    last: bool,
    neighbor: u64,
    /// Faixa em que a mistura já foi avaliada e não coube.
    apart: u64,
    base: f32,
    secs: f32,
    broken: Arc<AtomicBool>,
    seed: u64,
    started: u64,
}

impl Core {
    fn random(&mut self, n: usize) -> usize {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 7;
        self.seed ^= self.seed << 17;
        (self.seed % n.max(1) as u64) as usize
    }
    fn reorder(&mut self, first: usize) {
        self.order = (0..self.queue.len()).collect();
        if self.shuffle {
            for i in (1..self.order.len()).rev() {
                let j = self.random(i + 1);
                self.order.swap(i, j)
            }
            if let Some(k) = self.order.iter().position(|x| *x == first) {
                self.order.swap(0, k)
            }
            self.at = 0
        } else {
            self.at = first
        }
    }
    fn open_output(&mut self, rate: u32) -> Result<(), String> {
        let fits = |o: &(rodio::MixerDeviceSink, u32, String)| o.2 == self.device && (!self.original || o.1 == rate);
        if self.out.as_ref().is_some_and(fits) && !self.broken.swap(false, Relaxed) {
            return Ok(());
        }
        self.player = None;
        self.old = None;
        self.out = None;
        self.bus = None;
        let host = cpal::default_host();
        let named = if self.device.is_empty() { None } else { host.output_devices().ok().and_then(|mut l| l.find(|d| d.description().is_ok_and(|x| x.name() == self.device))) };
        let dev = named.or_else(|| host.default_output_device()).ok_or(tr("Nenhuma saída de som encontrada."))?;
        let broken = self.broken.clone();
        let build = || {
            let flag = broken.clone();
            DeviceSinkBuilder::from_device(dev.clone()).map(|b| b.with_error_callback(move |_| flag.store(true, Relaxed)))
        };
        let exact = std::num::NonZeroU32::new(rate).filter(|_| self.original).and_then(|r| build().ok()?.with_sample_rate(r).open_stream().ok());
        let mut sink = match exact {
            Some(s) => s,
            None => build().and_then(|b| b.open_stream()).map_err(|_| tr("O Windows não liberou a saída de som."))?,
        };
        sink.log_on_drop(false);
        self.broken.store(false, Relaxed);
        if self.normalize {
            let c = sink.config();
            let (bus, mixed) = rodio::mixer::mixer(c.channel_count(), c.sample_rate());
            // Mantém o mixer ligado mesmo entre duas músicas.
            bus.add(rodio::source::Zero::new(c.channel_count(), c.sample_rate()));
            sink.mixer().add(crate::volume::Protected::new(mixed));
            self.bus = Some(bus);
        }
        self.out = Some((sink, rate, self.device.clone()));
        Ok(())
    }
    fn load(&mut self, from: f32, play: bool, resume: bool) -> Result<(), String> {
        let path = self.order.get(self.at).and_then(|i| self.queue.get(*i)).cloned().ok_or(tr("A fila está vazia."))?;
        let mut src = decode(&path)?;
        let rate = src.sample_rate().get();
        // Em vídeos o decodificador anuncia a duração errada; a da trilha de áudio é a certa.
        let mut secs = tags::mp4_audio(&path).or_else(|| src.total_duration().map(|d| d.as_secs_f32())).unwrap_or(0.);
        if secs <= 0. {
            secs = tags::read(&path, 0, 0).map_or(0., |m| m.secs)
        }
        self.base = 0.;
        if from > 0. && src.try_seek(Duration::from_secs_f32(from)).is_ok() {
            self.base = from
        }
        let channels = src.channels();
        self.open_output(rate)?;
        let out = self.out.as_ref().unwrap();
        if !resume {
            self.track_gain = if self.normalize { self.analysis.start(&path) } else { 1. };
        }
        let player = rodio::Player::connect_new(self.bus.as_ref().unwrap_or_else(|| out.0.mixer()));
        player.set_volume(if self.old.is_some() { 0. } else { self.gain() });
        if !play {
            player.pause()
        }
        let mut tap = Tap::new(src, self.loud.clone(), self.eq.clone());
        if !resume {
            self.listening.retire();
            self.listening = self.history.start(&path, secs);
        }
        tap.listening = self.listening.clone();
        if self.normalize {
            player.append(tap.amplify(self.track_gain))
        } else {
            player.append(tap)
        }
        let device_rate = out.0.config().sample_rate().get();
        let detail = format!(
            "{}{}  ·  {:.1} kHz  ·  {}{}",
            ext(&path).to_uppercase(),
            tags::kbps(&path).map(|k| format!("  ·  {k} kbps")).unwrap_or_default(),
            rate as f32 / 1000.,
            if channels.get() == 1 { "mono" } else { tr("estéreo") },
            if device_rate == rate { format!("  ·  {}", tr("taxa original")) } else { String::new() }
        );
        self.player = Some(player);
        self.secs = secs;
        self.started += 1;
        let mut n = self.now.lock().unwrap();
        n.listening = self.listening.clone();
        n.path = Some(path);
        n.index = self.at;
        #[cfg(feature = "roteiro")]
        {
            n.track_gain = self.track_gain;
        }
        n.detail = detail;
        n.started = self.started;
        n.error = None;
        Ok(())
    }
    fn gain(&self) -> f32 {
        // O ouvido percebe volume em curva, não em linha reta.
        if self.mute { 0. } else { self.volume * self.volume * self.hush }
    }
    /// Inicia a faixa atual e pula as que não abrem, sem girar para sempre.
    fn start(&mut self) {
        let mut last = String::new();
        for _ in 0..self.order.len().min(25) {
            match self.load(0., true, false) {
                Ok(()) => {
                    if !last.is_empty() {
                        self.now.lock().unwrap().error = Some(last)
                    }
                    return;
                }
                Err(e) => {
                    let name = self.order.get(self.at).and_then(|i| self.queue.get(*i)).map(|p| tags::stem(p)).unwrap_or_default();
                    last = format!("{name}: {e}");
                    if self.out.is_none() || self.at + 1 >= self.order.len() {
                        break;
                    }
                    self.at += 1
                }
            }
        }
        self.player = None;
        self.old = None;
        self.now.lock().unwrap().error = Some(last)
    }
    /// Quanto a mistura já andou, de 0 a 1. Segue a música nova: em pausa, espera junto.
    fn blend(&self) -> f32 {
        (self.pos() / self.fade.max(0.1)).clamp(0., 1.)
    }
    /// Põe o volume certo em quem está tocando.
    fn level(&mut self) {
        let (gain, k) = (self.gain(), self.blend() * std::f32::consts::FRAC_PI_2);
        if self.blend() >= 1. || self.old.as_ref().is_some_and(|o| o.empty() && !o.is_paused()) {
            self.old = None
        }
        if let Some(o) = &self.old {
            o.set_volume(gain * k.cos())
        }
        if let Some(p) = &self.player {
            p.set_volume(if self.old.is_some() { gain * k.sin() } else { gain })
        }
    }
    /// Está na hora de começar a próxima por cima desta.
    fn crossing(&mut self) -> bool {
        let next = if self.at + 1 < self.order.len() { self.at + 1 } else { 0 };
        let more = next > 0 || self.repeat == Repeat::All && self.order.len() > 1;
        if self.neighbor!=0 || self.fade <= 0. || self.last || self.old.is_some() || !more || self.repeat == Repeat::One || self.apart == self.started || self.secs < self.fade * 2. + 2. || self.secs - self.pos() > self.fade {
            return false;
        }
        // Na taxa original, só dá para misturar músicas da mesma taxa.
        let rate = |p: &Path| decode(p).ok().map(|s| s.sample_rate().get());
        let fits = !self.original || {
            let now = self.out.as_ref().map(|o| o.1);
            // Embaralhada, a volta ao começo sorteia outra música: não dá para conferir antes.
            (next > 0 || !self.shuffle) && self.order.get(next).and_then(|i| rate(&self.queue[*i])) == now
        };
        if !fits {
            self.apart = self.started
        }
        fits
    }
    fn step(&mut self, forward: bool, auto: bool) {
        if self.order.is_empty() {
            return;
        }
        if !forward {
            if self.pos() > 4. || self.at == 0 {
                return self.seek(0.);
            }
            self.at -= 1
        } else if auto && self.repeat == Repeat::One {
        } else if self.at + 1 < self.order.len() {
            self.at += 1
        } else if self.repeat == Repeat::All || !auto {
            let n = self.random(self.queue.len());
            self.reorder(if self.shuffle { n } else { 0 })
        } else {
            // Fim da fila: fica pronta para tocar de novo desde o começo.
            self.at = 0;
            self.old = None;
            if let Err(e) = self.load(0., false, false) {
                self.player = None;
                self.now.lock().unwrap().error = Some(e)
            }
            return;
        }
        self.start()
    }
    fn pos(&self) -> f32 {
        self.player.as_ref().map_or(0., |p| self.base + p.get_pos().as_secs_f32())
    }
    fn seek(&mut self, t: f32) {
        if self.player.is_none() || !t.is_finite() {
            return;
        }
        let play = self.player.as_ref().is_some_and(|p| !p.is_paused());
        let t = t.clamp(0., (self.secs - 0.2).max(0.));
        // Recarregar evita os decodificadores que não sabem voltar no meio da leitura.
        if let Err(e) = self.load(t, play, true) {
            self.now.lock().unwrap().error = Some(e)
        } else {
            self.started -= 1;
            self.now.lock().unwrap().started = self.started
        }
    }
    fn run(&mut self, cmd: Cmd) {
        // Escolher outra música ou outro ponto encerra a mistura na hora.
        if matches!(cmd, Cmd::Play(..) | Cmd::Jump(_) | Cmd::Next | Cmd::Prev | Cmd::Seek(_) | Cmd::Output(..)) {
            self.old = None
        }
        match cmd {
            Cmd::Neighbor(path,token) => {
                self.run(Cmd::Play(vec![path],0));
                if self.player.is_none(){ self.now.lock().unwrap().neighbor_done=token; }
                else {self.neighbor=token;}
            }
            Cmd::Play(q, i) => {
                self.neighbor=0;
                if q.is_empty() {
                    return;
                }
                if self.normalize {
                    self.analysis.queue(q.clone())
                }
                self.queue = q;
                self.reorder(i.min(self.queue.len() - 1));
                self.start()
            }
            Cmd::Jump(i) => {
                if i < self.order.len() {
                    self.at = i;
                    self.start()
                }
            }
            Cmd::Enqueue(p, next) => {
                let empty = self.queue.is_empty();
                self.queue.push(p);
                let id = self.queue.len() - 1;
                let place = if next && !empty { self.at + 1 } else { self.order.len() };
                self.order.insert(place, id);
                if empty {
                    self.at = 0;
                    self.start()
                }
            }
            Cmd::Toggle => match &self.player {
                Some(p) if p.is_paused() => p.play(),
                Some(p) => p.pause(),
                None if !self.queue.is_empty() => self.start(),
                None => {}
            },
            Cmd::Pause => {
                if let Some(p) = &self.player {
                    p.pause()
                }
            }
            Cmd::Resume => {
                if let Some(p) = &self.player {
                    p.play()
                }
            }
            Cmd::Fade(s) => self.fade = if s.is_finite() { s.clamp(0., 12.) } else { 0. },
            Cmd::Hush(k) => {
                self.hush = k.clamp(0., 1.);
                self.level()
            }
            Cmd::Last(on) => self.last = on,
            Cmd::Next => self.step(true, false),
            Cmd::Prev => self.step(false, false),
            Cmd::Seek(t) => self.seek(t),
            Cmd::Finish(done) => {
                self.listening.retire();
                self.history.finish();
                self.analysis.finish(done)
            }
            Cmd::Analyze(paths) => self.analysis.queue(paths),
            Cmd::Normalize(on) => {
                if self.normalize != on {
                    self.normalize = on;
                    self.analysis.enable(on);
                    let play = self.player.as_ref().map(|p| !p.is_paused());
                    let pos = self.pos();
                    self.old = None;
                    self.player = None;
                    self.bus = None;
                    self.out = None;
                    if let Some(playing) = play {
                        if let Some(path) = self.order.get(self.at).and_then(|i| self.queue.get(*i)) {
                            self.track_gain = if on { self.analysis.start(path) } else { 1. }
                        }
                        if let Err(e) = self.load(pos, playing, true) {
                            self.now.lock().unwrap().error = Some(e)
                        } else {
                            self.started -= 1;
                            self.now.lock().unwrap().started = self.started
                        }
                    }
                }
            }
            Cmd::Volume(v) => {
                self.volume = v.clamp(0., 1.);
                self.level()
            }
            Cmd::Shuffle(on) => {
                self.shuffle = on;
                if let Some(cur) = self.order.get(self.at).copied() {
                    self.reorder(cur)
                }
            }
            Cmd::Repeat(r) => self.repeat = r,
            Cmd::Output(name, original) => {
                self.device = name;
                self.original = original;
                if self.player.is_some() {
                    let t = self.pos();
                    self.seek(t)
                }
            }
        }
        // A que está saindo acompanha a pausa da que entrou.
        if let (Some(p), Some(o)) = (&self.player, &self.old)
            && p.is_paused() != o.is_paused()
        {
            if p.is_paused() { o.pause() } else { o.play() }
        }
    }
    fn publish(&self, news: bool) {
        let mut n = self.now.lock().unwrap();
        n.playing = self.player.as_ref().is_some_and(|p| !p.is_paused() && !p.empty());
        n.pos = self.pos().min(if self.secs > 0. { self.secs } else { f32::MAX });
        n.secs = self.secs;
        n.mixing = self.old.is_some();
        n.last = self.last;
        // Comparar a fila inteira só faz sentido depois de um comando ou troca de faixa.
        if news && (n.queue.len() != self.order.len() || !n.queue.iter().zip(&self.order).all(|(a, i)| *a == self.queue[*i])) {
            n.queue = Arc::new(self.order.iter().map(|i| self.queue[*i].clone()).collect())
        }
        n.index = self.at
    }
    fn main(mut self, rx: Receiver<Cmd>) {
        loop {
            let live = self.player.as_ref().is_some_and(|p| !p.is_paused());
            let cmd = if live {
                match rx.recv_timeout(Duration::from_millis(if self.old.is_some() { 15 } else { 60 })) {
                    Ok(c) => Some(c),
                    Err(mpsc::RecvTimeoutError::Timeout) => None,
                    Err(_) => return,
                }
            } else {
                match rx.recv() {
                    Ok(c) => Some(c),
                    Err(_) => return,
                }
            };
            let mut news = cmd.is_some();
            if let Some(c) = cmd {
                self.run(c)
            } else if self.broken.load(Relaxed) {
                // Fone desconectado: continua na saída que sobrou, em pausa.
                self.device.clear();
                let t = self.pos();
                if let Err(e) = self.load(t, false, true) {
                    self.player = None;
                    self.now.lock().unwrap().error = Some(e)
                } else {
                    self.now.lock().unwrap().error = Some(tr("A saída de som mudou. A música ficou em pausa.").into())
                }
                news = true
            } else if self.player.as_ref().is_some_and(|p| p.empty()) {
                self.old = None;
                if self.neighbor!=0 && !self.last {
                    self.player=None;
                    self.now.lock().unwrap().neighbor_done=std::mem::take(&mut self.neighbor);
                } else if std::mem::take(&mut self.last) {
                    self.neighbor=0;
                    // A pessoa pediu para parar aqui: a próxima fica pronta, em pausa.
                    self.at = (self.at + 1) % self.order.len().max(1);
                    if self.load(0., false, false).is_err() {
                        self.player = None
                    }
                } else {
                    self.step(true, true)
                }
                news = true
            } else if live && self.crossing() {
                self.old = self.player.take();
                self.step(true, true);
                news = true
            }
            if self.old.is_some() {
                self.level()
            }
            self.publish(news);
            if news {
                (self.wake)()
            }
        }
    }
}

impl Engine {
    /// `mute` serve aos testes: tudo funciona, sem som.
    pub fn new(mute: bool, cache: PathBuf, wake: impl Fn() + Send + Sync + 'static) -> Self {
        let wake: Wake = Arc::new(wake);
        #[cfg(feature = "roteiro")]
        let simulate = std::env::args_os().skip_while(|a| a != "--roteiro").nth(1).is_some_and(|a| a.to_string_lossy().split(';').any(|s| s.starts_with("planeta:")));
        #[cfg(not(feature = "roteiro"))]
        let simulate = false;
        let history = History::new(cache.with_file_name("planetas"), simulate, wake.clone());
        let (tx, rx) = mpsc::channel();
        let now = Arc::new(Mutex::new(Now::default()));
        let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos() as u64 | 1;
        let loud = Loud::default();
        let level = loud.clone();
        let eq = Eq::default();
        let bands = eq.clone();
        let shared = now.clone();
        std::thread::Builder::new()
            .name("som".into())
            .spawn(move || {
                Core {
                    loud: level,
                    eq: bands,
                    now: shared,
                    wake,
                    history,
                    listening: Default::default(),
                    queue: vec![],
                    order: vec![],
                    at: 0,
                    shuffle: false,
                    repeat: Repeat::Off,
                    volume: 0.6,
                    mute,
                    normalize: false,
                    bus: None,
                    analysis: crate::volume::Volume::new(cache),
                    track_gain: 1.,
                    device: String::new(),
                    original: false,
                    out: None,
                    player: None,
                    old: None,
                    fade: 0.,
                    hush: 1.,
                    last: false,
                    neighbor: 0,
                    apart: 0,
                    base: 0.,
                    secs: 0.,
                    broken: Default::default(),
                    seed,
                    started: 0,
                }
                .main(rx)
            })
            .expect("thread de som");
        Self { loud, eq, tx, now }
    }
    pub fn send(&self, c: Cmd) {
        let _ = self.tx.send(c);
    }
    /// Na saída, guarda as análises já prontas sem esperar por um disco que ficou indisponível.
    pub fn finish(&self) {
        let (tx, rx) = mpsc::channel();
        self.send(Cmd::Finish(tx));
        let _ = rx.recv_timeout(Duration::from_millis(750));
    }
    pub fn sender(&self) -> Sender<Cmd> {
        self.tx.clone()
    }
    pub fn now(&self) -> Now {
        #[cfg(feature = "roteiro")]
        if let Some(f) = &*FILM.lock().unwrap() {
            return Now { pos: f.pos, playing: true, ..self.now.lock().unwrap().clone() };
        }
        self.now.lock().unwrap().clone()
    }
    pub fn take_error(&self) -> Option<String> {
        self.now.lock().unwrap().error.take()
    }
}
