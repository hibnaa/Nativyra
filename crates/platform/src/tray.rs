//! Notification area icon. Its menu blocks the thread that shows it, so the
//! icon lives on a thread of its own with a hidden window.
#![allow(unsafe_code)]
use crate::{ServiceError, TrayEvent, TrayItem, TrayOptions, dialog::wide};
use std::{
    cell::RefCell,
    ptr::{null, null_mut},
    sync::mpsc,
    thread::JoinHandle,
};
use windows_sys::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM},
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            Shell::{
                NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_SHOWTIP, NIF_TIP, NIIF_INFO,
                NIIF_RESPECT_QUIET_TIME, NIM_ADD, NIM_DELETE, NIM_MODIFY, NIM_SETVERSION,
                NIN_BALLOONUSERCLICK, NIN_SELECT, NOTIFYICON_VERSION_4, NOTIFYICONDATAW,
                Shell_NotifyIconW,
            },
            WindowsAndMessaging::{
                AppendMenuW, CreateIcon, CreatePopupMenu, CreateWindowExW, DefWindowProcW,
                DestroyIcon, DestroyMenu, DestroyWindow, DispatchMessageW, EndMenu, GetCursorPos,
                GetMessageW, HICON, IDI_APPLICATION, LoadIconW, MF_CHECKED, MF_GRAYED,
                MF_SEPARATOR, MF_STRING, MSG, PostMessageW, PostQuitMessage, RegisterClassW,
                RegisterWindowMessageW, SetForegroundWindow, TPM_NONOTIFY, TPM_RETURNCMD,
                TPM_RIGHTBUTTON, TrackPopupMenu, TranslateMessage, WM_APP, WM_CLOSE,
                WM_CONTEXTMENU, WM_DESTROY, WM_NULL, WNDCLASSW, WS_EX_TOOLWINDOW, WS_POPUP,
            },
        },
    },
    core::{PCWSTR, w},
};

pub(crate) const CLASS: PCWSTR = w!("NativyraTray");
/// Sent by the shell for clicks on the icon.
pub(crate) const CLICK: u32 = WM_APP + 1;
/// Commands are waiting.
const COMMAND: u32 = WM_APP + 2;
/// Activated with the keyboard, `NIN_SELECT | NINF_KEY`.
const NIN_KEYSELECT: u32 = NIN_SELECT | 1;

enum Command {
    Menu(Vec<TrayItem>),
    Tooltip(String),
    Notify(String, String),
}

