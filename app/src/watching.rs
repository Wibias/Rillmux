//! Running streams. Port of `src/lib/streaming/store`.

use std::collections::HashMap;
use std::sync::mpsc;
use std::time::Duration;

use rune::Tx;

use crate::diagnostics::{self, DebugCategory};
use crate::host::{self, AppHandle};
use crate::i18n::t;
use crate::player_args;
use crate::raids;
use crate::settings::{ChatProvider, OpenMode, PlayerId, Settings};
use crate::state::State;
use crate::streaming::{self, LaunchRequest, StreamSession};
use crate::twitch::Stream;
use crate::viewer_presence::{self, ViewerPresenceTarget};

const MAX_STREAMS: usize = 8;
/// Players report ready in bursts; tile once after the last.
const LAYOUT_DELAY: Duration = Duration::from_millis(100);
/// A pointer that rests this long on a stream may be about to click it.
const REST: Duration = Duration::from_millis(150);

/// The Chatterino windows that should be open.
#[derive(Clone, Debug, Default, PartialEq)]
enum Chats {
    #[default]
    None,
    /// One window with a split per channel.
    Shared(Vec<String>),
    /// One window per channel, each following its player.
    PerStream(Vec<String>),
}

#[derive(Clone, Debug, Default, PartialEq)]
struct LayoutPlan {
    channels: Vec<String>,
    chats: Option<Vec<String>>,
    reserve_chat: bool,
    layout: Option<&'static str>,
    linked: Option<bool>,
    chat_fraction: Option<f64>,
    main_side: Option<&'static str>,
}

#[derive(Default)]
pub struct Watching {
    pub sessions: Vec<StreamSession>,
    /// Multistream tile order, by login.
    pub slots: Vec<String>,
    pub error: Option<String>,
    pub active_chat: Option<String>,
    pub hovered: Option<String>,
    /// Logins between the click and their session.
    pub starting: Vec<String>,
    sources: HashMap<String, Stream>,
    presence_key: String,
    /// Session lists asked for; only the newest is used.
    refreshes: u64,
    chats: Option<mpsc::Sender<Chats>>,
    layout: Option<mpsc::Sender<LayoutPlan>>,
}

/// Apply only the newest value sent, one at a time, on a thread of its own.
/// Opening Chatterino takes seconds, and a second open would race the first.
fn latest_worker<T: Send + 'static>(
    name: &str,
    quiet: Duration,
    mut apply: impl FnMut(T) + Send + 'static,
) -> Option<mpsc::Sender<T>> {
    let (sender, receiver) = mpsc::channel::<T>();
    let worker = move || {
        while let Ok(mut value) = receiver.recv() {
            while let Ok(newer) = receiver.recv_timeout(quiet) {
                value = newer;
            }
            apply(value);
        }
    };
    let thread = std::thread::Builder::new().name(name.into()).spawn(worker);
    thread.ok().map(|_| sender)
}

fn apply_chats(app: &AppHandle, open: &mut Chats, wanted: Chats) {
    if *open == wanted {
        return;
    }
    let detail = format!("open={open:?} wanted={wanted:?}");
    diagnostics::log_event(DebugCategory::Windows, "chatterino.change", &detail);
    streaming::debug_chatterino_windows("before");
    if matches!(open, Chats::Shared(_)) && !matches!(wanted, Chats::Shared(_)) {
        streaming::close_owned_chatterino();
    }
    let previous = std::mem::take(open);
    let had = match &previous {
        Chats::PerStream(channels) => channels.as_slice(),
        _ => &[],
    };
    let want = match &wanted {
        Chats::PerStream(channels) => channels.as_slice(),
        _ => &[],
    };
    for channel in had.iter().filter(|channel| !want.contains(channel)) {
        streaming::close_independent_chatterino(channel);
    }
    let mut failed = None;
    let mut opened = Vec::new();
    for channel in want {
        if had.contains(channel) {
            opened.push(channel.clone());
            continue;
        }
        match streaming::open_independent_chatterino(channel) {
            Ok(_) => opened.push(channel.clone()),
            Err(error) => failed = Some(error.to_string()),
        }
    }
    *open = match wanted {
        Chats::PerStream(_) => Chats::PerStream(opened),
        Chats::Shared(channels) => match streaming::launch_chatterino_for_channels(&channels) {
            Ok(_) => Chats::Shared(channels),
            // Not recorded as open, so the next change tries again.
            Err(error) => {
                failed = Some(error.to_string());
                Chats::None
            }
        },
        Chats::None => Chats::None,
    };
    streaming::debug_chatterino_windows("after");
    if let Some(error) = failed {
        app.ui()
            .update(move |state, _| state.watching.error = Some(error));
    }
}

