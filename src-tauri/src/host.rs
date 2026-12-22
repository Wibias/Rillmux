//! The app shell as seen by the backend.
//!
//! Everything outside `app/` reaches the shell only through this module, so the
//! same backend sources also compile into the Rune app (`rune-app/src/host.rs`
//! defines the same names on top of Rune).

pub use tauri::{AppHandle, Emitter, WebviewWindow as HostWindow};

use crate::streaming::{OverlayRect, SharedStreaming};
use tauri::Manager;

/// `src-tauri/`, whose `resources/` holds the Streamlink runtime in dev builds.
pub const DEV_BACKEND_DIR: &str = env!("CARGO_MANIFEST_DIR");

/// The folder of the docked Chatterino's own profile. One per app, because both
/// may be installed and running.
pub const CHATTERINO_PROFILE: &str = "chatterino-dock";

/// Run a future on the shell's async runtime.
pub fn spawn<F>(future: F)
where
    F: std::future::Future<Output = ()> + Send + 'static,
{
    tauri::async_runtime::spawn(future);
}

pub trait HostExt {
    fn host_window(&self, label: &str) -> Option<HostWindow>;
    fn host_window_labels(&self) -> Vec<String>;
    fn shared_streaming(&self) -> Option<SharedStreaming>;
}

impl HostExt for AppHandle {
    fn host_window(&self, label: &str) -> Option<HostWindow> {
        self.get_webview_window(label)
    }

    fn host_window_labels(&self) -> Vec<String> {
        self.webview_windows().into_keys().collect()
    }

    fn shared_streaming(&self) -> Option<SharedStreaming> {
        self.try_state::<SharedStreaming>()
            .map(|state| state.inner().clone())
    }
}

/// Native handle, or null when the window is already gone.
#[cfg(windows)]
pub fn window_hwnd(win: &HostWindow) -> *mut core::ffi::c_void {
    win.hwnd().map_or(std::ptr::null_mut(), |hwnd| hwnd.0)
}

pub fn outer_rect(win: &HostWindow) -> Option<OverlayRect> {
    let pos = win.outer_position().ok()?;
    let size = win.outer_size().ok()?;
    Some(OverlayRect {
        x: pos.x,
        y: pos.y,
        width: size.width as i32,
        height: size.height as i32,
    })
}

pub fn inner_rect(win: &HostWindow) -> Option<OverlayRect> {
    let pos = win.inner_position().ok()?;
    let size = win.inner_size().ok()?;
    Some(OverlayRect {
        x: pos.x,
        y: pos.y,
        width: size.width as i32,
        height: size.height as i32,
    })
}

pub fn scale_factor(win: &HostWindow) -> f64 {
    win.scale_factor()
        .ok()
        .filter(|value| value.is_finite() && *value > 0.0)
        .unwrap_or(1.0)
}

pub fn clear_min_size(win: &HostWindow) {
    let _ = win.set_min_size(Some(tauri::Size::Physical(tauri::PhysicalSize::new(1, 1))));
}

pub fn set_position(win: &HostWindow, x: i32, y: i32) {
    let _ = win.set_position(tauri::PhysicalPosition::new(x, y));
}

pub fn set_size(win: &HostWindow, width: i32, height: i32) {
    let _ = win.set_size(tauri::PhysicalSize::new(
        width.max(1) as u32,
        height.max(1) as u32,
    ));
}
