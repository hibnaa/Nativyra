//! Sends the messages of rare system events to a window of this process. The
//! system itself is not affected.
#![allow(unsafe_code)]
use std::{
    ffi::c_void,
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Foundation::{HWND, POINT, RECT},
    Graphics::Gdi::{ClientToScreen, GetDC, GetPixel, ReleaseDC},
    System::Threading::GetCurrentProcessId,
    UI::{
        HiDpi::GetDpiForWindow,
        Input::KeyboardAndMouse::{
            GetKeyboardState, MAPVK_VK_TO_VSC, MapVirtualKeyW, SetKeyboardState, VK_CONTROL,
        },
        Input::Pointer::{
            InitializeTouchInjection, InjectTouchInput, POINTER_FLAG_DOWN, POINTER_FLAG_INCONTACT,
            POINTER_FLAG_INRANGE, POINTER_FLAG_UP, POINTER_FLAG_UPDATE, POINTER_TOUCH_INFO,
            TOUCH_FEEDBACK_NONE,
        },
        WindowsAndMessaging::{
            FindWindowW, GetClientRect, GetWindowRect, GetWindowThreadProcessId, HWND_TOPMOST,
            IsWindowVisible, PBT_APMRESUMEAUTOMATIC, PT_TOUCH, PostMessageW, SW_SHOWMINNOACTIVE,
            SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SendMessageW, SetWindowPos,
            ShowWindow, WM_CLOSE, WM_COMMAND, WM_CONTEXTMENU, WM_DPICHANGED, WM_ENDSESSION,
            WM_KEYDOWN, WM_KEYUP, WM_KILLFOCUS, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEHWHEEL,
            WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_NCACTIVATE, WM_POWERBROADCAST, WM_QUERYENDSESSION,
            WM_SETFOCUS, WM_SETTINGCHANGE, WindowFromPoint,
        },
    },
};

#[derive(Clone, Copy, Debug)]
pub enum Event {
    /// Tell the window that it got or lost the keyboard focus.
    Active(bool),
    Close,
    /// Minimize or restore without taking the focus.
    Minimize(bool),
    Resume,
    SettingChange,
    /// Press or release the primary button at the last `MouseMove`.
    Button(bool),
    /// Queue a press and release of a letter or digit key. Text input is
    /// translated from the queue, so this returns before it is handled.
    Key(u8),
    /// Physical client coordinates below 32768.
    MouseMove(u16, u16),
    /// The result is false when the application refuses.
    QueryEndSession,
    EndSession(bool),
    /// The window moved to a display with this many dots per inch. The system
    /// suggests a window of the same visible size.
    Dpi(u16),
    /// Notches away from the user.
    Wheel(i16),
    /// Notches to the right.
    TiltWheel(i16),
}

pub fn visible(window: isize) -> bool {
    // SAFETY: only takes a window handle, which may be stale.
    unsafe { IsWindowVisible(window as _) != 0 }
}
/// Physical size of the client area.
pub fn client_size(window: isize) -> (i32, i32) {
    let mut area = RECT::default();
    // SAFETY: `area` outlives the call.
    unsafe { GetClientRect(window as _, &mut area) };
    (area.right, area.bottom)
}

/// Let the calling thread believe that Control is held, for the keys it handles
/// next. Other threads and programs do not see this.
pub fn hold_control(held: bool) {
    let mut keys = [0; 256];
    // SAFETY: both calls take 256 bytes that outlive them.
    unsafe {
        GetKeyboardState(keys.as_mut_ptr());
        keys[usize::from(VK_CONTROL)] = if held { 0x80 } else { 0 };
        SetKeyboardState(keys.as_ptr());
    }
}
/// Color of a client pixel as 0x00RRGGBB, as the window last drew it.
pub fn pixel(window: isize, x: i32, y: i32) -> u32 {
    // SAFETY: the context belongs to this call and is released. Reading
    // outside the window gives an invalid color.
    let color = unsafe {
        let context = GetDC(window as _);
        let color = GetPixel(context, x, y);
        ReleaseDC(window as _, context);
        color
    };
    color.swap_bytes() >> 8
}

