//! A janela do Lume: recebe os eventos do Windows, chama as telas e manda desenhar.
use crate::{
    gpu::Gpu,
    tray::{Action, Tray},
};
use egui::{Context, RawInput, TexturesDelta, Ui, ViewportBuilder, ViewportId, ViewportInfo};
use egui_winit::{
    ActionRequested, State, accesskit_winit,
    winit::{
        application::ApplicationHandler,
        event::{StartCause, WindowEvent},
        event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy},
        raw_window_handle::{HasWindowHandle, RawWindowHandle},
        window::WindowId,
    },
};
use std::time::{Duration, Instant};

pub use egui_winit::winit::window::Window;

/// Finge que a placa de vídeo reiniciou, para testes.
#[cfg(feature = "roteiro")]
pub static LOSE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub trait App {
    /// Roda sempre, até com a janela minimizada.
    fn logic(&mut self, ctx: &Context, window: &Window);
    /// Só quando há o que mostrar.
    fn ui(&mut self, ui: &mut Ui, window: &Window);
    fn input(&mut self, _: &Context, _: &mut RawInput) {}
    /// A placa de vídeo reiniciou e as imagens carregadas se perderam.
    fn repaint_all(&mut self, _: &Context) {}
    fn on_exit(&mut self) {}
    fn tray_enabled(&self) -> bool {
        false
    }
    fn tray_action(&mut self, _: Action) {}
}
enum Wake {
    /// Redesenhar em tal hora, pedido durante tal quadro.
    Paint(Instant, u64),
    Tray(Action),
    Access(accesskit_winit::Event),
}
impl From<accesskit_winit::Event> for Wake {
    fn from(e: accesskit_winit::Event) -> Self {
        Wake::Access(e)
    }
}
type Make = Box<dyn FnOnce(&Context) -> Box<dyn App>>;

struct Live {
    // A ordem importa: a página embutida fecha antes da janela.
    app: Box<dyn App>,
    /// Vazio só enquanto a placa volta.
    gpu: Option<Gpu>,
    state: State,
    info: ViewportInfo,
    asked: Vec<ActionRequested>,
    /// Entradas recebidas com a janela minimizada.
    kept: Option<RawInput>,
    /// Imagens que ainda não chegaram à placa.
    delta: TexturesDelta,
    side: usize,
    shown: bool,
    hidden: bool,
    tray: Tray,
    window: Window,
}
struct Main {
    ctx: Context,
    builder: ViewportBuilder,
    center: bool,
    /// Começa só com o ícone perto do relógio, se ele estiver ligado.
    quiet: bool,
    make: Option<Make>,
    proxy: EventLoopProxy<Wake>,
    live: Option<Live>,
    next: Option<Instant>,
    born: Instant,
    error: Option<String>,
}

/// Abre a janela e fica nela até fechar.
pub fn run(builder: ViewportBuilder, center: bool, quiet: bool, make: impl FnOnce(&Context) -> Box<dyn App> + 'static) -> Result<(), String> {
    let events = EventLoop::<Wake>::with_user_event().build().map_err(|e| e.to_string())?;
    let ctx = Context::default();
    ctx.options_mut(|o| o.max_passes = 2.try_into().unwrap());
    let proxy = events.create_proxy();
    let p = std::sync::Mutex::new(proxy.clone());
    ctx.set_request_repaint_callback(move |r| {
        if let Some(at) = Instant::now().checked_add(r.delay) {
            let _ = p.lock().unwrap().send_event(Wake::Paint(at, r.current_cumulative_pass_nr));
        }
    });
    let mut main = Main { ctx, builder, center, quiet, make: Some(Box::new(make)), proxy, live: None, next: None, born: Instant::now(), error: None };
    events.run_app(&mut main).map_err(|e| e.to_string())?;
    main.error.map_or(Ok(()), Err)
}
fn hwnd(w: &Window) -> isize {
    match w.window_handle().map(|h| h.as_raw()) {
        Ok(RawWindowHandle::Win32(h)) => h.hwnd.get(),
        _ => 0,
    }
}
fn size(w: &Window) -> (u32, u32) {
    w.inner_size().into()
}

