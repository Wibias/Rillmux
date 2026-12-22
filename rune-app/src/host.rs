//! The app shell as seen by the shared backend, on top of Rune.
//! Same names as `src-tauri/src/host.rs`, which backs the Tauri app.

use std::collections::HashMap;
use std::future::Future;
use std::sync::atomic::{AtomicPtr, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use rune::WindowHandle;
use serde::Serialize;

use crate::state::State;
use crate::streaming::{OverlayRect, SharedStreaming};

/// `src-tauri/`, whose `resources/` holds the Streamlink runtime in dev builds.
pub const DEV_BACKEND_DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../src-tauri");

/// The folder of the docked Chatterino's own profile. One per app, because both
/// may be installed and running.
pub const CHATTERINO_PROFILE: &str = "chatterino-dock-rune";

/// The async runtime every backend future and Twitch request runs on.
pub fn runtime() -> &'static tokio::runtime::Runtime {
    static RUNTIME: OnceLock<tokio::runtime::Runtime> = OnceLock::new();
    RUNTIME.get_or_init(|| {
        tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .thread_name("rillmux-async")
            .build()
            .expect("start the async runtime")
    })
}

pub fn spawn<F>(future: F)
where
    F: Future<Output = ()> + Send + 'static,
{
    runtime().spawn(future);
}

/// A window and its native handle. Rune gives the handle out on the UI thread
/// only, but Windows lets every thread use it, and the backend stacks overlays
/// from its own threads. Null until [`AppHandle::remember_handles`] saw it.
#[derive(Clone)]
pub struct HostWindow(WindowHandle, Arc<AtomicPtr<core::ffi::c_void>>);

impl HostWindow {
    /// Same signature as Tauri's, which the overlays call directly.
    pub fn close(&self) -> Result<(), String> {
        self.0.close();
        Ok(())
    }
}

/// Hides Rune's state type from backend signatures.
#[derive(Clone)]
pub struct AppHandle {
    ui: rune::AppHandle<State>,
    windows: Arc<Mutex<HashMap<String, HostWindow>>>,
    streaming: SharedStreaming,
}

impl AppHandle {
    pub fn new(ui: rune::AppHandle<State>, streaming: SharedStreaming) -> Self {
        Self {
            ui,
            windows: Arc::default(),
            streaming,
        }
    }

    pub fn ui(&self) -> &rune::AppHandle<State> {
        &self.ui
    }

    /// Make a window reachable by the label the backend knows it under.
    pub fn register_window(&self, label: &str, window: WindowHandle) {
        self.lock_windows()
            .insert(label.to_owned(), HostWindow(window, Arc::default()));
    }

    pub fn forget_window(&self, label: &str) {
        self.lock_windows().remove(label);
    }

    /// Call on the UI thread: a new window has no handle until Rune created it.
    pub fn remember_handles(&self) {
        for window in self.lock_windows().values() {
            window_hwnd(window);
        }
    }

    fn lock_windows(&self) -> std::sync::MutexGuard<'_, HashMap<String, HostWindow>> {
        self.windows.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// Backend events, delivered to [`State::on_backend_event`] on the UI thread.
pub trait Emitter {
    fn emit<P: Serialize + Clone>(&self, event: &str, payload: P) -> Result<(), String>;
}

impl Emitter for AppHandle {
    fn emit<P: Serialize + Clone>(&self, event: &str, payload: P) -> Result<(), String> {
        let payload = serde_json::to_value(payload).map_err(|e| e.to_string())?;
        let event = event.to_owned();
        self.ui
            .update(move |s, tx| s.on_backend_event(&event, payload, tx));
        Ok(())
    }
}

pub trait HostExt {
    fn host_window(&self, label: &str) -> Option<HostWindow>;
    fn host_window_labels(&self) -> Vec<String>;
    fn shared_streaming(&self) -> Option<SharedStreaming>;
}

impl HostExt for AppHandle {
    fn host_window(&self, label: &str) -> Option<HostWindow> {
        self.lock_windows().get(label).cloned()
    }

    fn host_window_labels(&self) -> Vec<String> {
        self.lock_windows().keys().cloned().collect()
    }

    fn shared_streaming(&self) -> Option<SharedStreaming> {
        Some(self.streaming.clone())
    }
}

/// Native handle, or null when the window is not there yet or already gone.
pub fn window_hwnd(win: &HostWindow) -> *mut core::ffi::c_void {
    use rune::raw_window_handle::RawWindowHandle;
    if win.0.is_closed() {
        return std::ptr::null_mut();
    }
    let handle = win.0.with_raw_handle(|handle| match handle.as_raw() {
        RawWindowHandle::Win32(raw) => raw.hwnd.get() as *mut core::ffi::c_void,
        _ => std::ptr::null_mut(),
    });
    match handle {
        Ok(handle) => {
            win.1.store(handle, Ordering::Relaxed);
            handle
        }
        // Not the UI thread.
        Err(_) => win.1.load(Ordering::Relaxed),
    }
}

pub fn outer_rect(win: &HostWindow) -> Option<OverlayRect> {
    native::window_rect(window_hwnd(win))
}

pub fn inner_rect(win: &HostWindow) -> Option<OverlayRect> {
    native::client_rect(window_hwnd(win))
}

pub fn scale_factor(win: &HostWindow) -> f64 {
    win.0
        .scale()
        .filter(|value| value.is_finite() && *value > 0.0)
        .unwrap_or(1.0)
}

pub fn clear_min_size(win: &HostWindow) {
    win.0.set_size_limits(Some((1.0, 1.0)), None);
}

pub fn set_position(win: &HostWindow, x: i32, y: i32) {
    win.0.set_position((x, y));
}

/// Physical pixels, like the rest of the overlay geometry.
pub fn set_size(win: &HostWindow, width: i32, height: i32) {
    let scale = scale_factor(win) as f32;
    win.0
        .resize_instant((width.max(1) as f32 / scale, height.max(1) as f32 / scale));
}

/// Physical pixels per logical pixel on the monitor showing most of `rect`.
pub fn scale_at(rect: OverlayRect) -> f64 {
    native::scale_at(rect).unwrap_or(1.0)
}

/// The pointer, in physical screen pixels.
pub fn cursor() -> Option<(i32, i32)> {
    native::cursor()
}

/// Start the update installer. Windows asks for permission if it needs any.
pub fn open_installer(path: &std::path::Path) -> bool {
    native::shell_open(path, "/UPDATE")
}

mod native {
    use super::OverlayRect;
    use core::ffi::c_void;