fn apply_layout(plan: LayoutPlan) {
    diagnostics::log_event(DebugCategory::Windows, "layout", &format!("{plan:?}"));
    let result = streaming::layout_watching(
        &plan.channels,
        plan.chats.as_deref(),
        plan.reserve_chat,
        plan.layout,
        plan.linked,
        plan.chat_fraction,
        plan.main_side,
    );
    if let Err(error) = result {
        diagnostics::log_line(&format!("[layout] {error}"));
    }
}

/// `(ready, phase, status)` after a new line. Streamlink keeps logging while a
/// stream plays; only its end may replace "Playing".
fn next_status(
    session: &StreamSession,
    phase: &str,
    ready: bool,
    status: &str,
) -> (bool, String, String) {
    if session.ready && !ready && phase != "ended" {
        return (true, "ready".into(), session.status.clone());
    }
    (ready, phase.to_owned(), status.to_owned())
}

pub fn status_text(session: &StreamSession) -> &str {
    match session.phase.as_str() {
        "ads" => t("routes:watchingStatusAds"),
        "ready" => t("routes:watchingStatusReady"),
        "error" => t("routes:watchingStatusError"),
        "ended" => &session.status,
        _ => t("routes:watchingStatusStarting"),
    }
}

impl Watching {
    pub fn start_workers(&mut self, app: &AppHandle) {
        let app = app.clone();
        let mut open = Chats::default();
        self.chats = latest_worker("rillmux-chat", Duration::ZERO, move |wanted| {
            apply_chats(&app, &mut open, wanted);
        });
        self.layout = latest_worker("rillmux-layout", LAYOUT_DELAY, apply_layout);
    }

    pub fn running(&self) -> Vec<String> {
        let mut logins: Vec<String> = Vec::new();
        for session in self.sessions.iter().filter(|session| session.running) {
            let login = session.channel.to_lowercase();
            if !logins.contains(&login) {
                logins.push(login);
            }
        }
        logins
    }

    /// Running streams plus those about to run.
    pub fn open_channels(&self) -> Vec<String> {
        let mut logins = self.running();
        for login in &self.starting {
            if !logins.contains(login) {
                logins.push(login.clone());
            }
        }
        logins
    }

    /// Forget the stopped `session` and give its tile and chat to `to`.
    fn hand_over(&mut self, session: &str, from: &str, to: &str) {
        self.sessions.retain(|known| known.id != session);
        self.slots.retain(|slot| slot != to);
        if let Some(slot) = self.slots.iter_mut().find(|slot| *slot == from) {
            to.clone_into(slot);
        }
        if self.active_chat.as_deref() == Some(from) {
            self.active_chat = Some(to.to_owned());
        }
    }

    /// Keep the order of streams that still run and append new ones.
    fn sync_slots(&mut self, mode: OpenMode) {
        let open = self.open_channels();
        if mode != OpenMode::Multistream {
            self.slots.clear();
            return;
        }
        self.slots.retain(|slot| open.contains(slot));
        for login in open {
            if !self.slots.contains(&login) {
                self.slots.push(login);
            }
        }
    }