impl Main {
    fn open(&mut self, events: &ActiveEventLoop, make: Make) -> Result<(), String> {
        // Aparece só depois do primeiro quadro, para não piscar em branco.
        let window = egui_winit::create_window(&self.ctx, events, &self.builder.clone().with_visible(false)).map_err(|e| e.to_string())?;
        if self.center
            && let Some(m) = window.current_monitor()
        {
            let (a, b, p) = (m.size(), window.outer_size(), m.position());
            window.set_outer_position(egui_winit::winit::dpi::PhysicalPosition::new(p.x + (a.width as i32 - b.width as i32) / 2, p.y + ((a.height as i32 - b.height as i32) / 2).max(0)))
        }
        let gpu = Gpu::new(hwnd(&window), size(&window)).map_err(|e| e.to_string())?;
        let side = 8192;
        let mut state = State::new(self.ctx.clone(), ViewportId::ROOT, events, Some(window.scale_factor() as f32), window.theme(), Some(side));
        state.init_accesskit(events, &window, self.proxy.clone());
        let mut info = ViewportInfo::default();
        egui_winit::update_viewport_info(&mut info, &self.ctx, &window, true);
        let app = make(&self.ctx);
        let proxy = self.proxy.clone();
        let tray = Tray::new(hwnd(&window), move |a| {
            let _ = proxy.send_event(Wake::Tray(a));
        });
        self.live = Some(Live { hidden: self.quiet && app.tray_enabled() && tray.ready(), tray, app, gpu: Some(gpu), state, info, asked: vec![], kept: None, delta: Default::default(), side, shown: false, window });
        self.next = Some(Instant::now());
        Ok(())
    }
    /// Um quadro. Com a janela minimizada, só a parte que não aparece.
    fn frame(&mut self, events: &ActiveEventLoop) {
        let Some(l) = &mut self.live else { return };
        let ctx = &self.ctx;
        self.next = None;
        egui_winit::update_viewport_info(&mut l.info, ctx, &l.window, false);
        let mut raw = l.state.take_egui_input(&l.window);
        raw.time = Some(self.born.elapsed().as_secs_f64());
        raw.viewports = std::iter::once((ViewportId::ROOT, l.info.clone())).collect();
        l.app.input(ctx, &mut raw);
        if let Some(mut k) = l.kept.take() {
            k.append(raw);
            raw = k
        }
        l.info.events.clear();
        if l.hidden || l.info.minimized == Some(true) {
            let o = ctx.run_logic(&raw, |c| l.app.logic(c, &l.window));
            if !l.hidden {
                l.kept = Some(raw);
            }
            l.state.handle_platform_output(&l.window, o.platform_output);
            for (_, c) in o.viewport_commands {
                egui_winit::process_viewport_commands(ctx, &mut l.info, c, &l.window, &mut l.asked)
            }
            // Nada aparece: não há por que correr.
            std::thread::sleep(Duration::from_millis(10));
        } else {
            let (app, window) = (&mut l.app, &l.window);
            let o = ctx.run_ui(raw, |ui| {
                app.logic(ui.ctx(), window);
                app.ui(ui, window)
            });
            l.state.handle_platform_output(&l.window, o.platform_output);
            l.delta.append(o.textures_delta);
            let meshes = ctx.tessellate(o.shapes, o.pixels_per_point);
            let mut photos = vec![];
            for a in l.asked.drain(..) {
                if let ActionRequested::Screenshot(c) = a {
                    photos.push(c)
                }
            }
            let Some(gpu) = &mut l.gpu else { return };
            match gpu.paint(size(&l.window), o.pixels_per_point, &meshes, &l.delta, !photos.is_empty()) {
                Ok(photo) => {
                    l.delta.clear();
                    if let Some(p) = photo.map(std::sync::Arc::new) {
                        for c in photos {
                            c.complete(p.clone())
                        }
                    }
                    if !std::mem::replace(&mut l.shown, true) {
                        l.window.set_visible(true)
                    }
                }
                // Driver atualizado ou reiniciado.
                Err(_) => self.error = l.renew(ctx).err(),
            }
            #[cfg(feature = "roteiro")]
            if LOSE.swap(false, std::sync::atomic::Ordering::Relaxed) {
                self.error = l.renew(ctx).err()
            }
            for (_, v) in o.viewport_output {
                egui_winit::process_viewport_commands(ctx, &mut l.info, v.commands, &l.window, &mut l.asked)
            }
            if !l.asked.is_empty() {
                self.next = Some(Instant::now())
            }
        }
        l.tray.sync(l.app.tray_enabled(), ctx);
        if self.error.is_some() {
            events.exit()
        } else if l.info.close_requested() {
            l.close(events, ctx)
        } else if l.hidden && !l.app.tray_enabled() {
            l.restore();
            self.next = Some(Instant::now())
        }
    }
}
impl Live {
    fn close(&mut self, events: &ActiveEventLoop, ctx: &Context) {
        self.info.events.clear();
        if self.app.tray_enabled() {
            // Não deixa uma janela inacessível se o Explorer estiver indisponível.
            if self.tray.sync(true, ctx) {
                self.hidden = true;
                self.kept = None;
                self.window.set_visible(false);
                ctx.request_repaint();
            } else if !self.hidden {
                events.exit()
            }
        } else {
            events.exit()
        }
    }
    fn restore(&mut self) {
        self.hidden = false;
        // Sem nenhum quadro ainda, o primeiro é que mostra a janela.
        if self.shown {
            self.window.set_visible(true)
        }
        if self.window.is_minimized() == Some(true) {
            self.window.set_minimized(false)
        }
        self.window.focus_window();
        self.window.request_redraw()
    }
    fn renew(&mut self, ctx: &Context) -> Result<(), String> {
        let mut last = String::new();
        // O antigo ainda é dono da janela: sai antes de o novo entrar.
        self.gpu = None;
        for _ in 0..20 {
            match Gpu::new(hwnd(&self.window), size(&self.window)) {
                Ok(g) => {
                    self.gpu = Some(g);
                    self.delta.clear();
                    // Mudar o limite faz as letras serem enviadas de novo.
                    self.side = if self.side == 8192 { 8191 } else { 8192 };
                    self.state.set_max_texture_side(self.side);
                    self.app.repaint_all(ctx);
                    ctx.request_repaint();
                    return Ok(());
                }
                Err(e) => last = e.to_string(),
            }
            std::thread::sleep(Duration::from_millis(250))
        }
        Err(last)
    }
}
impl ApplicationHandler<Wake> for Main {
    fn resumed(&mut self, events: &ActiveEventLoop) {
        if let Some(make) = self.make.take()
            && let Err(e) = self.open(events, make)
        {
            self.error = Some(e);
            events.exit()
        }
    }
    fn new_events(&mut self, _: &ActiveEventLoop, _: StartCause) {}
    fn user_event(&mut self, events: &ActiveEventLoop, e: Wake) {
        match e {
            Wake::Paint(at, pass) => {
                // Um pedido feito antes do último quadro já foi atendido por ele.
                let now = self.ctx.cumulative_pass_nr();
                if now == pass || now == pass + 1 {
                    self.next = Some(self.next.map_or(at, |n| n.min(at)))
                }
            }
            Wake::Tray(action) => {
                let Some(l) = &mut self.live else { return };
                match action {
                    Action::Exit => return events.exit(),
                    Action::Open => l.restore(),
                    Action::Restart => l.tray.restart(),
                    a => l.app.tray_action(a),
                }
                self.next = Some(Instant::now())
            }
            Wake::Access(e) => {
                let Some(l) = &mut self.live else { return };
                match e.window_event {
                    accesskit_winit::WindowEvent::InitialTreeRequested => self.ctx.enable_accesskit(),
                    accesskit_winit::WindowEvent::ActionRequested(r) => l.state.on_accesskit_action_request(r),
                    accesskit_winit::WindowEvent::AccessibilityDeactivated => self.ctx.disable_accesskit(),
                }
                self.next = Some(Instant::now())
            }
        }
    }
    fn window_event(&mut self, events: &ActiveEventLoop, _: WindowId, e: WindowEvent) {
        let Some(l) = &mut self.live else { return };
        match e {
            WindowEvent::CloseRequested => {
                l.close(events, &self.ctx);
                self.next = Some(Instant::now());
                return;
            }
            WindowEvent::RedrawRequested => return self.frame(events),
            _ => {}
        }
        let r = l.state.on_window_event(&l.window, &e);
        if let WindowEvent::Resized(s) = e {
            // Acompanha a borda enquanto ela é arrastada.
            if s.width > 0 && s.height > 0 && l.shown {
                self.frame(events)
            }
        } else if r.repaint {
            self.next = Some(Instant::now())
        }
    }
    fn about_to_wait(&mut self, events: &ActiveEventLoop) {
        if self.next.is_some_and(|t| t <= Instant::now())
            && let Some(l) = &self.live
        {
            // O Windows não pede desenho de janela minimizada, e a primeira ainda está escondida.
            if !l.shown || l.hidden || l.window.is_minimized() == Some(true) {
                self.frame(events)
            } else {
                self.next = None;
                l.window.request_redraw()
            }
        }
        events.set_control_flow(self.next.map_or(ControlFlow::Wait, ControlFlow::WaitUntil))
    }
    fn exiting(&mut self, _: &ActiveEventLoop) {
        if let Some(mut l) = self.live.take() {
            l.app.on_exit()
        }
    }
}