/// An icon in the notification area. It disappears when this is dropped.
pub struct Tray {
    window: isize,
    commands: mpsc::Sender<Command>,
    thread: Option<JoinHandle<()>>,
}
impl Tray {
    /// Events arrive on another thread, so the callback should only queue them.
    pub fn new(
        options: TrayOptions,
        event: impl Fn(TrayEvent) + Send + 'static,
    ) -> Result<Self, ServiceError> {
        if let Some((pixels, w, h)) = &options.icon {
            let size = u64::from(*w) * u64::from(*h) * 4;
            if !(1..=256).contains(w) || !(1..=256).contains(h) || size != pixels.len() as u64 {
                return Err(ServiceError::Failed("invalid icon size".into()));
            }
        }
        let (commands, inbox) = mpsc::channel();
        let (ready, started) = mpsc::channel();
        let failed = |e: std::io::Error| ServiceError::Failed(e.to_string());
        let thread = std::thread::Builder::new()
            .name("nativyra-tray".into())
            .spawn(move || serve(options, Box::new(event), inbox, &ready))
            .map_err(failed)?;
        let window = started
            .recv()
            .unwrap_or_else(|_| Err(std::io::Error::other("tray thread ended")))
            .map_err(failed)?;
        Ok(Self {
            window,
            commands,
            thread: Some(thread),
        })
    }
    pub fn set_menu(&self, menu: Vec<TrayItem>) {
        self.send(Command::Menu(menu))
    }
    /// Up to 127 UTF-16 units are shown.
    pub fn set_tooltip(&self, tooltip: impl Into<String>) {
        self.send(Command::Tooltip(tooltip.into()))
    }
    /// Show a notification, unless the user silenced them. Long text is cut at
    /// 63 units for the title and 255 for the text.
    pub fn notify(&self, title: impl Into<String>, text: impl Into<String>) {
        self.send(Command::Notify(title.into(), text.into()))
    }
    fn send(&self, command: Command) {
        if self.commands.send(command).is_ok() {
            self.post(COMMAND);
        }
    }
    fn post(&self, message: u32) {
        // SAFETY: the message carries no pointers. The window lives until
        // Drop asks its thread to end.
        unsafe { PostMessageW(self.window as HWND, message, 0, 0) };
    }
}
impl Drop for Tray {
    fn drop(&mut self) {
        self.post(WM_CLOSE);
        // The icon would stay visible if the process ended before the thread.
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

struct State {
    data: NOTIFYICONDATAW,
    owned_icon: Option<HICON>,
    menu: Vec<TrayItem>,
    inbox: mpsc::Receiver<Command>,
    event: std::rc::Rc<dyn Fn(TrayEvent)>,
    /// Broadcast when the shell restarts and has lost all icons.
    restarted: u32,
}
thread_local!(static STATE: RefCell<Option<State>> = const { RefCell::new(None) });

/// Copy text into a fixed field, keeping whole characters and the final zero.
fn copy<const N: usize>(field: &mut [u16; N], text: &str) {
    *field = [0; N];
    let mut length = 0;
    for c in text.chars().filter(|&c| c != '\0') {
        if length + c.len_utf16() >= N {
            break;
        }
        length += c.encode_utf16(&mut field[length..]).len();
    }
}
fn notify_icon(action: u32, data: &NOTIFYICONDATAW) -> bool {
    // SAFETY: the structure is initialized and states its own size.
    unsafe { Shell_NotifyIconW(action, data) != 0 }
}
fn create_icon(pixels: &[u8], width: u32, height: u32) -> Option<HICON> {
    let colors: Vec<u8> = pixels
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|&[r, g, b, a]| [b, g, r, a])
        .collect();
    // One bit per pixel in rows of whole words. Alpha decides instead.
    let mask = vec![0u8; (width.div_ceil(16) * 2 * height) as usize];
    // SAFETY: both buffers have the size implied by the dimensions and bit
    // depths, and are copied.
    let icon = unsafe {
        CreateIcon(
            null_mut(),
            width as i32,
            height as i32,
            1,
            32,
            mask.as_ptr(),
            colors.as_ptr(),
        )
    };
    (!icon.is_null()).then_some(icon)
}
impl State {
    fn add(&self) -> bool {
        notify_icon(NIM_ADD, &self.data) && notify_icon(NIM_SETVERSION, &self.data)
    }
    fn apply(&mut self) {
        while let Ok(command) = self.inbox.try_recv() {
            match command {
                Command::Menu(menu) => self.menu = menu,
                Command::Tooltip(text) => {
                    copy(&mut self.data.szTip, &text);
                    notify_icon(NIM_MODIFY, &self.data);
                }
                Command::Notify(title, text) => {
                    // Not kept, or a later change would show it again.
                    let mut data = self.data;
                    data.uFlags |= NIF_INFO;
                    data.dwInfoFlags = NIIF_INFO | NIIF_RESPECT_QUIET_TIME;
                    copy(&mut data.szInfoTitle, &title);
                    copy(&mut data.szInfo, &text);
                    notify_icon(NIM_MODIFY, &data);
                }
            }
        }
    }
}
impl Drop for State {
    fn drop(&mut self) {
        notify_icon(NIM_DELETE, &self.data);
        if let Some(icon) = self.owned_icon {
            // SAFETY: created by `create_icon` and no longer shown.
            unsafe { DestroyIcon(icon) };
        }
    }
}

fn serve(
    options: TrayOptions,
    event: Box<dyn Fn(TrayEvent)>,
    inbox: mpsc::Receiver<Command>,
    ready: &mpsc::Sender<std::io::Result<isize>>,
) {
    // SAFETY: the class name and procedure are static. Registering twice
    // fails without harm. The window is hidden and destroyed by its procedure.
    let window = unsafe {
        let instance = GetModuleHandleW(null());
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(procedure),
            hInstance: instance,
            lpszClassName: CLASS,
            ..Default::default()
        });
        CreateWindowExW(
            WS_EX_TOOLWINDOW,
            CLASS,
            null(),
            WS_POPUP,
            0,
            0,
            0,
            0,
            null_mut(),
            null_mut(),
            instance,
            null(),
        )
    };
    if window.is_null() {
        let _ = ready.send(Err(std::io::Error::last_os_error()));
        return;
    }
    let owned_icon = options
        .icon
        .and_then(|(pixels, w, h)| create_icon(&pixels, w, h));
    let mut data = NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: window,
        uID: 1,
        uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_SHOWTIP,
        uCallbackMessage: CLICK,
        // SAFETY: loads a shared system icon.
        hIcon: owned_icon.unwrap_or_else(|| unsafe { LoadIconW(null_mut(), IDI_APPLICATION) }),
        ..Default::default()
    };
    data.Anonymous.uVersion = NOTIFYICON_VERSION_4;
    copy(&mut data.szTip, &options.tooltip);
    let state = State {
        data,
        owned_icon,
        menu: options.menu,
        inbox,
        event: event.into(),
        // SAFETY: the name is static.
        restarted: unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) },
    };
    let added = state.add();
    STATE.set(Some(state));
    if !added {
        STATE.set(None);
        // SAFETY: the window was created above on this thread.
        unsafe { DestroyWindow(window) };
        let _ = ready.send(Err(std::io::Error::other("the shell refused the icon")));
        return;
    }
    let _ = ready.send(Ok(window as isize));
    let mut message = MSG::default();
    // SAFETY: a standard message loop with a valid message buffer.
    unsafe {
        while GetMessageW(&mut message, null_mut(), 0, 0) > 0 {
            TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
}

/// Run with the state, which must not be borrowed while menus are open.
fn with<T>(run: impl FnOnce(&mut State) -> T) -> Option<T> {
    STATE.with_borrow_mut(|state| state.as_mut().map(run))
}
fn emit(event: TrayEvent) {
    if let Some(callback) = with(|s| s.event.clone()) {
        callback(event)
    }
}
fn show_menu(window: HWND) {
    let items = with(|s| s.menu.clone()).unwrap_or_default();
    if items.is_empty() {
        return;
    }
    // SAFETY: the menu lives until DestroyMenu, and labels are copied by it.
    // Foreground and the empty message are required for the menu to close when
    // the user clicks elsewhere.
    let chosen = unsafe {
        let menu = CreatePopupMenu();
        for (i, item) in items.iter().enumerate() {
            if item.label.is_empty() {
                AppendMenuW(menu, MF_SEPARATOR, 0, null());
                continue;
            }
            let mut flags = MF_STRING;
            if !item.enabled {
                flags |= MF_GRAYED;
            }
            if item.checked {
                flags |= MF_CHECKED;
            }
            // A single ampersand would underline the next letter.
            let label = wide(item.label.replace('&', "&&"));
            AppendMenuW(menu, flags, i + 1, label.as_ptr());
        }
        let mut at = POINT::default();
        GetCursorPos(&mut at);
        SetForegroundWindow(window);
        let flags = TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON;
        let chosen = TrackPopupMenu(menu, flags, at.x, at.y, 0, window, null());
        PostMessageW(window, WM_NULL, 0, 0);
        DestroyMenu(menu);
        chosen
    };
    if chosen > 0
        && let Some(item) = items.get(chosen as usize - 1)
    {
        emit(TrayEvent::Menu(item.id));
    }
}

unsafe extern "system" fn procedure(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match message {
        CLICK => match l as u32 & 0xffff {
            WM_CONTEXTMENU => show_menu(window),
            NIN_SELECT | NIN_KEYSELECT => emit(TrayEvent::Activated),
            NIN_BALLOONUSERCLICK => emit(TrayEvent::NotificationClicked),
            _ => {}
        },
        COMMAND => {
            with(State::apply);
        }
        // SAFETY: closes an open menu of this thread, then the own window.
        WM_CLOSE => unsafe {
            EndMenu();
            DestroyWindow(window);
        },
        WM_DESTROY => {
            STATE.set(None);
            // SAFETY: ends the message loop of this thread.
            unsafe { PostQuitMessage(0) };
        }
        _ => {
            // Registered messages start at 0xc000.
            if message >= 0xc000
                && with(|s| s.restarted == message && s.add()).is_some_and(|added| added)
            {
                return 0;
            }
            // SAFETY: forwards the arguments of this call.
            return unsafe { DefWindowProcW(window, message, w, l) };
        }
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn long_text_is_cut_between_characters() {
        let mut field = [7u16; 6];
        copy(&mut field, "ab\0cde😀");
        assert_eq!(field, [97, 98, 99, 100, 101, 0]);
        copy(&mut field, "abcd😀");
        assert_eq!(field, [97, 98, 99, 100, 0, 0]);
        copy(&mut field, "");
        assert_eq!(field, [0; 6]);
    }
    #[test]
    fn malformed_icons_are_refused() {
        for icon in [(vec![0; 15], 2, 2), (vec![], 0, 0), (vec![0; 4], 257, 1)] {
            let options = TrayOptions {
                icon: Some(icon),
                ..Default::default()
            };
            assert!(Tray::new(options, |_| {}).is_err());
        }
    }
}