    /// Sessions as listed: tile order in multistream, start order otherwise.
    pub fn ordered(&self, mode: OpenMode) -> Vec<&StreamSession> {
        if mode != OpenMode::Multistream {
            return self.sessions.iter().collect();
        }
        let find = |slot: &String| {
            self.sessions
                .iter()
                .find(|session| session.running && session.channel.eq_ignore_ascii_case(slot))
        };
        self.slots.iter().filter_map(find).collect()
    }

    fn chats(&self, settings: &Settings) -> Chats {
        let mut channels = if settings.streaming.stream_open_mode == OpenMode::Multistream {
            self.slots.clone()
        } else {
            self.open_channels()
        };
        channels.retain(|login| settings.wants_chatterino(login));
        match settings.streaming.stream_open_mode {
            _ if channels.is_empty() => Chats::None,
            OpenMode::Independent => Chats::PerStream(channels),
            OpenMode::Seamless | OpenMode::Multistream => Chats::Shared(channels),
        }
    }

    fn layout_plan(&self, settings: &Settings) -> LayoutPlan {
        let streaming = &settings.streaming;
        let running = self.running();
        let chats: Vec<_> = running
            .iter()
            .filter(|login| settings.wants_chatterino(login))
            .cloned()
            .collect();
        let chat_fraction = Some(streaming.chat_width_fraction);
        match streaming.stream_open_mode {
            // Nothing is tiled; the backend only keeps each chat on its player.
            OpenMode::Independent => LayoutPlan {
                layout: (!running.is_empty()).then_some("independent"),
                channels: running,
                chats: Some(chats),
                linked: Some(false),
                chat_fraction,
                ..LayoutPlan::default()
            },
            _ if running.is_empty() => LayoutPlan::default(),
            mode => {
                let multi = mode == OpenMode::Multistream;
                let mut channels = running;
                if multi {
                    let slots = self.slots.iter().filter(|slot| channels.contains(slot));
                    channels = slots.cloned().collect();
                }
                LayoutPlan {
                    channels,
                    chats: None,
                    reserve_chat: !chats.is_empty(),
                    layout: Some(streaming.multistream_layout.as_str()),
                    linked: Some(multi && streaming.linked_dock),
                    chat_fraction,
                    main_side: Some(streaming.uneven_main_side.as_str()),
                }
            }
        }
    }

    fn presence_targets(&self) -> Vec<ViewerPresenceTarget> {
        let ready = self.sessions.iter().filter(|s| s.running && s.ready);
        ready
            .filter_map(|session| {
                let stream = self.sources.get(&session.id)?;
                let known = !stream.user_id.is_empty() && !stream.id.is_empty();
                known.then(|| ViewerPresenceTarget {
                    session_id: session.id.clone(),
                    channel_login: stream.login(),
                    channel_id: stream.user_id.clone(),
                    broadcast_id: stream.id.clone(),
                })
            })
            .take(MAX_STREAMS)
            .collect()
    }
}

/// Bring chats, tiles, raid watching, and presence in line with the sessions.
pub fn sync(state: &mut State) {
    let mode = state.settings.streaming.stream_open_mode;
    state.watching.sync_slots(mode);
    let watching = &state.watching;
    if let Some(chats) = &watching.chats {
        let _ = chats.send(watching.chats(&state.settings));
    }
    if let Some(layout) = &watching.layout {
        let _ = layout.send(watching.layout_plan(&state.settings));
    }
    crate::eventsub::sync(state.settings.streaming.follow_raids, watching.running());
    sync_presence(state);
}