/// A top-level window of this process.
pub fn find(title: &str) -> Option<isize> {
    let title: Vec<u16> = title.encode_utf16().chain([0]).collect();
    let mut process = 0;
    // SAFETY: the title ends with zero, and `process` outlives the call.
    let window = unsafe {
        let window = FindWindowW(null(), title.as_ptr());
        GetWindowThreadProcessId(window, &mut process);
        window
    };
    // SAFETY: takes no arguments.
    let own = process == unsafe { GetCurrentProcessId() };
    (own && !window.is_null()).then_some(window as isize)
}

fn notches(count: i16) -> usize {
    usize::from((count * 120) as u16) << 16
}

/// Queue the command of a dialog button, such as IDOK (1) or IDYES (6).
pub fn command(dialog: isize, id: usize) -> bool {
    // SAFETY: the message carries no pointer.
    unsafe { PostMessageW(dialog as _, WM_COMMAND, id, 0) != 0 }
}

/// Send a mouse event of the shell to the tray icon of this process. A
/// context menu event opens the menu, and the keys then choose an entry.
pub fn tray(event: u32, keys: &[u16]) -> bool {
    let mut process = 0;
    // SAFETY: the class name is static, `process` outlives the call, and the
    // messages carry no pointers.
    unsafe {
        let window = FindWindowW(crate::tray::CLASS, null());
        GetWindowThreadProcessId(window, &mut process);
        if window.is_null() || process != GetCurrentProcessId() {
            return false;
        }
        let long = (1 << 16 | event) as isize;
        let mut sent = PostMessageW(window, crate::tray::CLICK, 0, long) != 0;
        for &key in keys {
            std::thread::sleep(std::time::Duration::from_millis(100));
            sent &= PostMessageW(window, WM_KEYDOWN, key.into(), 0) != 0;
        }
        sent
    }
}
pub const TRAY_SELECT: u32 = windows_sys::Win32::UI::Shell::NIN_SELECT;
pub const TRAY_MENU: u32 = WM_CONTEXTMENU;

/// Returns after the window handled the event.
pub fn send(window: isize, event: Event) -> bool {
    let mut long = 0;
    let (message, wide) = match event {
        Event::Minimize(minimize) => {
            let command = if minimize {
                SW_SHOWMINNOACTIVE
            } else {
                SW_SHOWNOACTIVATE
            };
            // SAFETY: only takes a window handle.
            return unsafe { ShowWindow(window as _, command) } != 0;
        }
        Event::Active(active) => {
            let message = if active { WM_SETFOCUS } else { WM_KILLFOCUS };
            // SAFETY: neither message carries a pointer.
            unsafe { SendMessageW(window as _, WM_NCACTIVATE, active.into(), 0) };
            (message, 0)
        }
        Event::Close => (WM_CLOSE, 0),
        Event::Dpi(dpi) => {
            let mut area = RECT::default();
            // SAFETY: `area` outlives both calls. SendMessage returns after a
            // window of this process has read it.
            return unsafe {
                GetWindowRect(window as _, &mut area);
                let old = GetDpiForWindow(window as _).max(1) as i32;
                area.right = area.left + (area.right - area.left) * i32::from(dpi) / old;
                area.bottom = area.top + (area.bottom - area.top) * i32::from(dpi) / old;
                let both = usize::from(dpi) << 16 | usize::from(dpi);
                SendMessageW(window as _, WM_DPICHANGED, both, &raw const area as isize) != 0
            };
        }
        Event::MouseMove(x, y) => {
            long = isize::from(x as i16) | isize::from(y as i16) << 16;
            (WM_MOUSEMOVE, 0)
        }
        Event::Button(pressed) => (
            if pressed {
                WM_LBUTTONDOWN
            } else {
                WM_LBUTTONUP
            },
            0,
        ),
        Event::Key(key) => {
            // SAFETY: neither message carries a pointer.
            return unsafe {
                let scan = MapVirtualKeyW(key.into(), MAPVK_VK_TO_VSC) as isize;
                let released = scan << 16 | 0xc000_0001;
                PostMessageW(window as _, WM_KEYDOWN, key.into(), scan << 16 | 1) != 0
                    // Leave time to queue the translated character.
                    && { std::thread::sleep(std::time::Duration::from_millis(50)); true }
                    && PostMessageW(window as _, WM_KEYUP, key.into(), released) != 0
            };
        }
        Event::SettingChange => (WM_SETTINGCHANGE, 0),
        Event::Resume => (WM_POWERBROADCAST, PBT_APMRESUMEAUTOMATIC as usize),
        Event::QueryEndSession => (WM_QUERYENDSESSION, 0),
        Event::EndSession(ending) => (WM_ENDSESSION, ending as usize),
        Event::Wheel(n) => (WM_MOUSEWHEEL, notches(n)),
        Event::TiltWheel(n) => (WM_MOUSEHWHEEL, notches(n)),
    };
    // SAFETY: none of these messages carries a pointer.
    unsafe { SendMessageW(window as _, message, wide, long) != 0 }
}

