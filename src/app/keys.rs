//! Atalhos do teclado, que a pessoa pode trocar.
use super::*;

/// Nome guardado, nome na tela e combinação de fábrica.
pub const ACTIONS: [(&str, &str, &str); 13] = [
    ("tocar", mark("Tocar ou pausar"), "Space"),
    ("proxima", mark("Próxima música"), "Ctrl+Right"),
    ("anterior", mark("Música anterior"), "Ctrl+Left"),
    ("mais", mark("Aumentar o volume"), "Ctrl+Up"),
    ("menos", mark("Diminuir o volume"), "Ctrl+Down"),
    ("mudo", mark("Silenciar"), "Ctrl+Shift+M"),
    ("curtir", mark("Curtir"), "Ctrl+L"),
    ("busca", mark("Buscar"), "Ctrl+F"),
    ("musica", mark("Abrir a tela da música"), "Ctrl+T"),
    ("fila", mark("Abrir a fila"), "Ctrl+Q"),
    ("mini", mark("Mini player"), "Ctrl+M"),
    ("voltar", mark("Voltar"), "Alt+Left"),
    ("ajustes", mark("Abrir os ajustes"), "Ctrl+Comma"),
];
/// Valem mesmo com o cursor num campo de texto.
const ALWAYS: [&str; 4] = ["busca", "mini", "ajustes", "mudo"];

/// Teclas de uma combinação: Ctrl, Alt, Shift e a tecla.
pub type Combo = (bool, bool, bool, Key);
pub fn parse(s: &str) -> Option<Combo> {
    let mut c = (false, false, false);
    let mut parts = s.split('+').peekable();
    while let Some(p) = parts.next() {
        match p {
            "Ctrl" => c.0 = true,
            "Alt" => c.1 = true,
            "Shift" => c.2 = true,
            k if parts.peek().is_none() => return Key::from_name(k).map(|k| (c.0, c.1, c.2, k)),
            _ => return None,
        }
    }
    None
}
pub fn write(c: &Combo) -> String {
    [(c.0, "Ctrl+"), (c.1, "Alt+"), (c.2, "Shift+")].iter().filter(|x| x.0).map(|x| x.1).collect::<String>() + c.3.name()
}
pub fn factory(id: &str) -> Combo {
    ACTIONS.iter().find(|a| a.0 == id).and_then(|a| parse(a.2)).unwrap_or((false, false, false, Key::F20))
}
/// Como aparece na tela.
pub fn label(c: &Combo) -> String {
    let key = match c.3 {
        Key::Space => tr("Espaço|tecla"),
        Key::ArrowRight => "→",
        Key::ArrowLeft => "←",
        Key::ArrowUp => "↑",
        Key::ArrowDown => "↓",
        Key::Backspace => tr("Apagar|tecla"),
        Key::Comma => ",",
        Key::Period => ".",
        k => k.symbol_or_name(),
    };
    [(c.0, "Ctrl + "), (c.1, "Alt + "), (c.2, "Shift + ")].iter().filter(|x| x.0).map(|x| x.1).collect::<String>() + key
}
fn combo(k: Key, m: &Modifiers) -> Combo {
    (m.ctrl || m.command, m.alt, m.shift, k)
}

