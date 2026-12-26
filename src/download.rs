//! Baixar uma música com o yt-dlp da própria pessoa.
//! O Lume não baixa nada: abre o programa numa janela à vista, sem conta e sem cookies, e depois procura o arquivo pronto.
use crate::lang::{mark, tr};
use std::{
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

/// Um programa instalado: pelo caminho do Windows ou pelo winget.
fn find(exe: &str, package: &str) -> Option<PathBuf> {
    #[cfg(feature = "roteiro")]
    if std::env::var_os("LUME_SEM_YTDLP").is_some() {
        return None;
    }
    let path = std::env::var_os("PATH").unwrap_or_default();
    let winget = crate::scan::env_dir("LOCALAPPDATA").join("Microsoft\\WinGet");
    let dirs = std::env::split_paths(&path).chain([winget.join("Links")]).map(|d| d.join(exe)).filter(|p| p.is_absolute());
    dirs.into_iter().find(|p| p.is_file()).or_else(|| {
        let list = std::fs::read_dir(winget.join("Packages")).ok()?;
        list.flatten().filter(|d| d.file_name().to_string_lossy().starts_with(package)).find_map(|d| {
            let inside = std::fs::read_dir(d.path()).ok()?.flatten().map(|x| x.path().join("bin").join(exe));
            std::iter::once(d.path().join(exe)).chain(inside).find(|p| p.is_file())
        })
    })
}
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Tools {
    pub ytdlp: Option<PathBuf>,
    pub ffmpeg: Option<PathBuf>,
}
impl Tools {
    pub fn look() -> Self {
        Self { ytdlp: find("yt-dlp.exe", "yt-dlp.yt-dlp_"), ffmpeg: find("ffmpeg.exe", "yt-dlp.FFmpeg_").or_else(|| find("ffmpeg.exe", "Gyan.FFmpeg_")) }
    }
}

/// Um código de vídeo do YouTube, e nada além disso, pode entrar no comando.
pub fn valid(id: &str) -> bool {
    id.len() == 11 && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}
/// Opções do yt-dlp, num arquivo para não passar pelas regras de aspas e de % do Windows.
fn options(mp3: bool, ffmpeg: bool) -> String {
    let name = format!("-o \"%(artist,creator,uploader|{}).80s - %(track,title).120s.%(ext)s\"", tr("Sem artista|cmd"));
    let mut o = vec!["# Escrito pelo Lume a cada download.", "--no-playlist", "--no-cookies", "--no-cookies-from-browser", "--windows-filenames", "--no-overwrites", "--no-mtime", &name];
    match (ffmpeg, mp3) {
        (true, true) => o.extend(["-f \"bestaudio/best\"", "-x", "--audio-format mp3", "--audio-quality 0"]),
        (true, false) => o.extend(["-f \"bestaudio[ext=m4a]/bestaudio/best\"", "-x", "--audio-format m4a"]),
        // Sem o ffmpeg não há como converter: só serve o que o Lume já toca.
        _ => o.push("-f \"bestaudio[ext=m4a]\""),
    }
    if ffmpeg {
        o.extend(["--embed-metadata", "--embed-thumbnail", "--convert-thumbnails jpg", "--ppa \"ThumbnailsConvertor+ffmpeg_o:-c:v mjpeg -vf crop=ih\""])
    }
    o.join("\n") + "\n"
}
/// O que vai para o `cmd`. Só caminhos do PC, opções fixas e o código do vídeo.
fn line(tools: &Tools, conf: &Path, done: &Path, url: &str) -> Option<String> {
    let q = |p: &Path| {
        let s = p.to_string_lossy();
        (!s.contains(['%', '"', '\r', '\n'])).then(|| format!("\"{s}\""))
    };
    let mut s = format!("{} --ignore-config --config-locations {}", q(tools.ytdlp.as_ref()?)?, q(conf)?);
    if let Some(f) = &tools.ffmpeg {
        s += &format!(" --ffmpeg-location {}", q(f)?)
    }
    s += &format!(" --print-to-file after_move:filepath {} \"{url}\"", q(done)?);
    Some(format!(
        "/d /k \"title Lume: {} & {s} && (echo. & echo {}) || (echo. & echo {} & echo {} & echo {})\"",
        tr("baixando|cmd"),
        tr("Pronto. A musica ja aparece no Lume. Pode fechar esta janela.|cmd"),
        tr("Nao deu certo. O motivo esta na mensagem acima.|cmd"),
        tr("Se o YouTube pediu para confirmar que voce nao e um robo, tente outra hora.|cmd"),
        tr("Nao entregue seus cookies nem a sua conta ao yt-dlp: ela pode ser bloqueada.|cmd")
    ))
}

pub struct Downloads {
    dir: PathBuf,
    /// Até onde a lista de arquivos prontos já foi lida, e até quando vale esperar mais.
    seen: usize,
    until: Option<Instant>,
    looked: Instant,
}
impl Downloads {
    pub fn new(dir: PathBuf) -> Self {
        Self { dir, seen: 0, until: None, looked: Instant::now() }
    }
    fn done(&self) -> PathBuf {
        self.dir.join("baixadas.txt")
    }
    pub fn start(&mut self, tools: &Tools, video: &str, to: &Path, mp3: bool) -> Result<(), &'static str> {
        if !valid(video) {
            return Err(mark("Essa música não tem um endereço que dê para baixar"));
        }
        std::fs::create_dir_all(to).map_err(|_| mark("Não consegui criar a pasta dos downloads"))?;
        let conf = self.dir.join("baixar.conf");
        std::fs::create_dir_all(&self.dir).and_then(|_| std::fs::write(&conf, options(mp3, tools.ffmpeg.is_some()))).map_err(|_| mark("Não consegui preparar o download"))?;
        let cmd = line(tools, &conf, &self.done(), &format!("https://music.youtube.com/watch?v={video}")).ok_or(mark("O yt-dlp está numa pasta que o Lume não consegue usar"))?;
        if self.until.is_none() {
            self.seen = std::fs::read(self.done()).map_or(0, |b| b.len())
        }
        self.until = Some(Instant::now() + Duration::from_secs(1800));
        if cfg!(feature = "roteiro") && std::env::var_os("LUME_BAIXA").is_none() {
            // Nos testes nenhuma janela abre.
            eprintln!("baixar em {}: cmd {cmd}", to.display());
            return Ok(());
        }
        console(&cmd, to).ok_or(mark("O Windows não abriu a janela do download"))
    }
    pub fn waiting(&self) -> bool {
        self.until.is_some()
    }
    /// Arquivos que ficaram prontos desde a última vez.
    pub fn arrived(&mut self) -> Vec<PathBuf> {
        if self.until.is_none() || self.looked.elapsed() < Duration::from_secs(2) {
            return vec![];
        }
        self.looked = Instant::now();
        if self.until.is_some_and(|t| t < Instant::now()) {
            self.until = None
        }
        let all = std::fs::read(self.done()).unwrap_or_default();
        let new = all.get(self.seen..).unwrap_or_default();
        // Só linhas completas.
        let Some(end) = new.iter().rposition(|b| *b == b'\n') else { return vec![] };
        self.seen += end + 1;
        String::from_utf8_lossy(&new[..end]).lines().map(|l| PathBuf::from(l.trim())).filter(|p| p.is_file()).collect()
    }
}
/// Abre o CMD numa janela própria, sem herdar nada do Lume: tudo o que ele escreve aparece nela.
fn console(args: &str, dir: &Path) -> Option<()> {
    use windows::{
        Win32::{Foundation::CloseHandle, System::Threading::*},
        core::{HSTRING, PWSTR},
    };
    // O caminho completo, para nunca abrir um cmd.exe de outra pasta.
    let exe = PathBuf::from(std::env::var_os("SystemRoot")?).join("System32\\cmd.exe");
    let mut line: Vec<u16> = format!("\"{}\" {args}\0", exe.display()).encode_utf16().collect();
    let info = STARTUPINFOW { cb: size_of::<STARTUPINFOW>() as u32, ..Default::default() };
    let mut made = PROCESS_INFORMATION::default();
    unsafe {
        CreateProcessW(&HSTRING::from(exe.as_path()), Some(PWSTR(line.as_mut_ptr())), None, None, false, CREATE_NEW_CONSOLE, None, &HSTRING::from(dir), &info, &mut made).ok()?;
        let _ = CloseHandle(made.hThread);
        let _ = CloseHandle(made.hProcess);
    }
    Some(())
}
/// Abre o instalador do Windows, também à vista.
pub fn install() {
    if cfg!(feature = "roteiro") {
        return eprintln!("instalar yt-dlp");
    }
    let home = std::env::var_os("USERPROFILE").map(PathBuf::from).unwrap_or_default();
    let _ = console("/d /k \"title Lume: yt-dlp & winget install --id yt-dlp.yt-dlp -e\"", &home);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{os::windows::process::CommandExt, process::Command};
    #[test]
    fn only_a_video_code_enters_the_command() {
        assert!(valid("T1Cg5Rg-Eao") && valid("-abcdefghi_"));
        for id in ["", "curto", "T1Cg5Rg-Eao1", "T1Cg5Rg&Eao", "T1Cg5Rg Eao", "T1Cg5Rg\"Eao", "%PATH%aaaaa", "ação1234567"] {
            assert!(!valid(id), "{id}")
        }
        let t = Tools { ytdlp: Some("C:\\a b\\yt-dlp.exe".into()), ffmpeg: None };
        let l = line(&t, Path::new("C:\\p\\baixar.conf"), Path::new("C:\\p\\b.txt"), "https://music.youtube.com/watch?v=T1Cg5Rg-Eao").unwrap();
        assert!(l.contains("\"C:\\a b\\yt-dlp.exe\" --ignore-config --config-locations \"C:\\p\\baixar.conf\""));
        assert!(line(&Tools { ytdlp: Some("C:\\%x%\\y.exe".into()), ffmpeg: None }, Path::new("a"), Path::new("b"), "").is_none());
        for (mp3, ff) in [(true, true), (true, false), (false, true), (false, false)] {
            let o = options(mp3, ff);
            assert!(o.contains("--no-cookies-from-browser") && !o.contains("--cookies") && o.contains("--audio-format") == ff)
        }
    }
    /// Roda a linha de verdade, com o yt-dlp deste PC, contra um arquivo servido aqui mesmo.
    /// LUME_LOCAL = endereço do arquivo de teste.
    #[test]
    #[ignore = "precisa do yt-dlp e de um servidor local"]
    fn the_whole_command_runs() {
        let url = std::env::var("LUME_LOCAL").unwrap();
        assert!(url.starts_with("http://127.0.0.1:"));
        let t = Tools::look();
        for mp3 in [false, true] {
            let dir = std::env::temp_dir().join(format!("lume baixar ção {} {mp3}", std::process::id()));
            let to = dir.join("Minhas músicas");
            std::fs::create_dir_all(&to).unwrap();
            let conf = dir.join("baixar.conf");
            std::fs::write(&conf, options(mp3, t.ffmpeg.is_some())).unwrap();
            let mut d = Downloads { until: Some(Instant::now() + Duration::from_secs(60)), looked: Instant::now() - Duration::from_secs(9), ..Downloads::new(dir.clone()) };
            let cmd = line(&t, &conf, &d.done(), &url).unwrap().replacen("/d /k", "/d /c", 1);
            let out = Command::new("cmd.exe").raw_arg(cmd).current_dir(&to).output().unwrap();
            let text = String::from_utf8_lossy(&out.stdout).into_owned() + &String::from_utf8_lossy(&out.stderr);
            assert!(text.contains("Pronto."), "{text}");
            let got = d.arrived();
            assert_eq!(got.len(), 1, "{text}");
            assert!(got[0].starts_with(&to) && got[0].extension().unwrap() == if mp3 { "mp3" } else { "m4a" }, "{got:?}");
            std::fs::remove_dir_all(&dir).unwrap()
        }
    }
}