fn sync_presence(state: &mut State) {
    let enabled = state.settings.streaming.channel_points && state.auth.logged_in();
    let targets = if enabled {
        state.watching.presence_targets()
    } else {
        Vec::new()
    };
    let ids: Vec<_> = targets.iter().map(|t| t.session_id.as_str()).collect();
    let key = format!("{enabled}:{}", ids.join(","));
    let (Some(app), Some(presence)) = (state.app.clone(), state.presence.clone()) else {
        return;
    };
    if state.watching.presence_key == key {
        return;
    }
    let channels: Vec<_> = targets.iter().map(|t| t.channel_login.as_str()).collect();
    let detail = format!("enabled={enabled} channels={}", channels.join(","));
    diagnostics::log_event(DebugCategory::PointsCredit, "presence.sync", &detail);
    state.watching.presence_key = key;
    let request = presence.next_request();
    host::spawn(async move {
        let is_newest = || presence.is_newest(request);
        let realtime = crate::channel_points_realtime::sync(enabled, &targets, is_newest).await;
        if let Err(error) = realtime {
            diagnostics::log_line(&format!("[points] {error}"));
        }
        if let Err(error) = viewer_presence::sync(presence, request, enabled, targets).await {
            diagnostics::log_line(&format!("[presence] {error}"));
            // Forget the key, so the next change tries again.
            app.ui().update_if(|state, _| {
                state.watching.presence_key.clear();
                false
            });
        }
    });
}

/// Run a backend call that blocks, then hand its result to the UI thread.
pub fn blocking<R: Send + 'static>(
    app: &AppHandle,
    work: impl FnOnce(&AppHandle) -> R + Send + 'static,
    done: impl FnOnce(&mut State, R, &mut Tx) + Send + 'static,
) {
    let app = app.clone();
    host::runtime().spawn_blocking(move || {
        let result = work(&app);
        app.ui().update(move |state, tx| done(state, result, tx));
    });
}

fn launch_request(settings: &Settings, stream: &Stream, watching: &Watching) -> LaunchRequest {
    let login = stream.login();
    let streaming = &settings.streaming;
    let mode = streaming.stream_open_mode;
    let multi = mode == OpenMode::Multistream;
    let slots = if multi {
        watching.slots.clone()
    } else {
        vec![login.clone()]
    };
    let slot = slots.iter().position(|slot| *slot == login).unwrap_or(0);
    let beside_chat =
        settings.wants_chatterino(&login) || (multi && watching.chats(settings) != Chats::None);

    let channel = settings.channels.get(&login).cloned().unwrap_or_default();
    let player = channel.player_id.unwrap_or(settings.player.id);
    let low_latency = channel.low_latency.unwrap_or(streaming.low_latency);
    let args = channel.player_custom_args.unwrap_or_else(|| {
        let extras = &settings.player.custom_args;
        if player == PlayerId::Mpv {
            player_args::compose(
                &settings.player,
                extras,
                &login,
                &stream.title,
                beside_chat,
                low_latency,
            )
        } else {
            extras.clone()
        }
    });
    let mpv = &settings.player.mpv;
    LaunchRequest {
        channel: stream.user_login.clone(),
        quality: Some(
            channel
                .quality
                .filter(|quality| !quality.is_empty())
                .unwrap_or_else(|| streaming.quality.clone()),
        ),
        title: Some(stream.title.clone()),
        game: Some(stream.game_name.clone()),
        streamlink_source: Some(settings.streamlink.source.as_str().into()),
        streamlink_custom_path: Some(settings.streamlink.custom_path.clone()),
        player_id: Some(player.as_str().into()),
        player_custom_path: Some(settings.player.custom_path.clone()),
        player_custom_args: Some(args),
        low_latency: Some(low_latency),
        disable_ads: Some(channel.disable_ads.unwrap_or(streaming.disable_ads)),
        player_input: Some(settings.player.input.as_str().into()),
        webbrowser: Some(streaming.webbrowser),
        webbrowser_headless: Some(streaming.webbrowser_headless),
        webbrowser_executable: Some(streaming.webbrowser_executable.clone()),
        // An offline channel is reported at once.
        retry_streams: Some(0),
        retry_max: Some(0),
        player_no_close: Some(streaming.player_no_close),
        auto_catch_up: Some(mpv.auto_catch_up && player == PlayerId::Mpv),
        rewind_disk_bytes: settings.player.rewind_disk_bytes(),
        volume_mode: Some(mpv.volume_mode.as_str().into()),
        volume_custom: Some(mpv.volume_custom),
        volume_max: Some(mpv.volume_boost),
        reserve_chat: Some(beside_chat),
        replace_existing: Some(mode == OpenMode::Seamless && !watching.running().is_empty()),
        slot_index: Some(slot as u32),
        slot_count: Some(slots.len() as u32),
        layout: Some(streaming.multistream_layout.as_str().into()),
    }
}

