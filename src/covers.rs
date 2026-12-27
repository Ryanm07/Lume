//! Capas: primeiro o arquivo, depois a pasta e, só com permissão, a internet.
use crate::tags;
use egui::{Color32, ColorImage, Context, TextureHandle, TextureOptions};
use std::{
    collections::HashMap,
    hash::{DefaultHasher, Hash, Hasher},
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering::Relaxed},
        mpsc::{self, Receiver, Sender},
    },
    time::{Duration, Instant},
};

#[derive(Clone, Default)]
pub struct Ask {
    pub path: PathBuf,
    pub modified: u64,
    pub artist: String,
    pub album: String,
    pub title: String,
    /// Capa do YouTube Music, em vez de um arquivo.
    pub url: String,
}
struct Job {
    key: u64,
    big: bool,
    ask: Ask,
}
struct Done {
    key: u64,
    big: bool,
    image: Option<(ColorImage, Color32, Soft)>,
}
/// A capa em 24 por 24 pontos, para os fundos e desenhos feitos dela.
pub type Soft = Arc<Vec<Color32>>;
pub const DOTS: usize = 24;
#[derive(Clone)]
pub struct Cover {
    pub tex: TextureHandle,
    pub tint: Color32,
    pub soft: Soft,
}
enum State {
    Waiting,
    Missing,
    Ready(Cover),
}
pub struct Covers {
    map: HashMap<(u64, bool), (State, u64)>,
    tx: Sender<Job>,
    web: Sender<Job>,
    rx: Receiver<Done>,
    frame: u64,
    pub online: Arc<AtomicBool>,
}

const SMALL: u32 = 256;
const BIG: u32 = 720;
const KEEP: usize = 170;

/// Músicas do mesmo álbum e pasta compartilham a capa, para não ler tudo de novo.
fn key(a: &Ask) -> u64 {
    let mut h = DefaultHasher::new();
    if !a.url.is_empty() {
        a.url.hash(&mut h)
    } else if a.album.is_empty() {
        (&a.path, a.modified).hash(&mut h)
    } else {
        (a.path.parent(), &a.album).hash(&mut h)
    }
    h.finish()
}

fn decode_raw(bytes: &[u8]) -> Option<image::DynamicImage> {
    let mut r = image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format().ok()?;
    let mut limits = image::Limits::default();
    limits.max_alloc = Some(200 * 1024 * 1024);
    limits.max_image_width = Some(8000);
    limits.max_image_height = Some(8000);
    r.limits(limits);
    r.decode().ok()
}
fn square(im: image::DynamicImage, side: u32) -> image::RgbaImage {
    let s = im.width().min(im.height());
    let im = im.crop_imm((im.width() - s) / 2, (im.height() - s) / 2, s, s);
    if s > side { im.resize_exact(side, side, image::imageops::FilterType::Triangle) } else { im }.to_rgba8()
}
pub fn decode(bytes: &[u8], side: u32) -> Option<image::RgbaImage> {
    Some(square(decode_raw(bytes)?, side))
}

/// Cor viva da capa, usada para iluminar a janela.
pub fn tint(im: &image::RgbaImage) -> Color32 {
    let (mut sum, mut total) = ([0f32; 3], 0f32);
    for p in im.pixels().step_by(37) {
        let [r, g, b, _] = p.0.map(f32::from);
        let (hi, lo) = (r.max(g).max(b), r.min(g).min(b));
        let weight = ((hi - lo) / 255.).powi(2) * (hi / 255.) + 0.0005;
        for (s, c) in sum.iter_mut().zip([r, g, b]) {
            *s += c * weight
        }
        total += weight
    }
    let c = sum.map(|x| x / total.max(0.0001));
    // Clareia cores muito escuras para que ainda iluminem.
    let hi = c[0].max(c[1]).max(c[2]).max(1.);
    let k = (190. / hi).clamp(0.8, 3.);
    let [r, g, b] = c.map(|x| (x * k).min(255.) as u8);
    Color32::from_rgb(r, g, b)
}