    #[repr(C)]
    #[derive(Default)]
    struct Rect {
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
    }

    #[repr(C)]
    #[derive(Default)]
    struct Point {
        x: i32,
        y: i32,
    }

    #[link(name = "user32")]
    extern "system" {
        fn GetWindowRect(hwnd: *mut c_void, rect: *mut Rect) -> i32;
        fn GetClientRect(hwnd: *mut c_void, rect: *mut Rect) -> i32;
        fn ClientToScreen(hwnd: *mut c_void, point: *mut Point) -> i32;
        fn GetCursorPos(point: *mut Point) -> i32;
        fn MonitorFromRect(rect: *const Rect, flags: u32) -> *mut c_void;
    }

    #[link(name = "shcore")]
    extern "system" {
        fn GetDpiForMonitor(monitor: *mut c_void, kind: i32, x: *mut u32, y: *mut u32) -> i32;
    }

    #[link(name = "shell32")]
    extern "system" {
        fn ShellExecuteW(
            hwnd: *mut c_void,
            verb: *const u16,
            file: *const u16,
            parameters: *const u16,
            directory: *const u16,
            show: i32,
        ) -> isize;
    }

    pub fn shell_open(path: &std::path::Path, parameters: &str) -> bool {
        use std::os::windows::ffi::OsStrExt;
        const SHOW_NORMAL: i32 = 1;
        let wide = |text: &std::ffi::OsStr| text.encode_wide().chain([0]).collect::<Vec<u16>>();
        let (verb, file) = (wide("open".as_ref()), wide(path.as_os_str()));
        let parameters = wide(parameters.as_ref());
        // SAFETY: every string is null-terminated and outlives the call.
        let code = unsafe {
            ShellExecuteW(
                std::ptr::null_mut(),
                verb.as_ptr(),
                file.as_ptr(),
                parameters.as_ptr(),
                std::ptr::null(),
                SHOW_NORMAL,
            )
        };
        // Documented: anything above 32 is success.
        code > 32
    }

    pub fn cursor() -> Option<(i32, i32)> {
        let mut point = Point::default();
        // SAFETY: `point` outlives the call.
        let ok = unsafe { GetCursorPos(&mut point) } != 0;
        ok.then_some((point.x, point.y))
    }

    pub fn scale_at(rect: OverlayRect) -> Option<f64> {
        const DEFAULT_TO_NEAREST: u32 = 2;
        const EFFECTIVE_DPI: i32 = 0;
        let rect = Rect {
            left: rect.x,
            top: rect.y,
            right: rect.x + rect.width,
            bottom: rect.y + rect.height,
        };
        let (mut x, mut y) = (0, 0);
        // SAFETY: all pointers are to locals that outlive the calls.
        let ok = unsafe {
            let monitor = MonitorFromRect(&rect, DEFAULT_TO_NEAREST);
            !monitor.is_null() && GetDpiForMonitor(monitor, EFFECTIVE_DPI, &mut x, &mut y) == 0
        };
        (ok && x > 0).then(|| f64::from(x) / 96.0)
    }

    fn overlay_rect(rect: Rect, origin: Point) -> OverlayRect {
        OverlayRect {
            x: origin.x,
            y: origin.y,
            width: rect.right - rect.left,
            height: rect.bottom - rect.top,
        }
    }

    pub fn window_rect(hwnd: *mut c_void) -> Option<OverlayRect> {
        let mut rect = Rect::default();
        // SAFETY: user32 rejects null and stale handles; `rect` outlives the call.
        let ok = !hwnd.is_null() && unsafe { GetWindowRect(hwnd, &mut rect) } != 0;
        let origin = Point {
            x: rect.left,
            y: rect.top,
        };
        ok.then(|| overlay_rect(rect, origin))
    }

    /// Client area in screen coordinates.
    pub fn client_rect(hwnd: *mut c_void) -> Option<OverlayRect> {
        let mut rect = Rect::default();
        let mut origin = Point::default();
        // SAFETY: as in `window_rect`; both out-pointers outlive the calls.
        let ok = !hwnd.is_null()
            && unsafe {
                GetClientRect(hwnd, &mut rect) != 0 && ClientToScreen(hwnd, &mut origin) != 0
            };
        ok.then(|| overlay_rect(rect, origin))
    }
}
