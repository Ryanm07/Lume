//! Uma tentativa por 24 horas, compartilhada pelo botão e pela consulta automática.
use crate::library;
use semver::Version;
use serde::{Deserialize, Serialize};
use std::{
    path::{Path, PathBuf},
    sync::mpsc::{self, Receiver},
    time::{Duration, SystemTime, UNIX_EPOCH},
};
const DAY: u64 = 86400;
const API: &str = "https://api.github.com/repos/Ryanm07/Lume/releases?per_page=100";
pub const PAGE: &str = "https://github.com/Ryanm07/Lume/releases";

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    draft: bool,
}
fn version(tag: &str) -> Option<Version> {
    let mut v = Version::parse(tag.strip_prefix('v').unwrap_or(tag)).ok()?;
    v.build = semver::BuildMetadata::EMPTY;
    Some(v)
}
fn latest(data: impl std::io::Read) -> Option<String> {
    let releases = serde_json::from_reader::<_, Vec<Release>>(data).ok()?;
    releases.into_iter().filter(|r| !r.draft).filter_map(|r| version(&r.tag_name)).max().map(|v| v.to_string())
}
fn check() -> Option<String> {
    use std::io::Read;
    let response =
        reqwest::blocking::Client::builder().https_only(true).user_agent("Lume").timeout(Duration::from_secs(10)).redirect(reqwest::redirect::Policy::none()).retry(reqwest::retry::never()).build().ok()?.get(API).send().ok()?.error_for_status().ok()?;
    if !response.status().is_success() {
        return None;
    }
    latest(response.take(8 * 1024 * 1024))
}
#[derive(Default, Serialize, Deserialize)]
struct Last {
    at: u64,
    version: Option<String>,
}
impl Last {
    fn wait(&self, now: u64) -> u64 {
        self.at.saturating_add(DAY).saturating_sub(now).min(DAY)
    }
}
pub struct Updates {
    file: PathBuf,
    last: Last,
    pending: Option<Receiver<Option<String>>>,
    manual: bool,
    announced: bool,
}
impl Updates {
    pub fn new(dir: &Path) -> Self {
        let file = dir.join("versoes.json");
        Self { last: library::load(&file).unwrap_or_default(), file, pending: None, manual: false, announced: false }
    }
    pub fn newer(&self) -> Option<&str> {
        let tag = self.last.version.as_deref()?;
        (version(tag)? > version(env!("CARGO_PKG_VERSION"))?).then_some(tag)
    }
    pub fn busy(&self) -> bool {
        self.pending.is_some()
    }
    pub fn request(&mut self) {
        self.manual = true
    }
    /// Devolve o aviso uma vez. Falhar não produz mensagem nem uma nova tentativa imediata.
    pub fn poll(&mut self, ctx: &egui::Context, auto: bool) -> Option<String> {
        use crate::lang::{tr, trf};
        if let Some(rx) = &self.pending {
            match rx.try_recv() {
                Err(mpsc::TryRecvError::Empty) => return None,
                other => self.last.version = other.ok().flatten(),
            }
            self.pending = None;
            let _ = library::store(&self.file, &self.last);
        }
        if !auto && !self.manual {
            return None;
        }
        let now = SystemTime::now().duration_since(UNIX_EPOCH).ok()?.as_secs();
        let left = self.last.wait(now);
        if left == 0 {
            // Reserva a tentativa antes de chamar a rede, mesmo se o aplicativo fechar logo depois.
            self.last = Last { at: now, version: None };
            self.announced = false;
            if library::store(&self.file, &self.last).is_err() {
                self.manual = false;
                return None;
            }
            let (tx, rx) = mpsc::channel();
            self.pending = Some(rx);
            let c = ctx.clone();
            std::thread::spawn(move || {
                let _ = tx.send(check());
                c.request_repaint()
            });
            return None;
        }
        if auto {
            ctx.request_repaint_after(Duration::from_secs(left))
        }
        let manual = std::mem::take(&mut self.manual);
        if !manual && self.announced {
            return None;
        }
        self.announced = true;
        if let Some(v) = self.newer() {
            Some(trf("Lume {} disponível em Ajustes > Sobre", &[&v]))
        } else if manual && self.last.version.is_some() {
            Some(tr("O Lume está atualizado").into())
        } else {
            None
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn comparison() {
        let tags = ["v1.2.2-beta", "v1.2.2", "v1.3.0-beta.2", "1.3.0-beta.10", "1.3.0", "1.10.0-beta"];
        for pair in tags.windows(2) {
            assert!(version(pair[0]).unwrap() < version(pair[1]).unwrap())
        }
        assert_eq!(version("1.3.0+win"), version("v1.3.0"));
        assert!(version("javascript:bad").is_none());
        let s = br#"[{"tag_name":"v1.3.1-beta","draft":false,"prerelease":true},{"tag_name":"v2.0.0","draft":true},{"tag_name":"v1.2.2","draft":false}]"#;
        assert_eq!(latest(&s[..]).as_deref(), Some("1.3.1-beta"));
        assert!(latest(&b"oops"[..]).is_none());
    }
    #[test]
    fn day_includes_manual_and_failed_attempts() {
        let last = Last { at: 100000, version: None };
        assert_eq!(last.wait(186399), 1);
        assert_eq!(last.wait(186400), 0);
        assert_eq!(last.wait(99999), DAY);
        let mut u = Updates { file: PathBuf::new(), last: Last { at: SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs(), version: Some("9.0.0-beta".into()) }, pending: None, manual: false, announced: false };
        let c = egui::Context::default();
        assert_eq!(u.poll(&c, false), None);
        u.request();
        assert!(u.poll(&c, false).unwrap().contains("9.0.0-beta"));
        assert!(!u.busy());
        u.last.version = None;
        u.request();
        assert_eq!(u.poll(&c, false), None);
        assert!(!u.busy())
    }
}