pub fn soft(im: &image::RgbaImage) -> Soft {
    let n = DOTS as u32;
    Arc::new(image::imageops::resize(im, n, n, image::imageops::FilterType::Triangle).pixels().map(|p| Color32::from_rgb(p.0[0], p.0[1], p.0[2])).collect())
}
fn ready(im: &image::RgbaImage) -> (ColorImage, Color32, Soft) {
    (color_image(im), tint(im), soft(im))
}
/// Imagem de fundo escolhida pela pessoa, no máximo com 1600 pontos de lado.
pub fn wallpaper(p: &Path) -> Option<(ColorImage, Soft)> {
    (std::fs::metadata(p).ok()?.len() < 60_000_000).then_some(())?;
    let im = decode_raw(&std::fs::read(p).ok()?)?;
    let im = if im.width().max(im.height()) > 1600 { im.resize(1600, 1600, image::imageops::FilterType::Triangle) } else { im }.to_rgba8();
    Some((color_image(&im), soft(&im)))
}

fn color_image(im: &image::RgbaImage) -> ColorImage {
    ColorImage::from_rgba_unmultiplied([im.width() as usize, im.height() as usize], im.as_raw())
}
pub fn picture(bytes: &[u8]) -> Option<(ColorImage, Color32, Soft)> {
    Some(ready(&decode(bytes, SMALL * 2)?))
}

fn local(a: &Ask, big: bool) -> Option<image::RgbaImage> {
    let side = if big { BIG } else { SMALL };
    let embedded = std::panic::catch_unwind(|| tags::embedded_cover(&a.path)).ok().flatten();
    embedded.and_then(|b| decode(&b, side)).or_else(|| {
        let p = tags::folder_cover(&a.path)?;
        (std::fs::metadata(&p).ok()?.len() < 30_000_000).then_some(())?;
        decode(&std::fs::read(p).ok()?, side)
    })
}

/// Capas do YouTube Music: só dos servidores de imagem do Google, sem cookies e sem login.
mod remote {
    use super::*;
    pub fn trusted(url: &str) -> bool {
        let host = url.strip_prefix("https://").and_then(|x| x.split('/').next()).unwrap_or_default();
        host == "i.ytimg.com" || [".googleusercontent.com", ".ggpht.com"].iter().any(|x| host.ends_with(x) && host.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-'))
    }
    /// Pede a imagem no tamanho certo, quando o servidor aceita.
    pub fn sized(url: &str, side: u32) -> String {
        match url.rsplit_once('=') {
            Some((base, size)) if !url.contains("ytimg.com") && size.starts_with(['w', 's', 'h']) => format!("{base}=w{side}-h{side}-l90-rj"),
            _ => url.to_owned(),
        }
    }
    pub fn fetch(http: &reqwest::blocking::Client, url: &str, side: u32) -> Option<image::RgbaImage> {
        if !trusted(url) {
            return None;
        }
        let get = || http.get(sized(url, side)).send().ok()?.error_for_status().ok().filter(|r| r.content_length().unwrap_or(0) < 8_000_000)?.bytes().ok();
        let bytes = get().or_else(|| {
            std::thread::sleep(Duration::from_millis(900));
            get()
        })?;
        let im = decode_raw(&bytes)?;
        // Miniaturas 4:3 de vídeo têm faixas pretas em cima e embaixo.
        let bars = url.contains("ytimg.com") && im.width() * 3 == im.height() * 4;
        let im = if bars { im.crop_imm(0, im.height() / 8, im.width(), im.height() * 3 / 4) } else { im };
        Some(square(im, side))
    }
}

mod online {
    use super::*;
    // Quem mantém o projeto pode acrescentar um contato aqui ao publicar.
    const AGENT: &str = concat!("Lume/", env!("CARGO_PKG_VERSION"));

