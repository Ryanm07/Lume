//! Área de notificação. Os comandos voltam ao loop da janela, inclusive quando ela está oculta.
use crate::lang::tr;
use std::{
    cell::RefCell,
    sync::OnceLock,
    time::{Duration, Instant},
};
use windows::{
    Win32::{
        Foundation::*,
        UI::{Shell::*, WindowsAndMessaging::*},
    },
    core::{HSTRING, w},
};
const MESSAGE: u32 = WM_APP + 741;
const SHOW: u32 = WM_APP + 742;
const ID: usize = 0x4c554d45;
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    Open,
    Toggle,
    Next,
    Prev,
    Exit,
    Restart,
}
fn command(id: i32) -> Option<Action> {
    match id {
        1 => Some(Action::Open),
        2 => Some(Action::Toggle),
        3 => Some(Action::Next),
        4 => Some(Action::Prev),
        5 => Some(Action::Exit),
        _ => None,
    }
}
fn popup(h: HWND) -> Option<Action> {
    unsafe {
        let mut p = POINT::default();
        GetCursorPos(&mut p).ok()?;
        let menu = CreatePopupMenu().ok()?;
        let names = [tr("Abrir|bandeja"), tr("Tocar/Pausar"), tr("Próxima"), tr("Anterior"), tr("Sair|bandeja")];
        for (i, s) in names.into_iter().enumerate() {
            if i == 4 {
                let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
            }
            let _ = AppendMenuW(menu, MF_STRING, i + 1, &HSTRING::from(s));
        }
        let _ = SetForegroundWindow(h);
        let id = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON, p.x, p.y, None, h, None);
        let _ = DestroyMenu(menu);
        let _ = PostMessageW(Some(h), WM_NULL, WPARAM(0), LPARAM(0));
        command(id.0)
    }
}
type Callback = Box<dyn Fn(Action)>;
thread_local! {static SEND:RefCell<Option<Callback>>=const{RefCell::new(None)};}
static INSTANCE: OnceLock<HSTRING> = OnceLock::new();
pub(crate) fn instance(name: HSTRING, existing: bool) {
    let _ = INSTANCE.set(name);
    if !existing {
        return;
    }
    unsafe extern "system" fn find(h: HWND, _: LPARAM) -> windows::core::BOOL {
        unsafe {
            if !GetPropW(h, INSTANCE.get().unwrap()).is_invalid() {
                let mut pid = 0;
                GetWindowThreadProcessId(h, Some(&mut pid));
                let _ = AllowSetForegroundWindow(pid);
                let _ = PostMessageW(Some(h), SHOW, WPARAM(0), LPARAM(0));
                return false.into();
            }
        }
        true.into()
    }
    unsafe {
        let _ = EnumWindows(Some(find), LPARAM(0));
    }
}
unsafe extern "system" fn callback(h: HWND, msg: u32, w: WPARAM, l: LPARAM, _: usize, created: usize) -> LRESULT {
    let action = match msg {
        SHOW => Some(Action::Open),
        MESSAGE if w.0 == ID => match l.0 as u32 {
            WM_LBUTTONUP => Some(Action::Open),
            WM_RBUTTONUP | WM_CONTEXTMENU => popup(h),
            _ => None,
        },
        #[cfg(feature = "roteiro")]
        m if m == MESSAGE + 2 => command(w.0 as i32),
        m if created != 0 && m as usize == created => Some(Action::Restart),
        _ => return unsafe { DefSubclassProc(h, msg, w, l) },
    };
    if let Some(a) = action {
        SEND.with_borrow(|s| {
            if let Some(send) = s {
                send(a)
            }
        })
    }
    LRESULT(0)
}
pub(crate) struct Tray {
    icon: NOTIFYICONDATAW,
    hooked: bool,
    visible: bool,
    retry: Option<Instant>,
}
impl Tray {
    pub fn new(hwnd: isize, send: impl Fn(Action) + 'static) -> Self {
        let h = HWND(hwnd as _);
        unsafe {
            let created = RegisterWindowMessageW(w!("TaskbarCreated"));
            SEND.set(Some(Box::new(send)));
            let hooked = SetWindowSubclass(h, Some(callback), ID, created as usize).as_bool();
            if hooked && let Some(key) = INSTANCE.get() {
                let _ = SetPropW(h, key, Some(HANDLE(1usize as _)));
            }
            let mut icon = NOTIFYICONDATAW { cbSize: size_of::<NOTIFYICONDATAW>() as u32, hWnd: h, uID: ID as u32, uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP, uCallbackMessage: MESSAGE, ..Default::default() };
            let mut tip = [0; 128];
            for (to, x) in tip.iter_mut().zip("Lume".encode_utf16()) {
                *to = x
            }
            icon.szTip = tip;
            Self { icon, hooked, visible: false, retry: None }
        }
    }
    pub fn ready(&self) -> bool {
        self.hooked
    }
    pub fn restart(&mut self) {
        self.visible = false;
        self.retry = None
    }
    pub fn sync(&mut self, on: bool, ctx: &egui::Context) -> bool {
        if !on {
            if self.visible {
                unsafe {
                    let _ = Shell_NotifyIconW(NIM_DELETE, &self.icon);
                }
            }
            self.restart();
            return false;
        }
        if !self.hooked {
            return false;
        }
        if !self.visible {
            if let Some(at) = self.retry
                && at > Instant::now()
            {
                ctx.request_repaint_after(at.saturating_duration_since(Instant::now()));
                return false;
            }
            unsafe {
                let h = self.icon.hWnd;
                let mut icon = SendMessageW(h, WM_GETICON, Some(WPARAM(ICON_SMALL as usize)), None);
                if icon.0 == 0 {
                    icon = SendMessageW(h, WM_GETICON, Some(WPARAM(ICON_BIG as usize)), None)
                }
                self.icon.hIcon = if icon.0 == 0 { LoadIconW(None, IDI_APPLICATION).unwrap_or_default() } else { HICON(icon.0 as _) };
                self.visible = Shell_NotifyIconW(NIM_ADD, &self.icon).as_bool() || Shell_NotifyIconW(NIM_MODIFY, &self.icon).as_bool();
            }
            #[cfg(feature = "roteiro")]
            eprintln!("bandeja: icone={}", self.visible);
            if !self.visible {
                self.retry = Some(Instant::now() + Duration::from_secs(2));
                ctx.request_repaint_after(Duration::from_secs(2))
            }
        }
        self.visible
    }
}
impl Drop for Tray {
    fn drop(&mut self) {
        unsafe {
            if self.visible {
                let _ = Shell_NotifyIconW(NIM_DELETE, &self.icon);
            }
            if self.hooked {
                if let Some(key) = INSTANCE.get() {
                    let _ = RemovePropW(self.icon.hWnd, key);
                }
                let _ = RemoveWindowSubclass(self.icon.hWnd, Some(callback), ID);
            }
        }
        SEND.set(None)
    }
}
