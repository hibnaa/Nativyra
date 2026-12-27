//! Whether a window shows what was drawn last after changing between CPU and
//! GPU. The color goes over the frame each time: `switch STEPS` with c and g.
//! Prints a mark after each frame and waits for a line, so a monitor can look.
use nativyra_render::{Scene, gpu::Gpu};
use std::{num::NonZeroU32, sync::Arc, time::Instant};
use winit::{
    application::ApplicationHandler, dpi::PhysicalSize, event::WindowEvent, event_loop::*,
    window::*,
};

struct App {
    steps: Vec<char>,
    done: usize,
    window: Option<Arc<Window>>,
    gpu: Option<Gpu>,
}
impl App {
    fn step(&mut self) {
        let window = self.window.clone().unwrap();
        let (w, h) = window.inner_size().into();
        let step = self.steps[self.done];
        let color = [0xE02020, 0x20E020, 0x2020E0, 0xE0E020][self.done % 4];
        let scene = Scene::new(w, h, color);
        let start = Instant::now();
        if step == 'g' {
            let open = || Gpu::desktop(Arc::new(Child::new(&window))).unwrap();
            self.gpu.get_or_insert_with(open).present(&scene).unwrap();
        } else {
            self.gpu = None;
            let context = softbuffer::Context::new(window.clone()).unwrap();
            let mut surface = softbuffer::Surface::new(&context, window.clone()).unwrap();
            let size = |n| NonZeroU32::new(n).unwrap();
            surface.resize(size(w), size(h)).unwrap();
            let mut buffer = surface.buffer_mut().unwrap();
            scene.paint(&mut buffer, scene.bounds()).unwrap();
            buffer.present().unwrap();
        }
        let ms = start.elapsed().as_secs_f64() * 1e3;
        println!("{step},{color:06x},{ms:.1}");
        self.done += 1;
    }
}
/// The window keeps handling messages while the monitor looks at it.
impl ApplicationHandler<()> for App {
    fn resumed(&mut self, events: &ActiveEventLoop) {
        let size = PhysicalSize::new(400, 300);
        let attributes = Window::default_attributes().with_inner_size(size);
        self.window = Some(Arc::new(events.create_window(attributes).unwrap()));
        self.step();
    }
    fn user_event(&mut self, events: &ActiveEventLoop, _: ()) {
        if self.done < self.steps.len() {
            self.step();
        } else {
            events.exit();
        }
    }
    fn window_event(&mut self, _: &ActiveEventLoop, _: WindowId, _: WindowEvent) {}
}
fn main() {
    let steps = std::env::args().nth(1).unwrap().chars().collect();
    let events = EventLoop::<()>::with_user_event().build().unwrap();
    let next = events.create_proxy();
    std::thread::spawn(move || {
        for _ in std::io::stdin().lines() {
            if next.send_event(()).is_err() {
                break;
            }
        }
    });
    let mut app = App {
        steps,
        done: 0,
        window: None,
        gpu: None,
    };
    events.run_app(&mut app).unwrap();
}

struct Child(isize);
impl Child {
    fn new(window: &Window) -> Self {
        use windows_sys::{Win32::UI::WindowsAndMessaging::*, core::w};
        let RawWindowHandle::Win32(h) = window.window_handle().unwrap().as_raw() else {
            panic!()
        };
        let (w, hh): (i32, i32) = window.inner_size().into();
        let h = unsafe {
            CreateWindowExW(
                0,
                w!("STATIC"),
                std::ptr::null(),
                WS_CHILD | WS_VISIBLE | WS_DISABLED,
                0,
                0,
                w,
                hh,
                h.hwnd.get() as _,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null(),
            )
        };
        assert!(!h.is_null());
        Self(h as isize)
    }
}
impl Drop for Child {
    fn drop(&mut self) {
        unsafe {
            windows_sys::Win32::UI::WindowsAndMessaging::DestroyWindow(self.0 as _);
        }
    }
}
use winit::raw_window_handle::*;
impl HasWindowHandle for Child {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        let mut h = Win32WindowHandle::new(self.0.try_into().unwrap());
        h.hinstance = unsafe {
            windows_sys::Win32::System::LibraryLoader::GetModuleHandleW(std::ptr::null()) as isize
        }
        .try_into()
        .ok();
        Ok(unsafe { WindowHandle::borrow_raw(h.into()) })
    }
}
impl HasDisplayHandle for Child {
    fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
        Ok(DisplayHandle::windows())
    }
}