/// Touch the window at client positions as one finger that moves through them.
/// Refuses unless the window is on top at every point, so that no other
/// application is touched.
pub fn touch(window: isize, path: &[(i32, i32)]) -> bool {
    let window = window as HWND;
    let mut points = Vec::new();
    // SAFETY: raises an own window. The handle and points are checked below.
    unsafe {
        SetWindowPos(
            window,
            HWND_TOPMOST,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        );
        for &(x, y) in path {
            let mut point = POINT { x, y };
            if ClientToScreen(window, &mut point) == 0 || WindowFromPoint(point) != window {
                return false;
            }
            points.push(point);
        }
        if InitializeTouchInjection(1, TOUCH_FEEDBACK_NONE) == 0 {
            return false;
        }
    }
    let inject = |point: POINT, flags| {
        // SAFETY: the structure holds only integers and null handles.
        let mut contact: POINTER_TOUCH_INFO = unsafe { std::mem::zeroed() };
        contact.pointerInfo.pointerType = PT_TOUCH;
        contact.pointerInfo.ptPixelLocation = point;
        contact.pointerInfo.pointerFlags = flags;
        // SAFETY: passes one initialized contact.
        let done = unsafe { InjectTouchInput(1, &contact) } != 0;
        std::thread::sleep(std::time::Duration::from_millis(15));
        done
    };
    let (Some(&first), Some(&last)) = (points.first(), points.last()) else {
        return false;
    };
    let held = POINTER_FLAG_INRANGE | POINTER_FLAG_INCONTACT;
    let mut done = inject(first, held | POINTER_FLAG_DOWN);
    for &point in &points[1..] {
        done &= inject(point, held | POINTER_FLAG_UPDATE);
    }
    inject(last, POINTER_FLAG_UP) && done
}