    fn client() -> Option<reqwest::blocking::Client> {
        // As imagens do Cover Art Archive ficam no archive.org, então há redirecionamento.
        let policy = reqwest::redirect::Policy::custom(|a| {
            let ok = a.url().scheme() == "https" && a.url().host_str().is_some_and(|h| h == "archive.org" || h.ends_with(".archive.org") || h == "coverartarchive.org");
            if ok && a.previous().len() < 6 { a.follow() } else { a.stop() }
        });
        reqwest::blocking::Client::builder().user_agent(AGENT).https_only(true).redirect(policy).timeout(Duration::from_secs(20)).build().ok()
    }
    fn quote(s: &str) -> String {
        s.chars().filter(|c| !matches!(c, '"' | '\\')).take(120).collect()
    }
    /// `Err` é falha de rede: vale tentar outro dia. `Ok(None)` é que não existe.
    pub fn fetch(a: &Ask, last: &mut Option<Instant>) -> Result<Option<Vec<u8>>, ()> {
        let http = client().ok_or(())?;
        let (kind, what) = if a.album.is_empty() { ("recording", &a.title) } else { ("release", &a.album) };
        if a.artist.is_empty() || what.is_empty() {
            return Ok(None);
        }
        let query = format!("{kind}:\"{}\" AND artist:\"{}\"", quote(what), quote(&a.artist));
        let mut answer = None;
        for wait in [0, 2, 5] {
            std::thread::sleep(Duration::from_secs(wait));
            // O MusicBrainz pede no máximo uma consulta por segundo.
            if let Some(t) = last {
                std::thread::sleep(Duration::from_millis(1100).saturating_sub(t.elapsed()))
            }
            *last = Some(Instant::now());
            let r = http.get(format!("https://musicbrainz.org/ws/2/{kind}/")).query(&[("query", query.as_str()), ("fmt", "json"), ("limit", "4")]).send().map_err(|_| ())?;
            // 503 é o pedido deles para esperar um pouco.
            if r.status().as_u16() != 503 {
                answer = Some(r);
                break;
            }
        }
        let v: serde_json::Value = answer.ok_or(())?.error_for_status().and_then(|r| r.json()).map_err(|_| ())?;
        let good = v[format!("{kind}s")].as_array().cloned().unwrap_or_default().into_iter().filter(|x| x["score"].as_u64().unwrap_or(0) >= 90);
        let releases: Vec<serde_json::Value> = if kind == "release" { good.collect() } else { good.flat_map(|r| r["releases"].as_array().cloned().unwrap_or_default()).collect() };
        // A capa do grupo é a principal do álbum; a de um lançamento pode ser de edição especial.
        let mut ids: Vec<(&str, String)> = vec![];
        for (kind, pick) in [("release-group", true), ("release", false)] {
            for r in &releases {
                let id = if pick { &r["release-group"]["id"] } else { &r["id"] };
                if let Some(id) = id.as_str().map(|x| (kind, x.to_owned()))
                    && !ids.contains(&id)
                {
                    ids.push(id)
                }
            }
        }
        for (kind, id) in ids.iter().filter(|(_, id)| id.len() == 36 && id.chars().all(|c| c.is_ascii_hexdigit() || c == '-')).take(4) {
            let r = http.get(format!("https://coverartarchive.org/{kind}/{id}/front-500")).send().map_err(|_| ())?;
            if r.status().is_success() && r.content_length().unwrap_or(0) < 10_000_000 {
                return Ok(r.bytes().ok().map(|b| b.to_vec()));
            }
        }
        Ok(None)
    }
}

fn save(path: &Path, im: &image::RgbaImage) {
    let rgb = image::DynamicImage::ImageRgba8(im.clone()).to_rgb8();
    let mut out = std::io::Cursor::new(vec![]);
    if image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 88).encode_image(&rgb).is_ok() {
        let tmp = path.with_extension(format!("{:?}.tmp", std::thread::current().id()).replace(['(', ')'], ""));
        let _ = std::fs::write(&tmp, out.into_inner()).and_then(|_| std::fs::rename(tmp, path));
    }
}

