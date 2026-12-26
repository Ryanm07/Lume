//! Listas do PC sobrevivem à troca dos índices da biblioteca e à remoção de um disco.
use crate::tags;
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{self, Write},
    path::{Component, Path, PathBuf},
};

#[derive(Default, Serialize, Deserialize)]
pub struct List {
    pub name: String,
    pub paths: Vec<PathBuf>,
}
impl List {
    pub fn move_to(&mut self, from: usize, to: usize) {
        if from != to && from < self.paths.len() && to < self.paths.len() {
            let p = self.paths.remove(from);
            self.paths.insert(to, p);
        }
    }
    /// Mantém cada ocorrência, inclusive quando o mesmo arquivo aparece duas vezes.
    pub fn playable(&self, available: &[bool], from: usize) -> (Vec<PathBuf>, usize) {
        let mut files = vec![];
        let mut at = 0;
        for (i, p) in self.paths.iter().enumerate() {
            if available.get(i) == Some(&true) {
                if i < from {
                    at += 1
                }
                files.push(p.clone())
            }
        }
        (files, at)
    }
}

pub fn load(file: &Path) -> io::Result<Vec<List>> {
    let bytes = match fs::read(file) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(vec![]),
        other => other?,
    };
    if let Ok(lists) = serde_json::from_slice::<Vec<List>>(&bytes)
        && lists.iter().all(|l| l.paths.iter().all(|p| local(p)))
    {
        return Ok(lists);
    }
    // Só permite começar de novo depois de preservar todos os bytes em outro nome.
    for n in 1.. {
        let to = file.with_extension(format!("com-erro-{n}.json"));
        if !to.try_exists()? {
            fs::rename(file, to)?;
            break;
        }
    }
    Ok(vec![])
}

fn atomic(file: &Path, bytes: &[u8]) -> io::Result<()> {
    use windows::{
        Win32::Storage::FileSystem::{MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH, MoveFileExW},
        core::HSTRING,
    };
    let mut tmp = file.as_os_str().to_owned();
    tmp.push(format!(".{}.{}.tmp", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos()));
    let tmp = PathBuf::from(tmp);
    let mut f = fs::File::create_new(&tmp)?;
    f.write_all(bytes)?;
    f.sync_all()?;
    drop(f);
    unsafe { MoveFileExW(&HSTRING::from(tmp.as_path()), &HSTRING::from(file), MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH) }?;
    Ok(())
}
pub fn save(file: &Path, lists: &[List]) -> io::Result<()> {
    if let Some(dir) = file.parent() {
        fs::create_dir_all(dir)?
    }
    atomic(file, &serde_json::to_vec(lists)?)
}

pub fn local(p: &Path) -> bool {
    matches!(p.components().next(),Some(Component::Prefix(k)) if matches!(k.kind(),std::path::Prefix::Disk(_))) && p.is_absolute() && tags::EXT.contains(&tags::ext(p).as_str())
}
pub fn available(p: &Path) -> bool {
    use std::os::windows::fs::MetadataExt;
    local(p) && p.metadata().is_ok_and(|m| m.is_file() && m.file_attributes() & (0x0040_0000 | 0x0004_0000 | 0x1000) == 0)
}

