//! The frameless windows drawn over players and chats.

use rune::{Cx, El, SharedWindowSpec, WindowHandle, WindowOptions};

use crate::host::AppHandle;
use crate::state::State;
use crate::streaming::OverlayRect;

/// Open `label` at `rect` without a taskbar button and without taking focus.
pub fn open(
    app: &AppHandle,
    label: &str,
    title: &str,
    rect: OverlayRect,
    scale: f64,
    on_top: bool,
    view: fn(&State, &mut Cx<State>) -> El,
) -> WindowHandle {
    let logical = |physical: i32| (f64::from(physical) / scale) as f32;
    let options = WindowOptions::default()
        .transparent(true)
        .borderless(true)
        .resizable(false)
        .always_on_top(on_top)
        .position((rect.x, rect.y))
        .physical_size((rect.width.max(1) as u32, rect.height.max(1) as u32))
        .min_size((1.0, 1.0))
        .windows(|native| native.tool_window(true).undecorated_shadow(false));
    let size = (logical(rect.width), logical(rect.height));
    let spec = SharedWindowSpec::new(label, title, size, view)
        .options(options)
        .open_inactive();
    let window = app.ui().open_shared_window(spec);
    app.register_window(label, window.clone());
    window
}

pub fn close(app: &AppHandle, label: &str, window: &WindowHandle) {
    app.forget_window(label);
    window.close();
}
