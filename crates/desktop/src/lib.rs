//! Desktop host and imports for applications.
pub use nativyra_core::{Rect, Viewport};
pub use nativyra_layout::{Axis, Flow, Grid, Stack, Track};
pub use nativyra_render::{Scene, Text};
pub use nativyra_ui::{
    Activation, Align, Edit, Id, Input, Phase, Propagation, Response, Style, TextSignal, Theme,
    Tokens, Ui, VirtualList,
};
pub use winit::keyboard::{Key, NamedKey};

/// Methods run on the window thread. Keep application state in the implementor.
pub trait Application {
    /// Install optional workers once, before entering the native loop.
    fn connected(&mut self, _dispatcher: Dispatcher) -> std::io::Result<()> {
        Ok(())
    }
    /// Called on the UI thread for a live target. Return true to redraw.
    fn wake(&mut self, _ui: &mut Ui, _target: Id) -> bool {
        false
    }
    /// A user edit changed the committed value of an input field.
    fn edited(&mut self, _ui: &mut Ui, _target: Id) {}

    fn layout(&mut self, ui: &mut Ui, bounds: Rect);
    fn activate(&mut self, ui: &mut Ui, id: Id);
    /// Override to intercept ancestor capture or bubbling. The default
    /// calls activate once at the target and permits further propagation.
    fn route(&mut self, ui: &mut Ui, event: Activation) -> Propagation {
        if event.phase == Phase::Target {
            self.activate(ui, event.target)
        }
        Propagation::Continue
    }
    /// Vertical scroll in logical pixels, positive towards later rows.
    fn scroll(&mut self, _ui: &mut Ui, _pixels: f64) -> bool {
        false
    }
    /// Return true when a shortcut changed the view.
    fn shortcut(&mut self, ui: &mut Ui, key: &Key) -> bool;
}

pub struct WindowOptions {
    pub title: String,
    pub size: (u32, u32),
    pub minimum: (u32, u32),
    pub software: bool,
}
impl Default for WindowOptions {
    fn default() -> Self {
        Self {
            title: "Nativyra".into(),
            size: (800, 600),
            minimum: (1, 1),
            software: false,
        }
    }
}

mod worker;
pub use worker::{Cancellation, Dispatcher, Worker};
mod host;
pub use host::run;
