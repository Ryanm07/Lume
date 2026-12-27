#![windows_subsystem = "windows"]
mod app;
#[cfg(feature = "roteiro")]
mod roteiro;

use std::path::PathBuf;

fn main() {
    let mut profile = lume::scan::env_dir("LOCALAPPDATA").join("Lume").join("player");
    let mut isolated=false;
    let (mut mute, mut quiet, mut open) = (false, false, Vec::<PathBuf>::new());
    #[cfg(feature = "roteiro")]
    let mut script = None;
    let mut args = std::env::args_os().skip(1);
    while let Some(a) = args.next() {
        match a.to_str() {
            Some("--perfil") => {
                let Some(dir) = args.next().and_then(|p| std::path::absolute(p).ok()) else {return};
                profile=dir;
                isolated=true;
            },
            Some("--mudo") => mute = true,
            Some(lume::system::QUIET) => quiet = true,
            #[cfg(feature = "roteiro")]
            Some("--roteiro") => script = args.next().map(|s| s.to_string_lossy().into_owned()),
            _ => open.push(a.into()),
        }
    }
    lume::system::identify();
    // Nos testes mudos várias cópias podem conviver com o Lume da pessoa.
    if !lume::system::only_one((mute || isolated).then_some(profile.as_path()), quiet) {
        return;
    }
    let mut window = egui::ViewportBuilder::default().with_title("Lume").with_inner_size([1180., 780.]).with_min_inner_size([860., 580.]).with_icon(icon());
    #[cfg(feature = "roteiro")]
    if script.is_some() {
        window = window.with_position([-6000., 60.]).with_active(false).with_taskbar(false)
    }
    window = window.with_app_id("Lume.Player");
    let shown = lume::window::run(window, cfg!(not(feature = "roteiro")), quiet, move |ctx| {
        let app = app::App::new(ctx, profile, mute, open);
        #[cfg(feature = "roteiro")]
        let app = roteiro::Play::new(app, script);
        Box::new(app)
    });
    if let Err(e) = shown {
        lume::system::alert(&format!("{}\n\n{e}", lume::lang::tr("A janela do Lume não abriu.")))
    }
}

fn icon() -> egui::IconData {
    let im = image::load_from_memory(include_bytes!("../arte/lume.png")).expect("ícone").to_rgba8();
    egui::IconData { width: im.width(), height: im.height(), rgba: im.into_raw() }
}
