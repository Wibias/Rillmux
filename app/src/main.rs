//! Rillmux: the interface on Rune, and the [`backend`], which reaches the
//! interface only through [`host`].

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod auth_flow;
mod backend;
mod chat_view;
mod connections;
mod desktop;
mod feed;
mod followed;
mod format;
mod geometry;
mod host;
mod hotkeys;
mod hud;
mod i18n;
mod icons;
mod images;
mod languages;
mod overlay_window;
mod pictures;
mod player_args;
mod points;
mod polls;
mod raids;
mod settings;
mod settings_form;
mod state;
mod theme;
mod twitch;
mod ui;
mod updates;
mod watching;

// Backend sources refer to each other from the crate root.
pub(crate) use backend::*;

use std::sync::{Arc, Mutex};
use std::time::Duration;

use rune::{App, AppSpec, GpuBudget, Titlebar, Tx, Waker, WindowHandle};
use state::State;

/// The installer gives its shortcut the same id, so Windows groups them.
const APP_ID: &str = "com.wibias.rillmux";
/// How often to look for lists that are due and for a new minute.
const TICK: Duration = Duration::from_secs(5);
/// Countdowns, overlays, and Channel Points.
const SECOND: Duration = Duration::from_secs(1);

/// How long to stay minimized before giving up the graphics memory.
const MINIMIZED: Duration = Duration::from_secs(5);

/// Graphics memory for pictures. Without a limit, a window that other windows
/// cover loses its pictures and does not get them back until the page changes.
/// Pictures on screen count too, and past the limit a new one is dropped before
/// it is first drawn, which leaves a blurred 64 pixel version. A preview takes
/// 0.6 MB, so this fills a 4K screen.
const PICTURES: GpuBudget = GpuBudget {
    resident: 96 * 1024 * 1024,
    volatile: 0,
};

type Scene = (&'static str, fn(&mut State));

fn scenes() -> &'static [Scene] {
    #[cfg(debug_assertions)]
    return ui::scenes::ALL;
    #[cfg(not(debug_assertions))]
    &[]
}

fn setup(state: &mut State, waker: Waker) {
    state.images = images::Images::new(waker);
}

fn start_backend(app: &host::AppHandle, streaming: &streaming::SharedStreaming) {
    diagnostics::install_hooks();
    streaming::init_dock(app.clone());
    streaming::init_player_layout_watch(app.clone());
    eventsub::init(app.clone());
    channel_points_realtime::init(app.clone());
    viewer_presence::init(app.clone());
    streaming::start_session_watchdog(app.clone(), streaming.clone());
    desktop::listen_for_clicks(app);
    host::runtime().spawn_blocking(pictures::remove_old);
    let ticking = app.clone();
    host::spawn(async move {
        loop {
            tokio::time::sleep(TICK).await;
            ticking.ui().update_if(|state, _| state.tick());
        }
    });
    let app = app.clone();
    host::spawn(async move {
        loop {
            tokio::time::sleep(SECOND).await;
            app.ui().update_if(|state, _| state.second());
        }
    });
}

fn stop_backend(state: &mut State, _: &mut Tx) {
    use host::HostExt;
    state.shut_down();
    let Some(app) = &state.app else { return };
    channel_points_realtime::clear();
    if let Some(streaming) = app.shared_streaming() {
        streaming::keep_warm(&streaming, streaming.next_ahead_revision(), None);
        let _ = streaming::stop_all(&streaming);
    }
    streaming::close_owned_chatterino();
    dock::clear_session();
}

fn main() {
    rune::handoff::Handoff::new().init();
    let headless = rune::is_headless();
    rune::set_app_id(APP_ID);
    rune::url_schemes([desktop::SCHEME]);
    // A debug build may run beside the release.
    if !headless && !cfg!(debug_assertions) && !rune::single_instance(APP_ID) {
        return;
    }
    // Two crypto providers are linked in; TLS needs to know which to use.
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();

    if !headless {
        desktop::register_notifications();
    }

    let spec = AppSpec::<State> {
        min_size: Some((1024.0, 700.0)),
        scenes: scenes(),
        setup: Some(setup),
        poll: Some(|state, _, _| state.after_input()),
        on_key: Some(hotkeys::on_key),
        ..AppSpec::new("Rillmux", (1280.0, 880.0), State::default, ui::view)
    };
    let app = App::new(spec)
        .titlebar(Titlebar::new(38.0))
        // Two screen buffers scroll as smoothly here as three, for less memory.
        .frame_latency(1)
        .release_gpu_when_minimized(MINIMIZED)
        .image_gpu_budget(Some(PICTURES))
        .on_close_request(desktop::on_close)
        .on_open_url(desktop::on_open_url)
        .on_quit(stop_backend);
    let ui = app.handle();
    let started = app.handle();
    let window: Arc<Mutex<Option<host::AppHandle>>> = Arc::default();
    let opened = window.clone();
    app.init(move || {
        // Screenshots must not touch the real account, settings, or players.
        if headless {
            return State::default();
        }
        let streaming = Arc::new(streaming::StreamingState::new());
        let app = host::AppHandle::new(ui, streaming.clone());
        start_backend(&app, &streaming);
        *window.lock().unwrap_or_else(|e| e.into_inner()) = Some(app.clone());
        State::new(app, Arc::new(viewer_presence::ViewerPresenceState::new()))
    })
    .on_window(move |handle: &WindowHandle| {
        if let Some(app) = &*opened.lock().unwrap_or_else(|e| e.into_inner()) {
            app.register_window("main", handle.clone());
        }
    })
    .on_ready(move |_: &WindowHandle| {
        rune::handoff::signal_ready();
        if !headless {
            started.update(|state, _| desktop::add_tray(state));
        }
    })
    .run();
}
