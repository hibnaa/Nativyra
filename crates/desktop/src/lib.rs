//! Desktop host and imports for applications.
pub use nativyra_core::{Rect, Viewport};
pub use nativyra_layout::{
    Axis, Display, Edges, Flow, Grid, GridTrack, Insets, Justify, Layout, Length, Place, Stack,
    Track,
};
pub use nativyra_platform::{
    Answer, Buttons, FileDialog, Level, MessageBox, Pick, ServiceError, Tray, TrayEvent, TrayItem,
    TrayOptions,
};
#[cfg(feature = "images")]
pub use nativyra_render::PictureError;
pub use nativyra_render::{Scene, Text};
pub use nativyra_ui::{
    Access, Activation, Added, Align, Builder, Cell, Check, Column, Cursor, Direction, Edit,
    Event as ControlEvent, Feed, Fit, Gradient, Id, Image, Ink, Input, Kind, Look, Menu, MenuItem,
    Modifiers, Overflow, Paint, Phase, Picture, Piece, Press, Propagation, Response, Row,
    RowContent, RowKeys, Scrollbar, SelectionMode, Shadow, Span, Step, Strings, Style, Table,
    TableChange, TableEvent, TextSignal, Theme, Tokens, TreeItem, Ui, VirtualList,
};
pub use winit::keyboard::{Key, NamedKey};

/// One window of an application. Methods run on the window thread. Keep
/// application state in the implementor.
///
/// Nothing is required. A form made with `Ui::build` usually needs `attached`
/// and `control`. The methods come in groups: start and end (`connected` to `save_state`), content (`wake` to
/// `route`), input (`scroll` to `dropped`), and the desktop (`frame` to
/// `system_theme`). Requests go the other way through the `Window` handle, and
/// their answers and all other news arrive in `event`.
pub trait Application {
    /// Install optional workers once, before entering the native loop.
    fn connected(&mut self, _dispatcher: Dispatcher) -> std::io::Result<()> {
        Ok(())
    }
    /// Called once with the handle of the window, before the first layout.
    /// The handle also opens further windows.
    fn attached(&mut self, _ui: &mut Ui, _window: Window) {}
    /// The user asked to close the window. Return false to keep it open, for
    /// example to ask about unsaved changes, then call `Window::close`.
    fn close_requested(&mut self, _ui: &mut Ui) -> bool {
        true
    }
    /// The user signs out, restarts or shuts down. Return a short reason to
    /// ask the system to wait, such as "Report is not saved". The user can
    /// still end the session, and `save_state` runs then. The system waits for
    /// this call, so return at once. Windows only.
    fn session_ending(&mut self, _ui: &mut Ui) -> Option<String> {
        None
    }
    /// Last chance to store work before the process ends without closing the
    /// window. Called at most once, after the session end was decided or after
    /// a panic in a callback, see `run`.
    fn save_state(&mut self) {}
    /// Called on the UI thread for a live target. Return true to redraw.
    fn wake(&mut self, _ui: &mut Ui, _target: Id) -> bool {
        false
    }
    /// A user edit changed the committed value of an input field.
    fn edited(&mut self, _ui: &mut Ui, _target: Id) {}

