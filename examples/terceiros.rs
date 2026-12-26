//! Junta as licenças de tudo que o Lume usa em TERCEIROS.txt: cargo run --example terceiros
use std::{collections::BTreeMap, path::Path, process::Command};

fn main() {
    let out = Command::new("cargo").args(["metadata", "--format-version", "1", "--locked", "--filter-platform", "x86_64-pc-windows-msvc"]).output().expect("cargo metadata");
    let m: serde_json::Value = serde_json::from_slice(&out.stdout).expect("metadados");
    let used: Vec<&str> = m["resolve"]["nodes"].as_array().unwrap().iter().filter_map(|n| n["id"].as_str()).collect();
    // O mesmo texto serve para muitos pacotes: ele aparece uma vez, com a lista de quem o usa.
    let mut texts: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut list = String::new();
    for p in m["packages"].as_array().unwrap() {
        let s = |k: &str| p[k].as_str().unwrap_or("").to_owned();
        if !used.contains(&p["id"].as_str().unwrap()) || s("name") == "lume" {
            continue;
        }
        let name = format!("{} {}", s("name"), s("version"));
        list += &format!("{name}  |  {}  |  {}\n", s("license"), s("repository"));
        let dir = Path::new(p["manifest_path"].as_str().unwrap()).parent().unwrap().to_owned();
        let mut files: Vec<_> = std::fs::read_dir(dir).unwrap().flatten().map(|f| f.path()).filter(|f| f.is_file()).collect();
        files.sort();
        for f in files {
            let n = f.file_name().unwrap().to_string_lossy().to_uppercase();
            if ["LICENSE", "LICENCE", "COPYING", "NOTICE", "COPYRIGHT", "UNLICENSE"].iter().any(|x| n.starts_with(x))
                && let Ok(t) = std::fs::read_to_string(&f)
            {
                let t = t.replace('\r', "").trim().to_owned();
                texts.entry(t).or_default().push(name.clone())
            }
        }
    }
    let mut all = String::from(
        "O Lume usa estes projetos de código aberto. Obrigado a quem os fez.\n\nOs pacotes com licença MPL-2.0 (symphonia) são usados sem nenhuma mudança. O código de cada um está no endereço ao lado, e o texto da licença em https://mozilla.org/MPL/2.0/\n\n",
    );
    all += &list;
    let mut texts: Vec<_> = texts.into_iter().collect();
    texts.sort_by_key(|(_, who)| std::cmp::Reverse(who.len()));
    for (t, who) in texts {
        all += &format!("\n\n{}\n{}\n{}\n\n{t}\n", "=".repeat(78), who.join(", "), "=".repeat(78))
    }
    std::fs::write("TERCEIROS.txt", &all).unwrap();
    println!("{} pacotes, {} KB", list.lines().count(), all.len() / 1024)
}