impl App {
    pub(super) fn binding(&self, id: &str) -> Combo {
        self.prefs.keys.get(id).and_then(|s| parse(s)).unwrap_or_else(|| factory(id))
    }
    /// Quem já usa a combinação, fora `id`.
    pub(super) fn owner(&self, c: &Combo, id: &str) -> Option<&'static str> {
        ACTIONS.iter().find(|a| a.0 != id && self.binding(a.0) == *c).map(|a| tr(a.1))
    }
    pub(super) fn shortcuts(&mut self, ctx: &Context) {
        if let Some(id) = self.capture {
            if self.page != Page::Settings {
                self.capture = None
            } else {
                return self.capture_key(ctx, id);
            }
        }
        let typing = ctx.text_edit_focused();
        // Um clique também dá foco ao botão; só quem anda com Tab espera que Espaço o aperte.
        ctx.input(|i| {
            if i.pointer.any_pressed() {
                self.tabbed = false
            } else if i.key_pressed(Key::Tab) {
                self.tabbed = true
            }
        });
        let focused = self.tabbed && ctx.memory(|m| m.focused().is_some());
        let all: Vec<(&str, Combo)> = ACTIONS.iter().map(|a| (a.0, self.binding(a.0))).collect();
        let mut hits = vec![];
        if self.page != Page::Welcome {
            ctx.input_mut(|i| {
                i.events.retain(|e| {
                    let Event::Key { key, pressed: true, repeat, modifiers, .. } = e else { return true };
                    if self.page == Page::Galaxy
                        && (!modifiers.ctrl && !modifiers.alt || *key == Key::F)
                        && matches!(key, Key::ArrowLeft | Key::ArrowRight | Key::ArrowUp | Key::ArrowDown | Key::Escape | Key::Enter | Key::Plus | Key::Minus | Key::Equals | Key::Home | Key::F)
                    {
                        return true;
                    }
                    let c = combo(*key, modifiers);
                    let Some((id, _)) = all.iter().find(|a| a.1 == c) else { return true };
                    // Sem Ctrl nem Alt, a tecla é de quem está com o foco.
                    if typing && !ALWAYS.contains(id) || (typing || focused) && !c.0 && !c.1 {
                        return true;
                    }
                    // Segurar a tecla só repete o volume.
                    if !repeat || matches!(*id, "mais" | "menos") {
                        hits.push(*id)
                    }
                    false
                })
            })
        }
        for id in hits {
            self.run_key(ctx, id)
        }
        if ctx.input(|i| i.pointer.button_clicked(PointerButton::Extra1)) && self.page != Page::Welcome {
            self.go_back()
        }
        self.dropped(ctx)
    }
    fn run_key(&mut self, ctx: &Context, id: &str) {
        let normal = !self.mini;
        match id {
            "tocar" => self.toggle(),
            "proxima" => self.skip(true),
            "anterior" => self.skip(false),
            "mais" => self.nudge(0.05),
            "menos" => self.nudge(-0.05),
            "mudo" => self.hush_toggle(),
            "curtir" => self.like_now(),
            "mini" => self.compact(ctx),
            "busca" if normal => {
                if !matches!(self.page, Page::Home | Page::Songs | Page::Albums | Page::Artists | Page::Review) {
                    self.query.clear();
                    self.go(Page::Home)
                }
                ctx.memory_mut(|m| m.request_focus(Id::unique("busca")))
            }
            "musica" if normal => {
                if self.page == Page::Now {
                    self.go_back()
                } else {
                    self.go(Page::Now)
                }
            }
            "fila" if normal => {
                if self.page == Page::Queue {
                    self.go_back()
                } else {
                    self.go(Page::Queue)
                }
            }
            "voltar" if normal => self.go_back(),
            "ajustes" if normal => self.go(Page::Settings),
            _ => {}
        }
    }
    fn capture_key(&mut self, ctx: &Context, id: &'static str) {
        let mut got = None;
        ctx.input_mut(|i| {
            i.events.retain(|e| match e {
                Event::Key { key, pressed: true, modifiers, .. } => {
                    got = Some(combo(*key, modifiers));
                    false
                }
                Event::Text(_) | Event::Copy | Event::Cut | Event::Paste(_) => false,
                _ => true,
            })
        });
        let Some(c) = got else { return };
        if c.3 == Key::Escape {
            return self.capture = None;
        }
        // Estas o Lume e o Windows usam para andar pela tela.
        if matches!(c.3, Key::Tab | Key::Enter) || c == (false, true, false, Key::F4) {
            return self.say(ctx, tr("Essa tecla não pode ser usada"));
        }
        if let Some(o) = self.owner(&c, id) {
            return self.say(ctx, trf("Essas teclas já são de “{}”", &[&o]));
        }
        if c == factory(id) {
            self.prefs.keys.remove(id);
        } else {
            self.prefs.keys.insert(id.into(), write(&c));
        }
        self.capture = None;
        self.dirty = true
    }
    pub(super) fn nudge(&mut self, by: f32) {
        // Em passos de 5%, para não sobrar volume quebrado.
        let v = ((self.prefs.volume + by) * 20.).round() / 20.;
        self.set_volume(v.clamp(0., 1.))
    }
    pub(super) fn hush_toggle(&mut self) {
        let v = self.prefs.volume;
        if v > 0.001 {
            self.old_volume = v
        }
        self.set_volume(if v > 0.001 { 0. } else { self.old_volume.max(0.1) })
    }
    /// Curte ou descurte a música que está na barra. Devolve se ela está curtida, quando dá para saber.
    pub(super) fn liked_now(&self) -> Option<bool> {
        if self.tube {
            (self.web.logged() && !self.web.song.video.is_empty()).then(|| self.web.liked())
        } else if self.local() {
            self.now.path.as_ref().map(|p| self.prefs.likes.contains(p))
        } else {
            None
        }
    }
    pub(super) fn like_now(&mut self) {
        if self.liked_now().is_none() {
        } else if self.tube {
            self.web.like()
        } else if let Some(p) = self.now.path.clone() {
            self.like(&p)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn combos() {
        for (_, _, s) in ACTIONS {
            let c = parse(s).unwrap_or_else(|| panic!("{s}"));
            assert_eq!(parse(&write(&c)), Some(c), "{s}")
        }
        // Nenhuma combinação de fábrica se repete.
        let all: HashSet<String> = ACTIONS.iter().map(|a| write(&factory(a.0))).collect();
        assert_eq!(all.len(), ACTIONS.len());
        assert!(parse("").is_none() && parse("Ctrl+").is_none() && parse("Foo+F").is_none());
        assert_eq!(label(&factory("mudo")), "Ctrl + Shift + M")
    }
}