fn parse(bytes: &[u8], dir: &Path, utf8: bool) -> io::Result<Vec<PathBuf>> {
    let data = match std::str::from_utf8(bytes) {
        Ok(s) => s.to_owned(),
        Err(_) if !utf8 => {
            // Listas M3U antigas do Windows em português usam Windows-1252.
            const EXTRA: &str = "€\u{81}‚ƒ„…†‡ˆ‰Š‹Œ\u{8d}Ž\u{8f}\u{90}‘’“”•–—˜™š›œ\u{9d}žŸ";
            bytes.iter().map(|&b| if (128..160).contains(&b) { EXTRA.chars().nth((b - 128) as usize).unwrap() } else { b as char }).collect()
        }
        Err(_) => return Err(io::ErrorKind::InvalidData.into()),
    };
    let mut paths = vec![];
    for line in data.trim_start_matches('\u{feff}').lines() {
        let s = line.trim().trim_matches('"');
        if s.is_empty() || s.starts_with('#') || s.contains("://") || s.contains('\0') {
            continue;
        }
        let mut p = PathBuf::new();
        for c in dir.join(s).components() {
            match c {
                Component::CurDir => {}
                Component::ParentDir => {
                    p.pop();
                }
                other => p.push(other),
            }
        }
        if local(&p) {
            paths.push(p)
        }
    }
    Ok(paths)
}
pub fn import(file: &Path) -> io::Result<List> {
    let dir = file.parent().ok_or(io::ErrorKind::InvalidInput)?;
    let paths = parse(&fs::read(file)?, dir, tags::ext(file) == "m3u8")?;
    Ok(List { name: tags::stem(file), paths })
}
fn relative(dir: &Path, path: &Path) -> PathBuf {
    let same = dir.components().zip(path.components()).take_while(|(a, b)| a == b).count();
    if same < 2 {
        return path.to_owned();
    }
    let mut p = PathBuf::new();
    for _ in dir.components().skip(same) {
        p.push("..")
    }
    p.extend(path.components().skip(same));
    if p.to_string_lossy().starts_with('#') { Path::new(".").join(p) } else { p }
}
pub fn export(file: &Path, list: &List) -> io::Result<()> {
    if !matches!(tags::ext(file).as_str(), "m3u" | "m3u8") {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let dir = file.parent().ok_or(io::ErrorKind::InvalidInput)?;
    let mut data = String::from("#EXTM3U\r\n");
    for p in &list.paths {
        let rel = relative(dir, p);
        let line = rel.to_str().ok_or(io::ErrorKind::InvalidData)?;
        if line.contains(['\r', '\n']) {
            return Err(io::ErrorKind::InvalidData.into());
        }
        data.push_str(line);
        data += "\r\n"
    }
    atomic(file, data.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn m3u_paths_and_encodings() {
        let dir = Path::new(r"C:\Listas");
        let paths = parse("\u{feff}#EXTM3U\r\n#EXTINF:-1,Nome\r\n../Música/Ação.mp3\n.\\Água.ogg\nD:\\日本\\音.wav\nhttps://example.org/test.mp3\n\\\\server\\audio\\x.mp3".as_bytes(), dir, true).unwrap();
        assert_eq!(paths, vec![PathBuf::from(r"C:\Música\Ação.mp3"), r"C:\Listas\Água.ogg".into(), r"D:\日本\音.wav".into()]);
        assert_eq!(relative(dir, &paths[0]), Path::new(r"..\Música\Ação.mp3"));
        assert_eq!(relative(dir, &paths[2]), paths[2]);
        assert_eq!(parse(b"A\xe7\xe3o.mp3", dir, false).unwrap()[0], dir.join("Ação.mp3"));
        assert!(parse(b"A\xe7\xe3o.mp3", dir, true).is_err());
    }
    #[test]
    fn order_and_missing() {
        let mut l = List { name: "A".into(), paths: ["a", "b", "a", "c"].map(PathBuf::from).to_vec() };
        l.move_to(3, 1);
        assert_eq!(l.playable(&[true, false, true, true], 3), (["a", "b", "a"].map(PathBuf::from).to_vec(), 2));
        l.move_to(1, 3);
        assert_eq!(l.paths, ["a", "b", "a", "c"].map(PathBuf::from));
    }
    #[test]
    fn storage_and_returning_drive() {
        let dir = std::env::temp_dir().join(format!("lume-list-{}-{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        fs::create_dir(&dir).unwrap();
        let f = dir.join("playlists.json");
        fs::write(&f, b"oops").unwrap();
        let mut lists = load(&f).unwrap();
        let track = dir.join("#Canção.mp3");
        lists.push(List { name: "Música".into(), paths: vec![track.clone()] });
        save(&f, &lists).unwrap();
        lists[0].name = "Renomeada".into();
        save(&f, &lists).unwrap();
        assert_eq!(load(&f).unwrap()[0].name, "Renomeada");
        assert_eq!(fs::read(dir.join("playlists.com-erro-1.json")).unwrap(), b"oops");
        for ext in ["m3u", "m3u8"] {
            let path = dir.join("Saída").with_extension(ext);
            export(&path, &lists[0]).unwrap();
            assert_eq!(import(&path).unwrap().paths, lists[0].paths);
            fs::remove_file(path).unwrap()
        }
        assert!(!available(&track));
        fs::write(&track, b"test").unwrap();
        assert!(available(&track));
        for p in [track, f, dir.join("playlists.com-erro-1.json")] {
            fs::remove_file(p).unwrap()
        }
        fs::remove_dir(dir).unwrap()
    }
}