    /// The size of the window changed. Only needed for controls that are
    /// placed with `Ui::set_bounds` instead of a `Layout`.
    fn layout(&mut self, _ui: &mut Ui, _bounds: Rect) {}
    /// A button, link or row was used.
    fn activate(&mut self, _ui: &mut Ui, _id: Id) {}
    /// The user did something to a control: a value, a choice, a menu item, a
    /// dialog to leave. This gets everything in order, also what `activate`
    /// and `edited` report, so handle those two in one place only. The window
    /// is redrawn afterwards.
    fn control(&mut self, _ui: &mut Ui, _event: ControlEvent) {}
    /// Override to intercept ancestor capture or bubbling. The default
    /// calls activate once at the target and permits further propagation.
    fn route(&mut self, ui: &mut Ui, event: Activation) -> Propagation {
        if event.phase == Phase::Target {
            self.activate(ui, event.target)
        }
        Propagation::Continue
    }
    /// Vertical scroll in logical pixels, positive towards later rows, where
    /// no scroll area of the Ui could move.
    fn scroll(&mut self, _ui: &mut Ui, _pixels: f64) -> bool {
        false
    }
    /// Horizontal scroll in logical pixels, positive towards later columns.
    /// Comes from tilting wheels, touch and a wheel turned with Shift.
    fn scroll_horizontal(&mut self, _ui: &mut Ui, _pixels: f64) -> bool {
        false
    }
    /// Return true when a shortcut changed the view.
    fn shortcut(&mut self, _ui: &mut Ui, _key: &Key) -> bool {
        false
    }
    /// Keys not used by the focused control, a menu or dialog, with modifiers. This
    /// includes the space bar unless a button has the focus. The default
    /// forwards to `shortcut`. Tables take `press(key)`.
    fn key(&mut self, ui: &mut Ui, key: &Key, _modifiers: Modifiers) -> bool {
        self.shortcut(ui, key)
    }
    /// Secondary button press on a control. Return true to redraw.
    fn context(&mut self, _ui: &mut Ui, _id: Id) -> bool {
        false
    }
    /// The pointer moved without a button. Return true to redraw.
    fn hover(&mut self, _ui: &mut Ui, _x: f32, _y: f32) -> bool {
        false
    }
    /// Called on press and on every move while the primary button is held.
    fn drag(&mut self, _ui: &mut Ui, _id: Id, _x: f32, _y: f32) -> bool {
        false
    }
    /// The primary button was released or its capture was cancelled.
    fn drag_end(&mut self, _ui: &mut Ui) {}
    /// A press outside the modal group set with `Ui::set_modal`.
    fn dismiss(&mut self, _ui: &mut Ui) -> bool {
        false
    }
    /// A file or folder was dropped on the window. Called once per item.
    fn dropped(&mut self, _ui: &mut Ui, _path: &std::path::Path) -> bool {
        false
    }
    /// Advance an animation. Only called after `Window::request_frame`, just
    /// before the window is drawn. Return true to be called for the next frame
    /// too. The rate follows the display and pauses while nothing is visible.
    fn frame(&mut self, _ui: &mut Ui, _time: FrameTime) -> bool {
        false
    }
    /// Timers and other notifications. Return true to redraw.
    fn event(&mut self, _ui: &mut Ui, _event: Event) -> bool {
        false
    }
    /// The desktop prefers dark or light. Called before the first frame, when
    /// known, and after changes. `Event::Preferences` includes this value with
    /// the other preferences, so most applications handle one of the two.
    fn system_theme(&mut self, _ui: &mut Ui, _dark: bool) -> bool {
        false
    }
}

/// What draws a window. Both give the same picture.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Renderer {
    /// The GPU, or the CPU while no GPU works. The choice does not depend on
    /// what the window shows. On Windows the CPU also draws the first frames,
    /// until the graphics driver is loaded, and a window that is hidden for a
    /// while gives its graphics memory back. All windows share one graphics device, so a
    /// further one needs about 25 MiB.
    #[default]
    Auto,
    /// Like `Auto`, but opening the window fails if the GPU cannot be used at
    /// that time. This has to wait for the graphics driver.
    Gpu,
    /// The CPU while little changes, and the GPU as soon as drawing takes the
    /// CPU too long. After five to ten seconds with little to draw the graphics
    /// device is released again, with all its memory and the threads that
    /// drivers wake up hundreds of times a second. Suits applications that
    /// are open all day.
    Adaptive,
    /// Never touch the GPU. Suits tools and dialogs with small changes. On a
    /// desktop with an NVIDIA card a simple window was on screen after 114
    /// instead of 496 ms and needed 5 instead of 150 MiB, and updating one
    /// label 60 times a second took 21 instead of 53 ms of processor time per
    /// second. Large or translucent areas that change with every frame turn
    /// this around.
    Cpu,
}

pub struct WindowOptions {
    pub title: String,
    pub size: (u32, u32),
    pub minimum: (u32, u32),
    pub renderer: Renderer,
    /// Same as `Renderer::Cpu`, whatever `renderer` says.
    pub software: bool,
    /// Preferred installed font family, taken from the first window.
    pub font: Option<String>,
    /// Straight RGBA pixels with width and height.
    pub icon: Option<(Vec<u8>, u32, u32)>,
}
impl Default for WindowOptions {
    fn default() -> Self {
        Self {
            title: "Nativyra".into(),
            size: (800, 600),
            minimum: (1, 1),
            renderer: Renderer::Auto,
            software: false,
            font: None,
            icon: None,
        }
    }
}
impl WindowOptions {
    fn renderer(&self) -> Renderer {
        if self.software {
            Renderer::Cpu
        } else {
            self.renderer
        }
    }
}

mod worker;
pub use worker::{Cancellation, Dispatcher, Worker};
mod backend;
mod caret;
mod clipboard;
mod editing;
pub use editing::press;
mod event;
pub use event::{ClipboardError, Event};
mod host;
#[cfg(feature = "inspector")]
mod inspector;
mod motion;
pub use motion::{Easing, FrameTime, Transition};
mod preferences;
#[cfg(feature = "hardware")]
mod recovery;
pub use preferences::SystemPreferences;
mod schedule;
pub use schedule::Timer;
mod touch;
mod tree;
pub use tree::WindowId;
mod view;
mod wheel;
mod window;
pub use host::run;
pub use window::{Dialog, Window};