/// Names of everything in the window that a screen reader finds. Turns on the
/// accessibility support of the window like a screen reader does.
pub fn names(window: isize) -> Vec<String> {
    use crate::dialog::{Apartment, Com, Unknown};
    use windows_sys::Win32::{
        Foundation::SysFreeString,
        System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance},
        UI::Accessibility::{CUIAutomation, TreeScope_Subtree},
    };
    use windows_sys::core::{GUID, HRESULT};
    // Slots in the order of UIAutomationClient.h.
    #[repr(C)]
    struct Automation {
        unknown: Unknown,
        skipped: [usize; 3],
        element_from_handle:
            unsafe extern "system" fn(*mut c_void, HWND, *mut *mut c_void) -> HRESULT,
        skipped_too: [usize; 14],
        create_true_condition: unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> HRESULT,
    }
    #[repr(C)]
    struct Element {
        unknown: Unknown,
        skipped: [usize; 3],
        find_all:
            unsafe extern "system" fn(*mut c_void, i32, *mut c_void, *mut *mut c_void) -> HRESULT,
        skipped_too: [usize; 16],
        name: unsafe extern "system" fn(*mut c_void, *mut *mut u16) -> HRESULT,
    }
    #[repr(C)]
    struct Elements {
        unknown: Unknown,
        length: unsafe extern "system" fn(*mut c_void, *mut i32) -> HRESULT,
        get: unsafe extern "system" fn(*mut c_void, i32, *mut *mut c_void) -> HRESULT,
    }
    const IID_AUTOMATION: GUID = GUID::from_u128(0x30cbe57d_d9d0_452a_ab13_7ac5ac4825ee);
    let find = || -> Result<Vec<String>, crate::ServiceError> {
        let _apartment = Apartment::enter()?;
        // SAFETY: each interface has the table named here, every out pointer
        // outlives its call, and names are copied before they are freed.
        unsafe {
            let automation = Com::<Automation>::create(|out| {
                let context = CLSCTX_INPROC_SERVER;
                CoCreateInstance(&CUIAutomation, null_mut(), context, &IID_AUTOMATION, out)
            })?;
            let (this, table) = (automation.pointer, automation.table());
            let root = Com::<Element>::create(|out| {
                (table.element_from_handle)(this, window as HWND, out)
            })?;
            let any = Com::<Unknown>::create(|out| (table.create_true_condition)(this, out))?;
            let all = Com::<Elements>::create(|out| {
                (root.table().find_all)(root.pointer, TreeScope_Subtree, any.pointer, out)
            })?;
            let mut length = 0;
            (all.table().length)(all.pointer, &mut length);
            let mut names = Vec::new();
            for i in 0..length {
                let element = Com::<Element>::create(|out| (all.table().get)(all.pointer, i, out))?;
                let mut name = null_mut();
                if (element.table().name)(element.pointer, &mut name) >= 0 && !name.is_null() {
                    let length = (0..).take_while(|&i| *name.add(i) != 0).count();
                    let text = std::slice::from_raw_parts(name, length);
                    names.push(String::from_utf16_lossy(text));
                    SysFreeString(name);
                }
            }
            Ok(names)
        }
    };
    // Elements disappear while the window changes. The caller asks again.
    find().unwrap_or_default()
}

static ORIGINAL: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Use the file dialogs of Windows in this process, even where the user has
/// installed a replacement that a test cannot operate. Changes no settings.
pub fn use_original_dialogs() {
    ORIGINAL.store(true, std::sync::atomic::Ordering::Relaxed);
}
/// Registrations of the calling apartment, which come before the registry.
pub(crate) struct Original(Vec<u32>);
pub(crate) fn original_dialog() -> Option<Original> {
    use windows_sys::Win32::{
        System::{
            Com::{CLSCTX_INPROC_SERVER, CoRegisterClassObject, REGCLS_MULTIPLEUSE},
            LibraryLoader::{GetProcAddress, LoadLibraryW},
        },
        UI::Shell::{FileOpenDialog, FileSaveDialog},
    };
    use windows_sys::core::{GUID, HRESULT, s, w};
    type GetClass =
        unsafe extern "system" fn(*const GUID, *const GUID, *mut *mut c_void) -> HRESULT;
    const IID_UNKNOWN: GUID = GUID::from_u128(0x00000000_0000_0000_c000_000000000046);
    if !ORIGINAL.load(std::sync::atomic::Ordering::Relaxed) {
        return None;
    }
    // SAFETY: DllGetClassObject has this signature in every COM library. The
    // library stays loaded. The registration takes its own reference, and the
    // returned one is kept for the rest of the test process.
    unsafe {
        let library = LoadLibraryW(w!("comdlg32.dll"));
        let get = GetProcAddress(library, s!("DllGetClassObject"))?;
        let get = std::mem::transmute::<unsafe extern "system" fn() -> isize, GetClass>(get);
        let mut cookies = Vec::new();
        for class in [&FileOpenDialog, &FileSaveDialog] {
            let (mut factory, mut cookie) = (null_mut(), 0);
            if get(class, &IID_UNKNOWN, &mut factory) >= 0
                && CoRegisterClassObject(
                    class,
                    factory,
                    CLSCTX_INPROC_SERVER,
                    REGCLS_MULTIPLEUSE as u32,
                    &mut cookie,
                ) >= 0
            {
                cookies.push(cookie);
            }
        }
        Some(Original(cookies))
    }
}
impl Drop for Original {
    fn drop(&mut self) {
        for &cookie in &self.0 {
            // SAFETY: registered by this apartment and revoked once.
            unsafe { windows_sys::Win32::System::Com::CoRevokeClassObject(cookie) };
        }
    }
}