impl Covers {
    pub fn new(dir: PathBuf, ctx: Context) -> Self {
        let (tx, jobs) = mpsc::channel::<Job>();
        let (done, rx) = mpsc::channel::<Done>();
        let (net_tx, net_rx) = mpsc::channel::<Job>();
        let jobs = Arc::new(Mutex::new(jobs));
        let online = Arc::new(AtomicBool::new(false));
        let _ = std::fs::create_dir_all(&dir);
        let file = |dir: &Path, key: u64, big: bool, net: bool| dir.join(format!("{key:016x}{}{}.jpg", if net { "n" } else { "" }, if big { "g" } else { "" }));
        for _ in 0..3 {
            let (jobs, done, ctx, dir, net, allowed) = (jobs.clone(), done.clone(), ctx.clone(), dir.clone(), net_tx.clone(), online.clone());
            std::thread::spawn(move || {
                loop {
                    let Ok(j) = jobs.lock().unwrap().recv() else { return };
                    let cached = file(&dir, j.key, j.big, false);
                    let from_net = file(&dir, j.key, true, true);
                    let fresh = std::fs::read(&cached).ok().and_then(|b| decode(&b, BIG));
                    let im = fresh.or_else(|| {
                        let im = local(&j.ask, j.big)?;
                        save(&cached, &im);
                        Some(im)
                    });
                    let im = im.or_else(|| decode(&std::fs::read(&from_net).ok()?, if j.big { BIG } else { SMALL }));
                    if im.is_none() && allowed.load(Relaxed) {
                        let _ = net.send(j);
                        continue;
                    }
                    let _ = done.send(Done { key: j.key, big: j.big, image: im.map(|im| ready(&im)) });
                    ctx.request_repaint()
                }
            });
        }
        let (web, web_rx) = mpsc::channel::<Job>();
        let web_rx = Arc::new(Mutex::new(web_rx));
        for _ in 0..4 {
            let (jobs, done, ctx) = (web_rx.clone(), done.clone(), ctx.clone());
            std::thread::spawn(move || {
                let mut http = None;
                loop {
                    let Ok(j) = jobs.lock().unwrap().recv() else { return };
                    if http.is_none() {
                        let none = reqwest::redirect::Policy::none();
                        http = reqwest::blocking::Client::builder().user_agent(concat!("Lume/", env!("CARGO_PKG_VERSION"))).https_only(true).redirect(none).timeout(Duration::from_secs(15)).build().ok()
                    }
                    let im = http.as_ref().and_then(|h| remote::fetch(h, &j.ask.url, if j.big { BIG } else { SMALL }));
                    let _ = done.send(Done { key: j.key, big: j.big, image: im.map(|im| ready(&im)) });
                    ctx.request_repaint()
                }
            });
        }
        let allowed = online.clone();
        std::thread::spawn(move || {
            let mut last = None;
            // O que falhou por causa da rede volta depois, sem atrapalhar os outros.
            let mut later: std::collections::VecDeque<(Job, u8)> = Default::default();
            loop {
                let (j, tries) = if later.is_empty() {
                    match net_rx.recv() {
                        Ok(j) => (j, 0),
                        Err(_) => return,
                    }
                } else {
                    match net_rx.recv_timeout(Duration::from_secs(20)) {
                        Ok(j) => (j, 0),
                        Err(mpsc::RecvTimeoutError::Timeout) => later.pop_front().unwrap(),
                        Err(_) => return,
                    }
                };
                let path = file(&dir, j.key, true, true);
                let none = path.with_extension("nada");
                let tried = std::fs::metadata(&none).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|t| t < Duration::from_secs(14 * 86400));
                let mut im = std::fs::read(&path).ok().and_then(|b| decode(&b, BIG));
                if im.is_none() && !tried && allowed.load(Relaxed) {
                    match online::fetch(&j.ask, &mut last) {
                        Ok(found) => {
                            im = found.and_then(|b| decode(&b, BIG));
                            match &im {
                                Some(im) => save(&path, im),
                                None => {
                                    let _ = std::fs::write(&none, b"");
                                }
                            }
                        }
                        Err(()) if tries < 5 => later.push_back((Job { key: j.key, big: j.big, ask: j.ask.clone() }, tries + 1)),
                        Err(()) => {}
                    }
                }
                let im = im.map(|im| if j.big { im } else { image::imageops::resize(&im, SMALL, SMALL, image::imageops::FilterType::Triangle) });
                let _ = done.send(Done { key: j.key, big: j.big, image: im.map(|im| ready(&im)) });
                ctx.request_repaint()
            }
        });
        Self { map: HashMap::new(), tx, web, rx, frame: 0, online }
    }
    /// Depois de mudar a permissão, tenta de novo o que não tinha capa.
    pub fn retry(&mut self) {
        self.map.retain(|_, s| !matches!(s.0, State::Missing))
    }
    /// As imagens se perderam na placa de vídeo: carrega de novo as que aparecerem.
    pub fn reload(&mut self) {
        self.map.retain(|_, s| !matches!(s.0, State::Ready(_)))
    }
    /// Capa de um endereço do YouTube Music.
    /// Consulta apenas as miniaturas já exibidas pelo player.
    pub fn known_color(&self, url: &str) -> Option<[u8;3]> {
        if url.is_empty(){return None}
        let k=key(&Ask{url:url.into(),..Default::default()});
        [false,true].into_iter().find_map(|big| match &self.map.get(&(k,big))?.0 {
            State::Ready(c)=>Some([c.tint.r(),c.tint.g(),c.tint.b()]), _=>None
        })
    }
    pub fn url(&mut self, url: &str, big: bool) -> Option<Cover> {
        if url.is_empty() { None } else { self.get(&Ask { url: url.to_owned(), ..Default::default() }, big) }
    }
    pub fn begin(&mut self, ctx: &Context) {
        self.frame += 1;
        while let Ok(d) = self.rx.try_recv() {
            let state = match d.image {
                Some((im, tint, soft)) => State::Ready(Cover { tex: ctx.load_texture("capa", im, TextureOptions::LINEAR), tint, soft }),
                None => State::Missing,
            };
            self.map.insert((d.key, d.big), (state, self.frame));
        }
        let ready = |s: &(State, u64)| matches!(s.0, State::Ready(_));
        if self.map.values().filter(|s| ready(s)).count() > KEEP {
            let mut ages: Vec<u64> = self.map.values().filter(|s| ready(s)).map(|s| s.1).collect();
            ages.sort_unstable();
            let limit = ages[ages.len() - KEEP * 3 / 4].min(self.frame - 1);
            self.map.retain(|_, s| !ready(s) || s.1 > limit)
        }
    }
    pub fn get(&mut self, a: &Ask, big: bool) -> Option<Cover> {
        let k = key(a);
        let frame = self.frame;
        match self.map.get_mut(&(k, big)) {
            Some((s, seen)) => {
                *seen = frame;
                if let State::Ready(c) = s { Some(c.clone()) } else { None }
            }
            None => {
                self.map.insert((k, big), (State::Waiting, frame));
                let to = if a.url.is_empty() { &self.tx } else { &self.web };
                let _ = to.send(Job { key: k, big, ask: a.clone() });
                None
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::remote::*;
    #[test]
    fn image_hosts() {
        assert!(trusted("https://yt3.googleusercontent.com/a=w1-h1") && trusted("https://i.ytimg.com/vi/x/hq.jpg"));
        for u in ["http://i.ytimg.com/a", "https://falso.org/i.ytimg.com", "https://i.ytimg.com@falso.org/", "https://falsogoogleusercontent.com/", "https://a@b.ggpht.com/"] {
            assert!(!trusted(u), "{u}")
        }
        assert_eq!(sized("https://yt3.ggpht.com/abc=w60-h60-l90-rj", 256), "https://yt3.ggpht.com/abc=w256-h256-l90-rj");
        assert_eq!(sized("https://i.ytimg.com/vi/x/hq.jpg?sqp=ab", 256), "https://i.ytimg.com/vi/x/hq.jpg?sqp=ab");
    }
}
