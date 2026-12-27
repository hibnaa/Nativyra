//! What windows on the same graphics device have in common.
use super::{Renderer, Result};
use std::sync::{
    Arc, Mutex, MutexGuard, PoisonError,
    atomic::{AtomicBool, AtomicU64, Ordering},
};
use wgpu::*;

type Wake = Box<dyn Fn() + Send + Sync>;

/// Health of a device and whom to tell about its loss.
#[derive(Default)]
pub(super) struct Status {
    lost: AtomicBool,
    hooks: Mutex<Vec<(u64, Wake)>>,
}
impl Status {
    pub fn failed(&self) -> bool {
        self.lost.load(Ordering::Acquire)
    }
    fn hooks(&self) -> MutexGuard<'_, Vec<(u64, Wake)>> {
        self.hooks.lock().unwrap_or_else(PoisonError::into_inner)
    }
    pub fn fail(&self) {
        self.lost.store(true, Ordering::Release);
        // Hooks run at most once and without the lock.
        let hooks = std::mem::take(&mut *self.hooks());
        for (_, wake) in hooks {
            wake();
        }
    }
    pub fn watch(&self, window: u64, wake: Wake) {
        self.forget(window);
        self.hooks().push((window, wake));
        // The loss may have been reported just before.
        if self.failed() {
            self.fail();
        }
    }
    pub fn forget(&self, window: u64) {
        self.hooks().retain(|h| h.0 != window);
    }
}

/// A device with everything that does not depend on a window.
pub(super) struct Core {
    pub instance: Instance,
    pub adapter: Adapter,
    pub device: Device,
    pub format: TextureFormat,
    pub status: Arc<Status>,
    pub renderer: Mutex<Renderer>,
    /// Number of windows so far, for their identifiers.
    pub views: AtomicU64,
}
impl Core {
    pub fn new(
        instance: Instance,
        adapter: Adapter,
        format: TextureFormat,
        profiling: bool,
    ) -> Result<Self> {
        let renderer = Renderer::new(&adapter, format, profiling)?;
        Ok(Self {
            instance,
            adapter,
            device: renderer.device.clone(),
            format,
            status: renderer.status.clone(),
            renderer: Mutex::new(renderer),
            views: AtomicU64::new(0),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicU32;

    #[test]
    fn loss_wakes_every_window_once() {
        let status = Status::default();
        let count = Arc::new([const { AtomicU32::new(0) }; 4]);
        let hook = |i: usize| -> Wake {
            let count = count.clone();
            Box::new(move || {
                count[i].fetch_add(1, Ordering::Relaxed);
            })
        };
        status.watch(0, hook(3));
        for i in 0..3 {
            status.watch(i, hook(i as usize));
        }
        status.forget(1);
        status.fail();
        status.fail();
        let counts = || count.each_ref().map(|c| c.load(Ordering::Relaxed));
        // The first hook of window 0 was replaced and window 1 is closed.
        assert_eq!(counts(), [1, 0, 1, 0]);
        // Installed after the loss.
        status.watch(1, hook(1));
        assert_eq!(counts(), [1, 1, 1, 0]);
    }
}
