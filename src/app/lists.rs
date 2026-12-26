//! Playlists locais. O identificador da linha é sua posição, inclusive para repetições.
use super::*;
use lume::playlists::{self, List};

#[derive(Default)]
pub(super) struct Lists {
    file: PathBuf,
    all: Vec<List>,
    selected: Option<usize>,
    name: String,
    edit: bool,
    pending: Option<PathBuf>,
    confirm: bool,
    blocked: bool,
    unsaved: bool,
    available: Vec<bool>,
    check: Option<Receiver<Vec<bool>>>,
    next: Option<Instant>,
    drag: Option<usize>,
}
impl Lists {
    pub fn new(dir: &Path) -> Self {
        let file = dir.join("playlists.json");
        let data = playlists::load(&file);
        Self { file, blocked: data.is_err(), all: data.unwrap_or_default(), ..Default::default() }
    }
    fn select(&mut self, id: Option<usize>) {
        self.selected = id;
        self.edit = false;
        self.confirm = false;
        self.pending = None;
        self.drag = None;
        self.available.clear();
        self.check = None;
        self.next = None;
    }
    pub fn retry(&mut self) {
        if self.unsaved && !self.blocked {
            self.unsaved = playlists::save(&self.file, &self.all).is_err()
        }
    }
    fn changed(&mut self) {
        self.unsaved = true;
        self.retry();
        self.select(self.selected);
    }
    // Nenhuma consulta ao disco no desenho das linhas. Uma lista externa pode voltar sem nova varredura.
    fn refresh(&mut self, ctx: &Context, id: usize) {
        if let Some(rx) = &self.check {
            match rx.try_recv() {
                Ok(v) => self.available = v,
                Err(mpsc::TryRecvError::Empty) => return,
                Err(_) => {}
            }
            self.check = None;
            self.next = Some(Instant::now() + Duration::from_secs(3));
        }
        if let Some(t) = self.next
            && t > Instant::now()
        {
            ctx.request_repaint_after(t.saturating_duration_since(Instant::now()));
            return;
        }
        let paths = self.all[id].paths.clone();
        let (tx, rx) = mpsc::channel();
        self.check = Some(rx);
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(paths.iter().map(|p| playlists::available(p)).collect());
            ctx.request_repaint()
        });
    }
}
fn dialog() -> rfd::FileDialog {
    rfd::FileDialog::new().add_filter("M3U8", &["m3u8"]).add_filter("M3U", &["m3u"])
}
impl App {
    pub(super) fn add_menu(&mut self, ui: &mut Ui, path: &Path) {
        ui.menu_button(tr("Adicionar à playlist"), |ui| {
            if ui.button(tr("Nova playlist")).clicked() {
                self.lists.select(None);
                self.lists.pending = Some(path.into());
                self.lists.name.clear();
                self.lists.edit = true;
                self.go(Page::Lists);
                ui.close()
            }
            ScrollArea::vertical().max_height(260.).show(ui, |ui| {
                for i in 0..self.lists.all.len() {
                    if ui.button(&self.lists.all[i].name).clicked() {
                        self.lists.all[i].paths.push(path.into());
                        self.lists.changed();
                        self.say(ui.ctx(), if self.lists.unsaved { tr("Não foi possível salvar as playlists") } else { tr("Adicionada à playlist") });
                        ui.close()
                    }
                }
            });
        });
    }
    pub(super) fn add_files(&mut self, ctx: &Context, files: &[PathBuf]) -> bool {
        let Some(i) = self.lists.selected else { return false };
        let paths = &mut self.lists.all[i].paths;
        let before = paths.len();
        paths.extend(files.iter().filter(|p| playlists::local(p)).cloned());
        if paths.len() > before {
            self.lists.changed()
        } else {
            self.say(ctx, tr("Nenhum arquivo de música local"))
        }
        true
    }
    fn play_list(&mut self, id: usize, start: usize, shuffle: bool, ctx: &Context) {
        let (files, mut at) = self.lists.all[id].playable(&self.lists.available, start);
        if files.is_empty() {
            self.say(ctx, tr("Indisponível"));
            return;
        }
        if shuffle {
            at = (ctx.input(|i| i.time) * 1000.) as usize % files.len()
        }
        self.leave_remote(true);
        self.prefs.shuffle = shuffle;
        self.dirty = true;
        self.engine.send(Cmd::Shuffle(shuffle));
        self.engine.send(Cmd::Play(files, at));
    }
    pub(super) fn playlists(&mut self, ui: &mut Ui, x: f32, w: f32, b: f32) {
        let ctx = ui.ctx().clone();
        let l = &mut self.lists;
        let id = l.selected;
        let title_text = id.map(|i| l.all[i].name.as_str()).unwrap_or(tr("Playlists"));
        if id.is_some() && d::tool(ui, pos2(x + 16., 46.), ic::BACK, tr("Voltar"), false, true) {
            l.select(None);
            return;
        }
        let start = if id.is_some() { x + 44. } else { x };
        d::text(ui, start, 46., x + w - start - 90., title_text, title(26.), hue().text);
        if l.blocked || l.unsaved {
            d::text(ui, x, 75., w, tr("Não foi possível salvar as playlists"), bold(13.), hue().ember);
            if l.blocked {
                return;
            }
        }
        if l.edit {
            let input = ui.put(r(x, 100., w, 40.), TextEdit::singleline(&mut l.name).char_limit(100).hint_text(tr("Nome da playlist")).desired_width(w));
            let enter = input.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            let name = l.name.trim();
            if (d::pill(ui, r(x, 156., 132., 38.), tr("Salvar"), true) || enter) && !name.is_empty() {
                if l.all.iter().enumerate().any(|(i, v)| Some(i) != id && v.name.to_lowercase() == name.to_lowercase()) {
                    self.say(&ctx, tr("Já existe uma playlist com esse nome"));
                    return;
                }
                if let Some(i) = id {
                    l.all[i].name = name.into()
                } else {
                    l.selected = Some(l.all.len());
                    l.all.push(List { name: name.into(), paths: l.pending.take().into_iter().collect() });
                }
                l.changed()
            } else if d::pill(ui, r(x + 144., 156., 132., 38.), tr("Cancelar"), false) {
                l.select(id)
            }
            return;
        }
        let Some(i) = id else {
            if d::pill(ui, r(x, 94., 190., 38.), tr("Nova playlist"), true) {
                l.edit = true;
                l.name.clear()
            }
            if d::pill(ui, r(x + 202., 94., 170., 38.), tr("Importar"), false)
                && let Some(file) = dialog().pick_file()
            {
                match playlists::import(&file) {
                    Ok(mut list) => {
                        let base = list.name.clone();
                        let mut n = 2;
                        while l.all.iter().any(|v| v.name.eq_ignore_ascii_case(&list.name)) {
                            list.name = format!("{base} ({n})");
                            n += 1
                        }
                        l.selected = Some(l.all.len());
                        l.all.push(list);
                        l.changed()
                    }
                    Err(_) => self.say(&ctx, tr("Não foi possível importar a playlist")),
                }
                return;
            }
            if l.all.is_empty() {
                d::para(ui, x, 166., w, tr("Crie uma playlist ou importe um arquivo M3U ou M3U8."), 15., hue().sub);
                return;
            }
            ui.scope_builder(UiBuilder::new().max_rect(r(x, 152., w, b - 164.)), |ui| {
                ui.spacing_mut().item_spacing = Vec2::ZERO;
                ScrollArea::vertical().id_salt("lists").show_rows(ui, 62., l.all.len(), |ui, range| {
                    for n in range {
                        let (q, _) = ui.allocate_exact_size(vec2(w - 10., 62.), Sense::hover());
                        let v = &l.all[n];
                        let a = d::hit(ui, q, &v.name, n);
                        d::card(ui, q.shrink2(vec2(0., 3.)), 9, if a.hovered() { hue().tinted(0.2) } else { hue().card });
                        d::icon(ui, pos2(x + 27., q.center().y), "\u{e90b}", 18., hue().ember);
                        d::text(ui, x + 54., q.center().y, w - 220., &v.name, bold(16.), hue().text);
                        d::text(ui, q.right() - 140., q.center().y, 134., &d::plural(v.paths.len(), tr("música"), tr("músicas")), font(14.), hue().sub);
                        if a.clicked() {
                            l.select(Some(n))
                        }
                    }
                });
            });
            return;
        };
        if l.confirm {
            d::para(ui, x, 102., w, tr("Apagar a playlist? Os arquivos de música ficam no PC."), 16., hue().text);
            if d::pill(ui, r(x, 178., 136., 38.), tr("Confirmar"), true) {
                l.all.remove(i);
                l.select(None);
                l.changed()
            } else if d::pill(ui, r(x + 146., 178., 136., 38.), tr("Cancelar"), false) {
                l.confirm = false
            }
            return;
        }
        if d::tool(ui, pos2(x + w - 62., 46.), "\u{e70f}", tr("Renomear"), false, true) {
            l.name = l.all[i].name.clone();
            l.edit = true
        }
        if d::tool(ui, pos2(x + w - 18., 46.), "\u{e74d}", tr("Apagar playlist"), false, true) {
            l.confirm = true
        }
        l.refresh(&ctx, i);
        let step = (w / 4.).min(166.);
        let button = |n: f32, s: &str| d::pill(ui, r(x + n * step, 94., step - 6., 37.), s, n == 0.);
        if button(0., tr("Tocar")) {
            self.play_list(i, 0, false, &ctx);
            return;
        }
        if button(1., tr("Embaralhar")) {
            self.play_list(i, 0, true, &ctx);
            return;
        }
        if button(2., tr("Adicionar"))
            && let Some(paths) = rfd::FileDialog::new().add_filter(tr("Músicas"), tags::EXT).pick_files()
        {
            self.add_files(&ctx, &paths);
            return;
        }
        if button(3., tr("Exportar"))
            && let Some(file) = dialog().set_file_name(format!("{}.m3u8", tr("Playlist"))).save_file()
        {
            if playlists::export(&file, &l.all[i]).is_err() {
                self.say(&ctx, tr("Não foi possível exportar a playlist"))
            }
            return;
        }
        let count = l.all[i].paths.len();
        if count == 0 {
            d::para(ui, x, 164., w, tr("Adicione músicas ou arraste arquivos para cá."), 15., hue().sub);
            return;
        }
        let mut play = None;
        let mut remove = None;
        let mut dest = None;
        let area = r(x, 150., w, b - 160.);
        let height = shelf::queue_h();
        ui.scope_builder(UiBuilder::new().max_rect(area), |ui| {
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            ScrollArea::vertical().id_salt(("playlist", i)).auto_shrink([false, false]).show_rows(ui, height, count, |ui, range| {
                for n in range {
                    let (q, _) = ui.allocate_exact_size(vec2(w - 12., height), Sense::hover());
                    let p = &self.lists.all[i].paths[n];
                    let grip = r(x, q.top(), 34., height);
                    let drag = ui.interact(grip, ui.scope_id().with(("move", n)), Sense::drag()).on_hover_cursor(CursorIcon::Grab).on_hover_text(tr("Arraste para ordenar"));
                    d::icon(ui, grip.center(), "\u{e700}", 14., hue().sub);
                    if drag.drag_started() {
                        self.lists.drag = Some(n)
                    }
                    if self.lists.drag.is_some()
                        && let Some(pos) = d::pointer(ui)
                        && q.contains(pos)
                    {
                        dest = Some(n);
                        d::edge(ui, q.shrink(1.), 8, Stroke::new(1.5, hue().ember));
                        if pos.y < area.top() + 20. {
                            ui.scroll_with_delta(vec2(0., 10.))
                        }
                        if pos.y > area.bottom() - 20. {
                            ui.scroll_with_delta(vec2(0., -10.))
                        }
                    }
                    let inner = q.with_min_x(x + 36.).with_max_x(q.right() - 38.);
                    let (name, who, secs) = self.lib.get(p).map(|t| (t.meta.title.clone(), t.meta.artist.clone(), t.meta.secs)).unwrap_or_else(|| (tags::nice(&tags::stem(p)), tags::folder_name(p), 0.));
                    if self.lists.available.get(n) == Some(&true) {
                        let on = self.local() && self.now.path.as_ref() == Some(p);
                        let art = self.lib.by_path.get(p).copied().and_then(|j| self.cover(j, false)).map(|c| (c.tex.id(), c.tex.size_vec2()));
                        if self.queue_row(ui, inner, n, if on { n } else { usize::MAX }, art, &name, &who, secs, self.now.playing) {
                            play = Some(n)
                        }
                    } else {
                        d::text(ui, inner.left() + 12., q.center().y, inner.width() - 170., &name, font(14.), hue().sub);
                        d::text(ui, inner.right() - 148., q.center().y, 144., if self.lists.available.is_empty() { "…" } else { tr("Indisponível") }, font(13.), hue().sub);
                    }
                    if d::tool(ui, pos2(q.right() - 18., q.center().y), ic::CLOSE, tr("Remover da playlist"), false, true) {
                        remove = Some(n)
                    }
                }
            });
        });
        let l = &mut self.lists;
        if let Some(n) = remove {
            l.all[i].paths.remove(n);
            l.changed()
        } else if ui.input(|v| v.pointer.any_released())
            && let Some(from) = l.drag.take()
            && let Some(to) = dest
        {
            l.all[i].move_to(from, to);
            l.changed()
        } else if let Some(n) = play {
            self.play_list(i, n, false, &ctx)
        }
    }
}