pub fn keep_streamlink_warm(app: &AppHandle, settings: &Settings) {
    use crate::host::HostExt;
    let Some(streaming) = app.shared_streaming() else {
        return;
    };
    let on = settings.streaming.prepare_streams;
    let source = settings.streamlink.clone();
    let revision = streaming.next_ahead_revision();
    host::runtime().spawn_blocking(move || {
        let program =
            streaming::resolve_streamlink(source.source.as_str(), Some(&source.custom_path));
        let program = program.ok().filter(|_| on).map(|(path, _)| path);
        streaming::keep_warm(&streaming, revision, program);
    });
}

pub fn hover(state: &mut State, stream: &Stream, over: bool) {
    let login = stream.login();
    let hovered = &mut state.watching.hovered;
    if !over {
        hovered.take_if(|known| *known == login);
        return;
    }
    *hovered = Some(login.clone());
    let Some(app) = state.app.clone() else { return };
    let stream = stream.clone();
    host::spawn(async move {
        tokio::time::sleep(REST).await;
        app.ui().update_if(move |state, _| {
            if state.watching.hovered.as_ref() == Some(&login) {
                prepare(state, &stream);
            }
            false
        });
    });
}

fn prepare(state: &State, stream: &Stream) {
    let Some(app) = state.app.clone() else { return };
    if !state.settings.streaming.prepare_streams
        || state.watching.open_channels().contains(&stream.login())
    {
        return;
    }
    use crate::host::HostExt;
    let Some(streaming) = app.shared_streaming() else {
        return;
    };
    let request = launch_request(&state.settings, stream, &state.watching);
    let revision = streaming.ahead_revision();
    host::runtime().spawn_blocking(move || {
        // The click reports what is wrong.
        if let Err(error) = streaming::prepare_stream(&streaming, revision, &request) {
            diagnostics::log_line(&format!("[prepare] {error}"));
        }
    });
}

pub fn watch(state: &mut State, stream: Stream) {
    let Some(app) = state.app.clone() else { return };
    let login = stream.login();
    let streaming = &state.settings.streaming;
    let watching = &mut state.watching;
    // A second click while the first is still starting.
    if watching.starting.contains(&login) {
        return;
    }
    watching.error = None;
    let open = watching.open_channels();
    let capacity = streaming.multistream_layout.capacity();
    let multi = streaming.stream_open_mode == OpenMode::Multistream;
    if multi && !open.contains(&login) && open.len() >= capacity {
        watching.error = Some(format!(
            "Layout holds {capacity} streams. Stop one or pick a larger layout."
        ));
        return;
    }
    watching.starting.push(login.clone());
    watching.sync_slots(streaming.stream_open_mode);
    let request = launch_request(&state.settings, &stream, watching);
    if let Some(chats) = &watching.chats {
        // A replaced stream's chat goes as the new one opens.
        let replaces = streaming.stream_open_mode == OpenMode::Seamless;
        let wanted = match watching.chats(&state.settings) {
            Chats::Shared(channels) if replaces => {
                Chats::Shared(channels.into_iter().filter(|c| *c == login).collect())
            }
            other => other,
        };
        if wanted != Chats::Shared(Vec::new()) {
            let _ = chats.send(wanted);
        }
    }
    blocking(
        &app,
        |app| {
            use crate::host::HostExt;
            let detail = format!("channel={}", request.channel);
            diagnostics::log_event(DebugCategory::Windows, "stream.start", &detail);
            let streaming = app.shared_streaming().ok_or("the backend is not running")?;
            streaming::start_stream(app, &streaming, request).map_err(|e| e.to_string())
        },
        move |state, result: Result<StreamSession, String>, tx| {
            state
                .watching
                .starting
                .retain(|starting| *starting != login);
            match result {
                Ok(session) => {
                    let settings = &state.settings;
                    if settings.chat.provider == ChatProvider::Embedded
                        && settings.chat_enabled(&login)
                    {
                        state.watching.active_chat = Some(login);
                    }
                    if settings.gui.minimize_on_watch {
                        tx.minimize();
                    }
                    let id = session.id.clone();
                    let watching = &mut state.watching;
                    watching.sources.insert(id.clone(), stream);
                    watching.sessions.retain(|known| known.id != id);
                    watching.sessions.push(session);
                    find_broadcast(state, &id);
                }
                Err(error) => state.watching.error = Some(error),
            }
            sync(state);
            refresh(state);
        },
    );
}

