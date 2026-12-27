//! Testes de tela: executa passos e grava imagens. Fora da versão distribuída.
use crate::app::App;
use egui::*;
use std::collections::HashSet;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering::Relaxed},
};
pub struct Play {
    app: App,
    steps: Vec<(String, String)>,
    at: usize,
    until: f64,
    phase: u8,
    saving: Arc<AtomicBool>,
    sleeping: bool,
    cost: Vec<f32>,
    hwnd: isize,
    blank: Option<wry::WebView>,
    /// Tempo inventado da gravação quadro a quadro e quem recebe as imagens.
    clock: Option<f64>,
    reel: Arc<std::sync::Mutex<Option<std::process::Child>>>,
}
impl Play {
    pub fn new(app: App, s: Option<String>) -> Self {
        let steps = s.unwrap_or_default().split(';').filter(|x| !x.is_empty()).map(|x| x.split_once(':').map(|(a, b)| (a.to_owned(), b.to_owned())).unwrap_or((x.to_owned(), String::new()))).collect();
        Self { app, steps, at: 0, until: 0., phase: 0, saving: Default::default(), sleeping: false, cost: vec![], hwnd: 0, blank: None, clock: None, reel: Default::default() }
    }
}
impl lume::window::App for Play {
    fn logic(&mut self, ctx: &Context, w: &lume::window::Window) {
        if self.blank.is_none()
            && let Some(dir) = std::env::var_os("LUME_TESTE_WEBVIEW_VAZIA")
        {
            let mut profile = wry::WebContext::new(Some(dir.into()));
            self.blank = Some(wry::WebViewBuilder::new_with_web_context(&mut profile).with_url("about:blank").with_visible(false).build_as_child(w).expect("WebView2 de teste"));
        }
        if self.sleeping {
            let left = (self.until - ctx.input(|i| i.time)).max(0.);
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(left + 0.01))
        }
        self.app.logic(ctx, w)
    }
    fn ui(&mut self, ui: &mut Ui, f: &lume::window::Window) {
        use wry::raw_window_handle::{HasWindowHandle, RawWindowHandle};
        if let Ok(RawWindowHandle::Win32(h)) = f.window_handle().map(|h| h.as_raw()) {
            self.hwnd = h.hwnd.get()
        }
        let t = std::time::Instant::now();
        self.app.ui(ui, f);
        self.cost.push(t.elapsed().as_secs_f32() * 1000.)
    }
    fn repaint_all(&mut self, ctx: &Context) {
        self.app.repaint_all(ctx)
    }
    fn tray_enabled(&self) -> bool {
        self.app.tray_enabled() && self.at < self.steps.len()
    }
    fn tray_action(&mut self, a: lume::tray::Action) {
        self.app.tray_action(a)
    }
    fn on_exit(&mut self) {
        self.app.on_exit()
    }
    fn input(&mut self, ctx: &Context, raw: &mut RawInput) {
        if !self.sleeping {
            ctx.request_repaint()
        }
        // O mouse da pessoa não interfere.
        raw.events.clear();
        if let Some(t) = &mut self.clock {
            *t += 1. / 60.;
            raw.time = Some(*t);
            if let Some(f) = &mut *lume::engine::FILM.lock().unwrap() {
                f.step(1. / 60.)
            }
            if self.reel.lock().unwrap().is_some() {
                let reel = self.reel.clone();
                ctx.send_viewport_cmd(ViewportCommand::Screenshot(ScreenshotCallback::new(move |im| {
                    use std::io::Write;
                    if let Some(c) = &mut *reel.lock().unwrap() {
                        let b: &[u8] = unsafe { std::slice::from_raw_parts(im.pixels.as_ptr().cast(), im.pixels.len() * 4) };
                        c.stdin.as_mut().unwrap().write_all(b).expect("ffmpeg")
                    }
                })))
            }
        }
        let now = raw.time.unwrap_or_default();
        if self.sleeping && now < self.until {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(self.until - now + 0.01))
        }
        if now < self.until || self.saving.load(Relaxed) {
            return;
        }
        self.sleeping = false;
        ctx.request_repaint();
        let Some((k, v)) = self.steps.get(self.at).cloned() else {
            ctx.send_viewport_cmd(ViewportCommand::Close);
            return;
        };
        let nums: Vec<f32> = v.split(',').filter_map(|x| x.parse().ok()).collect();
        let mut done = true;
        match k.as_str() {
            "espera" => self.until = now + nums[0] as f64,
            // Sem redesenho forçado, para medir o consumo real.
            "dorme" => {
                self.until = now + nums[0] as f64;
                self.sleeping = true
            }
            "foto" => {
                self.saving.store(true, Relaxed);
                let saving = self.saving.clone();
                ctx.send_viewport_cmd(ViewportCommand::Screenshot(ScreenshotCallback::new(move |im| {
                    let b: Vec<u8> = im.pixels.iter().flat_map(|c| c.to_array()).collect();
                    let _ = image::save_buffer(v, &b, im.width() as u32, im.height() as u32, image::ColorType::Rgba8);
                    saving.store(false, Relaxed)
                })))
            }
            "script" => self.app.web().probe(std::fs::read_to_string(&v).expect("script")),
            "foco" => self.app.web().focus(),
            "pronto" => done=self.app.ready_world(),
            "fixo" => done=self.app.still_world(),
            "mapa" => self.app.test_map(nums[0] as usize,nums.get(1).copied().unwrap_or(1.)),
            "mapastatus"=>self.app.map_status(),
            "tempo" => self.clock=Some(now),
            "astros" => done=self.app.test_tube_world(&v),
            "planeta" => self.app.test_world(nums[0] as u8, nums.get(1)==Some(&1.), nums.get(2)==Some(&1.)),
            "pagina" => self.app.show(&v),
            "tema" => self.app.dress(&v),
            "idioma" => self.app.speak(ctx, &v),
            "toca" => self.app.start(&v),
            "teclado" => eprintln!("teclado no Lume: {}", unsafe { windows::Win32::UI::Input::KeyboardAndMouse::GetFocus() }.0 as isize == self.hwnd),
            "janela" => window_photo(self.hwnd, &v),
            "roda" => raw.events.push(Event::MouseWheel {unit: MouseWheelUnit::Point, delta: vec2(0., nums[0]), phase: TouchPhase::Move, source: MouseWheelSource::Unknown, modifiers: Modifiers::NONE}),
            "mouse" => raw.events.push(Event::PointerMoved(pos2(nums[0], nums[1]))),
            "segura" | "solta" => {
                let pos = pos2(nums[0], nums[1]);
                raw.events.push(Event::PointerMoved(pos));
                raw.events.push(Event::PointerButton { pos, button: PointerButton::Primary, pressed: k == "segura", modifiers: Modifiers::NONE })
            }
            "clique" | "direito" => {
                let p = pos2(nums[0], nums[1]);
                raw.events.push(Event::PointerMoved(p));
                let button = if k == "direito" { PointerButton::Secondary } else { PointerButton::Primary };
                if self.phase > 1 {
                    raw.events.push(Event::PointerButton { pos: p, button, pressed: self.phase == 2, modifiers: Modifiers::NONE })
                }
                self.phase += 1;
                done = self.phase > 3
            }
            "rola" => raw.events.push(Event::MouseWheel { unit: MouseWheelUnit::Point, delta: vec2(0., nums[0]), phase: TouchPhase::Move, source: MouseWheelSource::Unknown, modifiers: Modifiers::NONE }),
            "texto" => raw.events.push(Event::Text(v)),
            "tecla" => {
                let (ctrl, name) = v.strip_prefix("ctrl+").map(|x| (true, x)).unwrap_or((false, &v));
                let modifiers = if ctrl { Modifiers::CTRL | Modifiers::COMMAND } else { Modifiers::NONE };
                raw.events.push(Event::ModifiersChanged(modifiers));
                for pressed in [true, false] {
                    raw.events.push(Event::Key { key: Key::from_name(name).expect("tecla"), physical_key: None, pressed, repeat: false, modifiers })
                }
                raw.events.push(Event::ModifiersChanged(Modifiers::NONE))
            }
            "tamanho" => ctx.send_viewport_cmd(ViewportCommand::InnerSize(vec2(nums[0], nums[1]))),
            // Daqui em diante o tempo e a música andam 1/60 por quadro.
            "relogio" => {
                self.clock = Some(now);
                self.app.film(nums[0])
            }
            "filma" => {
                use std::os::windows::process::CommandExt;
                let q = ctx.content_rect().size() * ctx.pixels_per_point();
                eprintln!("filma {v}: {:.4} {q:?}", self.app.heard());
                let c = std::process::Command::new("ffmpeg")
                    .args(["-v", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgba", "-s", &format!("{}x{}", q.x.round(), q.y.round()), "-r", "60", "-i", "-", "-vf", "scale=out_color_matrix=bt709:out_range=tv,format=yuv420p"])
                    .args(["-c:v", "h264_nvenc", "-preset", "p5", "-rc", "constqp", "-qp", "13", "-g", "15", "-bf", "0", "-colorspace", "bt709", "-color_primaries", "bt709", "-color_trc", "bt709", &v])
                    // Sem abrir janela preta na tela da pessoa.
                    .creation_flags(0x0800_0000)
                    .stdin(std::process::Stdio::piped())
                    .spawn()
                    .expect("ffmpeg");
                *self.reel.lock().unwrap() = Some(c)
            }
            "corta" => {
                eprintln!("corta: {:.4}", self.app.heard());
                if let Some(mut c) = self.reel.lock().unwrap().take() {
                    drop(c.stdin.take());
                    c.wait().unwrap();
                }
            }
            // Tela maior para gravar de perto sem perder nitidez.
            "zoom" => ctx.set_zoom_factor(nums[0]),
            // Troca o tema e anota o ponto da música, para acertar a gravação depois.
            "marca" => {
                eprintln!("marca {v}: {:.4}", self.app.heard());
                self.app.dress(&v)
            }
            "timer" => self.app.test_timer(ctx, nums[0]),
            "fechar" => ctx.send_viewport_cmd(ViewportCommand::Close),
            "placa" => lume::window::LOSE.store(true, Relaxed),
            "minimiza" => ctx.send_viewport_cmd(ViewportCommand::Minimized(true)),
            "medida" => ctx.input(|i| {
                let v = i.viewport();
                eprintln!("medida: dentro={:?} fora={:?} maximizada={:?}", v.inner_rect.map(|r| r.size()), v.outer_rect.map(|r| r.size()), v.maximized)
            }),
            "maximiza" => ctx.send_viewport_cmd(ViewportCommand::Maximized(true)),
            "estado" => {
                self.cost.sort_by(f32::total_cmp);
                let at = |k: f32| self.cost.get((self.cost.len() as f32 * k) as usize).copied().unwrap_or(0.);
                eprintln!("{v}: hora={now:.3} {} | tela p50={:.1}ms p95={:.1}ms n={}", self.app.describe(), at(0.5), at(0.95), self.cost.len());
                eprintln!("quem pede quadros: {:?}", ctx.repaint_causes().iter().map(|c| c.to_string()).collect::<HashSet<_>>());
                self.cost.clear()
            }
            _ => panic!("passo desconhecido: {k}"),
        }
        if done {
            self.at += 1;
            self.phase = 0;
            self.until = self.until.max(now + 0.05)
        }
    }
}

