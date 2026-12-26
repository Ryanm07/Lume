//! Mostra a música no perfil do Discord. Fala só com o Discord aberto neste PC, sem senha nem chave.
use serde_json::{Value, json};
use std::{
    fs::File,
    io::{Error, ErrorKind, Read, Write},
    sync::{
        Arc,
        atomic::{AtomicU8, Ordering::Relaxed},
        mpsc::{self, Receiver, RecvTimeoutError, Sender},
    },
    time::{Duration, Instant},
};

/// O que aparece no perfil. As horas são em segundos desde 1970.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Card {
    pub title: String,
    pub artist: String,
    pub art: String,
    pub start: u64,
    pub end: u64,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum State {
    Off,
    /// O Discord não está aberto.
    Closed,
    On,
    /// O Discord não aceitou o número.
    Refused,
}
enum Order {
    Show(String, Option<Card>),
    Stop,
}
#[derive(Default)]
pub struct Discord {
    tx: Option<Sender<Order>>,
    state: Arc<AtomicU8>,
    last: Option<(String, Option<Card>)>,
}
/// O Lume no Discord. É um número público, não é senha nem chave.
pub const APP: &str = "1586222580208238706";
/// Número público de um aplicativo do Discord.
pub fn valid(id: &str) -> bool {
    (17..=20).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_digit())
}
impl Discord {
    pub fn state(&self) -> State {
        [State::Off, State::Closed, State::On, State::Refused][self.state.load(Relaxed) as usize % 4]
    }
    /// Sem música, o perfil fica limpo. Só cria a conexão na primeira vez em que há o que mostrar.
    pub fn show(&mut self, id: &str, card: Option<Card>) {
        if !valid(id) {
            return self.stop();
        }
        let new = (id.to_owned(), card);
        // O começo é calculado a cada aviso do player: um segundo a mais ou a menos não é novidade.
        let same = |a: &Option<Card>, b: &Option<Card>| match (a, b) {
            (Some(a), Some(b)) => (&a.title, &a.artist, &a.art) == (&b.title, &b.artist, &b.art) && a.start.abs_diff(b.start) < 3 && a.end.abs_diff(b.end) < 3,
            (a, b) => a.is_none() && b.is_none(),
        };
        if self.last.as_ref().is_some_and(|l| l.0 == new.0 && same(&l.1, &new.1)) {
            return;
        }
        let tx = self.tx.get_or_insert_with(|| {
            let (tx, rx) = mpsc::channel();
            let state = self.state.clone();
            let _ = std::thread::Builder::new().name("discord".into()).spawn(move || talk("discord-ipc-", rx, &state));
            tx
        });
        let _ = tx.send(Order::Show(new.0.clone(), new.1.clone()));
        self.last = Some(new)
    }
    pub fn stop(&mut self) {
        if let Some(tx) = self.tx.take() {
            let _ = tx.send(Order::Stop);
        }
        self.last = None
    }
}