/// Re-read the backend's sessions.
pub fn refresh(state: &mut State) {
    let Some(app) = state.app.clone() else { return };
    state.watching.refreshes += 1;
    let refresh = state.watching.refreshes;
    blocking(
        &app,
        |app| {
            use crate::host::HostExt;
            streaming::list_sessions(&*app.shared_streaming()?).ok()
        },
        move |state, sessions, _| {
            // An older list may lack a stream that has started since.
            if state.watching.refreshes != refresh {
                return;
            }
            if let Some(sessions) = sessions {
                set_sessions(state, sessions);
            }
        },
    );
}

fn set_sessions(state: &mut State, mut sessions: Vec<StreamSession>) {
    let watching = &mut state.watching;
    let had_sessions = !watching.sessions.is_empty();
    for session in &mut sessions {
        if let Some(known) = watching
            .sessions
            .iter()
            .find(|known| known.id == session.id)
        {
            let next = next_status(known, &session.phase, session.ready, &session.status);
            (session.ready, session.phase, session.status) = next;
        }
    }
    watching
        .sources
        .retain(|id, _| sessions.iter().any(|session| session.id == *id));
    if let Some(chat) = &watching.active_chat {
        if !sessions
            .iter()
            .any(|s| s.channel.eq_ignore_ascii_case(chat))
        {
            watching.active_chat = sessions.first().map(|s| s.channel.to_lowercase());
        }
    }
    watching.sessions = sessions;
    // Watching hid the window; bring it back once the last stream is closed.
    if had_sessions && watching.sessions.is_empty() && state.settings.gui.minimize_on_watch {
        if let Some(app) = &state.app {
            app.ui().show();
            app.ui().focus();
        }
    }
    sync(state);
}

pub fn on_status(state: &mut State, payload: &serde_json::Value) {
    let text = |key: &str| payload[key].as_str().unwrap_or_default();
    let id = text("id");
    let Some(session) = state.watching.sessions.iter_mut().find(|s| s.id == id) else {
        return;
    };
    let ready = payload["ready"].as_bool().unwrap_or(false);
    let was_ready = session.ready;
    let next = next_status(session, text("phase"), ready, text("status"));
    (session.ready, session.phase, session.status) = next;
    if session.ready && !was_ready {
        sync(state);
    }
}

pub fn stop(state: &mut State, id: String) {
    let session = state.watching.sessions.iter().find(|s| s.id == id);
    if let Some(channel) = session.map(|session| session.channel.clone()) {
        raids::on_stop(state, Some(&channel));
    }
    let Some(app) = state.app.clone() else { return };
    blocking(
        &app,
        move |app| {
            use crate::host::HostExt;
            let detail = format!("session={}", diagnostics::redact_id(&id));
            diagnostics::log_event(DebugCategory::Windows, "stream.stop", &detail);
            let streaming = app.shared_streaming()?;
            streaming::stop_stream(&streaming, &id)
                .err()
                .map(|e| e.to_string())
        },
        |state, error, _| {
            state.watching.error = error;
            refresh(state);
        },
    );
}