/// Foto da janela inteira, com a página embutida.
fn window_photo(hwnd: isize, path: &str) {
    use windows::Win32::{Foundation::*, Graphics::Gdi::*, Storage::Xps::*, UI::WindowsAndMessaging::*};
    unsafe {
        let h = HWND(hwnd as _);
        let mut q = RECT::default();
        GetClientRect(h, &mut q).unwrap();
        let screen = GetDC(None);
        let dc = CreateCompatibleDC(Some(screen));
        let bmp = CreateCompatibleBitmap(screen, q.right, q.bottom);
        SelectObject(dc, bmp.into());
        let _ = PrintWindow(h, dc, PRINT_WINDOW_FLAGS(3));
        let mut info = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: 40, biWidth: q.right, biHeight: -q.bottom, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
        let mut b = vec![0u8; (q.right * q.bottom * 4) as usize];
        GetDIBits(dc, bmp, 0, q.bottom as u32, Some(b.as_mut_ptr().cast()), &mut info, DIB_RGB_COLORS);
        for p in b.as_chunks_mut::<4>().0 {
            p.swap(0, 2);
            p[3] = 255
        }
        image::save_buffer(path, &b, q.right as u32, q.bottom as u32, image::ColorType::Rgba8).unwrap();
        let _ = DeleteDC(dc);
        let _ = DeleteObject(bmp.into());
        ReleaseDC(None, screen);
    }
}