fn talk(name: &str, rx: Receiver<Order>, state: &AtomicU8) {
    let mut pipe: Option<(String, File)> = None;
    let mut want: Option<(String, Option<Card>)> = None;
    let mut sent = Instant::now() - Duration::from_secs(60);
    loop {
        // Com algo por mostrar, tenta de novo de tempos em tempos; senão, dorme.
        let next = match &want {
            Some(_) => match rx.recv_timeout(Duration::from_secs(20)) {
                Ok(o) => Some(o),
                Err(RecvTimeoutError::Timeout) => None,
                Err(_) => break,
            },
            None => match rx.recv() {
                Ok(o) => Some(o),
                Err(_) => break,
            },
        };
        let mut stop = false;
        for o in next.into_iter().chain(rx.try_iter()) {
            match o {
                Order::Show(id, card) => (want, stop) = (Some((id, card)), false),
                Order::Stop => stop = true,
            }
        }
        if stop {
            break;
        }
        // O Discord aceita poucas mudanças por minuto; vale a última.
        let calm = Duration::from_secs(4).saturating_sub(sent.elapsed());
        if !calm.is_zero() {
            std::thread::sleep(calm);
            for o in rx.try_iter() {
                match o {
                    Order::Show(id, card) => want = Some((id, card)),
                    Order::Stop => stop = true,
                }
            }
            if stop {
                break;
            }
        }
        let Some((id, card)) = want.clone() else { continue };
        if pipe.as_ref().is_none_or(|p| p.0 != id) {
            pipe = None;
            match open(name, &id) {
                Ok(p) => pipe = Some((id, p)),
                Err(e) => {
                    let refused = e.kind() == ErrorKind::PermissionDenied;
                    state.store(if refused { 3 } else { 1 }, Relaxed);
                    if refused {
                        // Insistir com um número errado não adianta: espera a pessoa trocar.
                        want = None
                    }
                    continue;
                }
            }
        }
        sent = Instant::now();
        match say(&mut pipe.as_mut().unwrap().1, card.as_ref()) {
            Ok(()) => {
                state.store(2, Relaxed);
                want = None
            }
            Err(_) => {
                state.store(1, Relaxed);
                pipe = None
            }
        }
    }
    // Fechar a conexão limpa o perfil.
    state.store(0, Relaxed)
}
fn open(name: &str, id: &str) -> Result<File, Error> {
    let mut f = (0..10).find_map(|n| File::options().read(true).write(true).open(format!(r"\\.\pipe\{name}{n}")).ok()).ok_or(ErrorKind::NotFound)?;
    write(&mut f, 0, &json!({"v": 1, "client_id": id}))?;
    match read(&mut f)? {
        (1, v) if v["evt"] == "READY" => Ok(f),
        _ => Err(ErrorKind::PermissionDenied.into()),
    }
}
fn say(f: &mut File, card: Option<&Card>) -> Result<(), Error> {
    static COUNT: AtomicU8 = AtomicU8::new(0);
    let nonce = format!("{}-{}", std::process::id(), COUNT.fetch_add(1, Relaxed));
    write(f, 1, &json!({"cmd": "SET_ACTIVITY", "nonce": nonce, "args": {"pid": std::process::id(), "activity": card.map(activity)}}))?;
    loop {
        match read(f)? {
            (1, v) if v["nonce"] == nonce.as_str() => return Ok(()),
            (1, _) => {}
            // Ainda está aí?
            (3, v) => write(f, 4, &v)?,
            _ => return Err(ErrorKind::ConnectionAborted.into()),
        }
    }
}
fn activity(c: &Card) -> Value {
    // O Discord recusa textos com menos de 2 ou mais de 128 letras.
    let fit = |s: &str| format!("{:2}", s.chars().take(120).collect::<String>());
    // `status_display_type` 2: embaixo do nome da pessoa aparece a música, não "Lume".
    let mut a = json!({"type": 2, "status_display_type": 2, "details": fit(&c.title), "instance": false});
    if !c.artist.is_empty() {
        a["state"] = fit(&c.artist).into()
    }
    if c.end > c.start {
        a["timestamps"] = json!({"start": c.start * 1000, "end": c.end * 1000})
    }
    if c.art.starts_with("https://") && c.art.len() <= 256 {
        a["assets"] = json!({"large_image": c.art, "large_text": fit(&c.title)})
    }
    a
}
fn write(f: &mut impl Write, op: u32, v: &Value) -> Result<(), Error> {
    let body = v.to_string();
    let mut b = op.to_le_bytes().to_vec();
    b.extend((body.len() as u32).to_le_bytes());
    b.extend(body.as_bytes());
    f.write_all(&b)
}
fn read(f: &mut impl Read) -> Result<(u32, Value), Error> {
    let mut h = [0; 8];
    f.read_exact(&mut h)?;
    let (op, len) = (u32::from_le_bytes(h[..4].try_into().unwrap()), u32::from_le_bytes(h[4..].try_into().unwrap()) as usize);
    if len > 1 << 20 {
        return Err(ErrorKind::InvalidData.into());
    }
    let mut b = vec![0; len];
    f.read_exact(&mut b)?;
    Ok((op, serde_json::from_slice(&b)?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::windows::io::FromRawHandle;
    use windows::{
        Win32::{Storage::FileSystem::PIPE_ACCESS_DUPLEX, System::Pipes::*},
        core::HSTRING,
    };
    fn server(name: &str) -> File {
        let h = unsafe { CreateNamedPipeW(&HSTRING::from(format!(r"\\.\pipe\{name}0")), PIPE_ACCESS_DUPLEX, PIPE_TYPE_BYTE | PIPE_WAIT, 1, 65536, 65536, 0, None) };
        assert!(!h.is_invalid());
        unsafe { File::from_raw_handle(h.0) }
    }
    fn wait(f: &File) {
        use std::os::windows::io::AsRawHandle;
        let _ = unsafe { ConnectNamedPipe(windows::Win32::Foundation::HANDLE(f.as_raw_handle()), None) };
    }
    #[test]
    fn talks_like_discord_expects() {
        let name = format!("lume-teste-{}-", std::process::id());
        let mut s = server(&name);
        let (tx, rx) = mpsc::channel();
        let state = Arc::new(AtomicU8::new(0));
        let (st, n) = (state.clone(), name.clone());
        let t = std::thread::spawn(move || talk(&n, rx, &st));
        let card = Card { title: "É".into(), artist: "Skank".into(), art: "https://i.ytimg.com/x.jpg".into(), start: 100, end: 300 };
        tx.send(Order::Show("12345678901234567".into(), Some(card))).unwrap();
        wait(&s);
        let (op, v) = read(&mut s).unwrap();
        assert_eq!((op, v["client_id"].as_str(), v["v"].as_i64()), (0, Some("12345678901234567"), Some(1)));
        write(&mut s, 1, &json!({"cmd": "DISPATCH", "evt": "READY"})).unwrap();
        let (op, v) = read(&mut s).unwrap();
        let a = &v["args"]["activity"];
        assert_eq!((op, v["cmd"].as_str(), a["details"].as_str(), a["state"].as_str(), a["timestamps"]["end"].as_u64()), (1, Some("SET_ACTIVITY"), Some("É "), Some("Skank"), Some(300_000)));
        // Um aviso de vida no meio da conversa recebe resposta.
        write(&mut s, 3, &json!({"a": 1})).unwrap();
        assert_eq!(read(&mut s).unwrap(), (4, json!({"a": 1})));
        write(&mut s, 1, &json!({"nonce": v["nonce"]})).unwrap();
        // Sem música: limpa.
        tx.send(Order::Show("12345678901234567".into(), None)).unwrap();
        let (_, v) = read(&mut s).unwrap();
        assert!(v["args"]["activity"].is_null());
        assert_eq!(state.load(Relaxed), 2);
        write(&mut s, 1, &json!({"nonce": v["nonce"]})).unwrap();
        tx.send(Order::Stop).unwrap();
        t.join().unwrap();
        assert_eq!(state.load(Relaxed), 0);
        // Número recusado.
        drop(s);
        let mut s = server(&name);
        let n = name.clone();
        let t = std::thread::spawn(move || open(&n, "1").map(|_| ()).map_err(|e| e.kind()));
        wait(&s);
        read(&mut s).unwrap();
        write(&mut s, 2, &json!({"code": 4000, "message": "Invalid Client ID"})).unwrap();
        assert_eq!(t.join().unwrap(), Err(ErrorKind::PermissionDenied));
        assert!(valid(APP) && valid("123456789012345678") && !valid("12") && !valid("12345678901234567x"));
        assert_eq!(open("lume-ninguem-", "1").unwrap_err().kind(), ErrorKind::NotFound)
    }
}