/// Open `stream` in the place of the running channel `from`.
pub fn replace(state: &mut State, from: &str, stream: Stream) {
    let Some(app) = state.app.clone() else { return };
    let from = from.to_lowercase();
    let is_from = |channel: &str| channel.eq_ignore_ascii_case(&from);
    let sessions = &state.watching.sessions;
    let session = sessions.iter().find(|s| s.running && is_from(&s.channel));
    let Some(id) = session.map(|session| session.id.clone()) else {
        watch(state, stream);
        return;
    };
    let stopped = id.clone();
    blocking(
        &app,
        move |app| {
            use crate::host::HostExt;
            let streaming = app.shared_streaming()?;
            streaming::stop_stream(&streaming, &id)
                .err()
                .map(|e| e.to_string())
        },
        move |state, error, _| {
            if error.is_some() {
                state.watching.error = error;
                return;
            }
            let watching = &mut state.watching;
            watching.hand_over(&stopped, &from, &stream.login());
            watch(state, stream);
        },
    );
}

/// The channel whose chat the Watching page shows, with embedded chat on.
pub fn embedded_chat(state: &State) -> Option<String> {
    let settings = &state.settings;
    if settings.chat.provider != ChatProvider::Embedded {
        return None;
    }
    let mut running = state.watching.running();
    running.retain(|login| settings.chat_enabled(login));
    let active = state
        .watching
        .active_chat
        .as_ref()
        .filter(|chat| running.contains(chat));
    active.cloned().or_else(|| running.into_iter().next())
}

pub fn stop_all(state: &mut State) {
    raids::on_stop(state, None);
    let Some(app) = state.app.clone() else { return };
    blocking(
        &app,
        |app| {
            use crate::host::HostExt;
            diagnostics::log_event(DebugCategory::Windows, "stream.stop_all", "");
            let streaming = app.shared_streaming()?;
            streaming::stop_all(&streaming).err().map(|e| e.to_string())
        },
        |state, error, _| {
            state.watching.error = error;
            refresh(state);
        },
    );
}

pub fn toggle_mute(state: &mut State, id: String) {
    let Some(app) = state.app.clone() else { return };
    let session = id.clone();
    blocking(
        &app,
        move |app| {
            use crate::host::HostExt;
            let streaming = app.shared_streaming().ok_or("the backend is not running")?;
            streaming::toggle_stream_mute(&streaming, &id).map_err(|e| e.to_string())
        },
        move |state, result: Result<bool, String>, _| match result {
            Ok(muted) => {
                let sessions = &mut state.watching.sessions;
                if let Some(session) = sessions.iter_mut().find(|s| s.id == session) {
                    session.muted = muted;
                }
            }
            Err(error) => state.watching.error = Some(error),
        },
    );
}

/// Run presence again after the website session it needs changed.
pub fn restart_presence(state: &mut State) {
    state.watching.presence_key.clear();
    sync_presence(state);
}

/// Put the multistream tile at `from` where the one at `to` is.
pub fn move_slot_to(state: &mut State, from: usize, to: usize) {
    let slots = &mut state.watching.slots;
    if from != to && from < slots.len() && to < slots.len() {
        let slot = slots.remove(from);
        slots.insert(to, slot);
        sync(state);
    }
}

/// Search results do not say which broadcast is on; presence needs its id.
fn find_broadcast(state: &mut State, session: &str) {
    let Some(app) = state.app.clone() else { return };
    let Some(source) = state.watching.sources.get(session) else {
        return;
    };
    if !source.id.is_empty() {
        return;
    }
    let (login, session) = (source.login(), session.to_owned());
    host::spawn(async move {
        let Ok(page) = crate::twitch::channel_stream(login).await else {
            return;
        };
        let Some(stream) = page.into_parts().0.into_iter().next() else {
            return;
        };
        app.ui().update_if(move |state, _| {
            if let Some(source) = state.watching.sources.get_mut(&session) {
                *source = stream;
                sync_presence(state);
            }
            false
        });
    });
}

