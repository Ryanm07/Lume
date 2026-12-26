//! Confere a leitura do catálogo com o site de verdade: cargo run --example catalogo -- "busca"
use lume::tube::*;
fn show(name: &str, r: Result<Reply, Fail>) {
    let line = |i: &Item| {
        format!(
            "{:?} | {} | {} | {} | {}s | v={} de {} | clipe={} | capa={} | play={:?} | abre={:?}",
            i.kind,
            i.title,
            i.artist,
            i.album,
            i.secs,
            i.video,
            i.twin,
            i.clip,
            !i.thumb.is_empty(),
            i.play.as_ref().map(|p| (&p.video, &p.list)),
            i.browse.as_ref().map(|b| &b.id)
        )
    };
    match r {
        Ok(lume::tube::Reply::Rating(x)) => println!("explícita: {x}"),
        Ok(Reply::Sheet(s)) => {
            println!("== {name}: titulo={:?} sub={:?} play={:?} mistura={:?} mais={} estranho={}", s.title, s.sub, s.play, s.shuffle.is_some(), s.next.len(), s.strange);
            for x in s.sections.iter().take(6) {
                println!("  [{}] {} itens, ver mais={:?}", x.title, x.items.len(), x.more.as_ref().map(|l| &l.id));
                x.items.iter().take(2).for_each(|i| println!("     {}", line(i)))
            }
        }
        Ok(Reply::Panel(p)) => {
            println!("== {name}: {} na fila, em {}, mais={}", p.items.len(), p.at, p.next.len());
            p.items.iter().take(3).for_each(|i| println!("     {}", line(i)))
        }
        Ok(Reply::Lyrics(l)) => println!("== {name}: {} linhas de letra", l.len()),
        Ok(Reply::Clip(c)) => println!("== {name}: {}", c.map(|c| line(&c)).unwrap_or("nenhum".into())),
        Ok(Reply::Done) => println!("== {name}: feito"),
        Err(e) => println!("== {name}: ERRO {e:?}"),
    }
}
fn main() {
    let q = std::env::args().nth(1).unwrap_or("skank".into());
    let link = |id: &str| Job::Browse(Link { id: id.into(), params: String::new() });
    let queue = |v: &str, l: &str| Job::Queue(Play { video: v.into(), list: l.into(), params: String::new() });
    let mut jobs: Vec<(String, Job)> = ["", "songs", "videos", "albums", "artists", "playlists"].iter().map(|f| (format!("busca {f}"), Job::Search(q.clone(), f))).collect();
    jobs.extend([
        ("inicio".into(), link("FEmusic_home")),
        ("album".into(), link("MPREb_RfBiCcWhU0f")),
        ("artista".into(), link("UCq0dlpknbwXAU3walg-DYQQ")),
        ("playlist".into(), link("VLPL4fGSI1pDJn6puJdseH2Rt9sMvt9E2M4i")),
        ("radio".into(), queue("T1Cg5Rg-Eao", "RDAMVMT1Cg5Rg-Eao")),
        ("lista".into(), queue("", "RDCLAK5uy_kmPRjHDECIcuVwnKsx2Ng7fyNgFKWNJFs")),
        ("letra".into(), Job::Lyrics("T1Cg5Rg-Eao".into())),
        ("clipe".into(), Job::Clip(Box::new(Item { title: "Jackie Tequila".into(), artist: "Skank".into(), video: "T1Cg5Rg-Eao".into(), on: Some(Link { id: "MPREb_RfBiCcWhU0f".into(), params: String::new() }), ..Default::default() }))),
        ("clipe pela busca".into(), Job::Clip(Box::new(Item { title: "Tempo Perdido".into(), artist: "Legião Urbana".into(), ..Default::default() }))),
        ("nao existe".into(), link("VLPLnaoexisteabc")),
    ]);
    let all: Vec<_> = jobs.into_iter().map(|(n, j)| std::thread::spawn(move || (n, j.run()))).collect();
    let mut radio = String::new();
    for t in all {
        let (n, r) = t.join().unwrap();
        if let Ok(Reply::Panel(p)) = &r
            && n == "radio"
        {
            radio = p.next.clone()
        }
        show(&n, r)
    }
    show("mais radio", Job::MoreQueue(radio).run())
}