/// Swap a multistream tile with its neighbour.
pub fn move_slot(state: &mut State, channel: &str, forward: bool) {
    let slots = &mut state.watching.slots;
    let Some(from) = slots
        .iter()
        .position(|slot| slot.eq_ignore_ascii_case(channel))
    else {
        return;
    };
    let to = if forward {
        from + 1
    } else {
        from.wrapping_sub(1)
    };
    if to < slots.len() {
        slots.swap(from, to);
        sync(state);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session(channel: &str, ready: bool) -> StreamSession {
        StreamSession {
            id: channel.into(),
            channel: channel.into(),
            quality: "best".into(),
            title: None,
            game: None,
            running: true,
            status: "Playing".into(),
            phase: if ready { "ready" } else { "starting" }.into(),
            ready,
            muted: false,
        }
    }

    fn settings(mode: OpenMode, provider: ChatProvider) -> Settings {
        let mut settings = Settings::default();
        settings.streaming.stream_open_mode = mode;
        settings.chat.provider = provider;
        settings
    }

    #[test]
    fn log_lines_do_not_replace_playing() {
        let playing = session("a", true);
        assert_eq!(next_status(&playing, "info", false, "hls noise").1, "ready");
        assert_eq!(next_status(&playing, "ended", false, "bye").1, "ended");
    }

    #[test]
    fn slots_keep_their_order_and_a_starting_stream_holds_one() {
        let mut watching = Watching {
            sessions: vec![session("a", true), session("b", true), session("c", true)],
            slots: vec!["c".into(), "gone".into(), "a".into()],
            starting: vec!["d".into()],
            ..Watching::default()
        };
        watching.sync_slots(OpenMode::Multistream);
        assert_eq!(watching.slots, ["c", "a", "b", "d"]);
        watching.sync_slots(OpenMode::Seamless);
        assert!(watching.slots.is_empty());
    }

    #[test]
    fn a_raid_target_takes_over_the_tile() {
        let mut watching = Watching {
            sessions: vec![session("a", true), session("b", true)],
            slots: vec!["a".into(), "b".into()],
            active_chat: Some("a".into()),
            ..Watching::default()
        };
        let id = watching.sessions[0].id.clone();
        watching.hand_over(&id, "a", "c");
        watching.starting = vec!["c".into()];
        watching.sync_slots(OpenMode::Multistream);
        assert_eq!(watching.slots, ["c", "b"]);
        assert_eq!(watching.active_chat.as_deref(), Some("c"));
    }

    #[test]
    fn chats_follow_the_open_mode_and_channel_overrides() {
        let watching = Watching {
            sessions: vec![session("a", true), session("b", true)],
            ..Watching::default()
        };
        let mut settings = settings(OpenMode::Independent, ChatProvider::Chatterino);
        settings.edit_channel("b", |channel| channel.chat_enabled = Some(false));
        assert_eq!(
            watching.chats(&settings),
            Chats::PerStream(vec!["a".into()])
        );
        settings.chat.provider = ChatProvider::Embedded;
        assert_eq!(watching.chats(&settings), Chats::None);
    }

    #[test]
    fn independent_players_are_never_tiled() {
        let watching = Watching {
            sessions: vec![session("a", true)],
            ..Watching::default()
        };
        let plan = watching.layout_plan(&settings(OpenMode::Independent, ChatProvider::Embedded));
        assert_eq!(plan.layout, Some("independent"));
        assert_eq!(plan.linked, Some(false));
        assert!(!plan.reserve_chat);
    }

    #[test]
    fn seamless_replaces_only_when_something_runs() {
        let stream = Stream {
            user_login: "New".into(),
            ..Stream::default()
        };
        let settings = settings(OpenMode::Seamless, ChatProvider::Embedded);
        let mut watching = Watching::default();
        let request = launch_request(&settings, &stream, &watching);
        assert_eq!(request.replace_existing, Some(false));
        watching.sessions.push(session("old", true));
        let request = launch_request(&settings, &stream, &watching);
        assert_eq!(request.replace_existing, Some(true));
        assert_eq!((request.slot_index, request.slot_count), (Some(0), Some(1)));
    }
}
