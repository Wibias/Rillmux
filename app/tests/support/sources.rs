//! Production source text for string-contract tests.
//!
//! Several large modules are split into focused shards composed with `include!`.
//! The contract tests search the production text, so they read those shards in
//! composition order instead of the thin wrapper file.
#![allow(dead_code)]

pub const CHANNEL_POINTS: &str = concat!(
    include_str!("../../src/backend/channel_points/types_cache.rs"),
    "\n",
    include_str!("../../src/backend/channel_points/gql_parse.rs"),
    "\n",
    include_str!("../../src/backend/channel_points/realtime_fetch.rs"),
    "\n",
    include_str!("../../src/backend/channel_points/commands.rs"),
);

pub const WINDOWS_LAYOUT: &str = concat!(
    include_str!("../../src/backend/streaming/windows_layout/chatterino_spawn.rs"),
    "\n",
    include_str!("../../src/backend/streaming/windows_layout/mpv/args.rs"),
    "\n",
    include_str!("../../src/backend/streaming/windows_layout/mpv/player_window.rs"),
    "\n",
    include_str!("../../src/backend/streaming/windows_layout/mpv/window_move.rs"),
    "\n",
    include_str!("../../src/backend/streaming/windows_layout/mpv/raise.rs"),
    "\n",
    include_str!("../../src/backend/streaming/windows_layout/process_ownership.rs"),
);

pub const DOCK: &str = concat!(
    include_str!("../../src/backend/dock/geometry.rs"),
    "\n",
    include_str!("../../src/backend/dock/config.rs"),
    "\n",
    include_str!("../../src/backend/dock/session.rs"),
    "\n",
    include_str!("../../src/backend/dock/win32_monitors.rs"),
    "\n",
    include_str!("../../src/backend/dock/grip_thread.rs"),
    "\n",
    include_str!("../../src/backend/dock/grip_api.rs"),
    "\n",
    include_str!("../../src/backend/dock/grip_model.rs"),
    "\n",
    include_str!("../../src/backend/dock/grip_proc.rs"),
    "\n",
    include_str!("../../src/backend/dock/grip_windows.rs"),
    "\n",
    include_str!("../../src/backend/dock/grip_sync.rs"),
);

pub const CHANNEL_POINTS_REALTIME: &str = concat!(
    include_str!("../../src/backend/channel_points_realtime/state.rs"),
    "\n",
    include_str!("../../src/backend/channel_points_realtime/sync_api.rs"),
    "\n",
    include_str!("../../src/backend/channel_points_realtime/session.rs"),
    "\n",
    include_str!("../../src/backend/channel_points_realtime/raids.rs"),
    "\n",
    include_str!("../../src/backend/channel_points_realtime/socket.rs"),
);

pub const VIEWER_PRESENCE: &str = concat!(
    include_str!("../../src/backend/viewer_presence/state.rs"),
    "\n",
    include_str!("../../src/backend/viewer_presence/sync.rs"),
    "\n",
    include_str!("../../src/backend/viewer_presence/worker.rs"),
    "\n",
    include_str!("../../src/backend/viewer_presence/playback.rs"),
    "\n",
    include_str!("../../src/backend/viewer_presence/telemetry.rs"),
);

pub const STREAMING_RUNTIME: &str = concat!(
    include_str!("../../src/backend/streaming/runtime/status.rs"),
    "\n",
    include_str!("../../src/backend/streaming/runtime/handoff.rs"),
    "\n",
    include_str!("../../src/backend/streaming/runtime/reload.rs"),
    "\n",
    include_str!("../../src/backend/streaming/runtime/prepare.rs"),
    "\n",
    include_str!("../../src/backend/streaming/runtime/warm.rs"),
    "\n",
    include_str!("../../src/backend/streaming/runtime/start.rs"),
    "\n",
    include_str!("../../src/backend/streaming/runtime/sessions.rs"),
    "\n",
    include_str!("../../src/backend/streaming/runtime/teardown.rs"),
    "\n",
    include_str!("../../src/backend/streaming/runtime/player_windows.rs"),
);

/// The interface around the backend.
pub const APP: &str = concat!(
    include_str!("../../src/main.rs"),
    "\n",
    include_str!("../../src/state.rs"),
    "\n",
    include_str!("../../src/watching.rs"),
    "\n",
    include_str!("../../src/points.rs"),
    "\n",
    include_str!("../../src/polls.rs"),
    "\n",
    include_str!("../../src/raids.rs"),
);

pub const OVERLAYS: &str = concat!(
    include_str!("../../src/backend/streaming/overlays/rect.rs"),
    "\n",
    include_str!("../../src/backend/streaming/overlays/caption.rs"),
    "\n",
    include_str!("../../src/backend/streaming/overlays/policy.rs"),
    "\n",
    include_str!("../../src/backend/streaming/overlays/hud.rs"),
    "\n",
    include_str!("../../src/backend/streaming/overlays/window.rs"),
    "\n",
    include_str!("../../src/backend/streaming/overlays/layout_watch.rs"),
);

pub const EVENTSUB: &str = concat!(
    include_str!("../../src/backend/eventsub/status.rs"),
    "\n",
    include_str!("../../src/backend/eventsub/state.rs"),
    "\n",
    include_str!("../../src/backend/eventsub/supervisor.rs"),
    "\n",
    include_str!("../../src/backend/eventsub/session.rs"),
    "\n",
    include_str!("../../src/backend/eventsub/subscriptions.rs"),
    "\n",
    include_str!("../../src/backend/eventsub/wire.rs"),
);

pub const TWITCH_WEB_AUTH: &str = concat!(
    include_str!("../../src/backend/twitch_web_auth/model.rs"),
    "\n",
    include_str!("../../src/backend/twitch_web_auth/runtime.rs"),
    "\n",
    include_str!("../../src/backend/twitch_web_auth/store.rs"),
    "\n",
    include_str!("../../src/backend/twitch_web_auth/streamlink.rs"),
    "\n",
    include_str!("../../src/backend/twitch_web_auth/status.rs"),
);

pub const STREAMING_DOCK: &str = concat!(
    include_str!("../../src/backend/streaming/dock/layout.rs"),
    "\n",
    include_str!("../../src/backend/streaming/dock/apply.rs"),
    "\n",
    include_str!("../../src/backend/streaming/dock/watchdog.rs"),
    "\n",
    include_str!("../../src/backend/streaming/dock/focus.rs"),
    "\n",
    include_str!("../../src/backend/streaming/dock/members.rs"),
    "\n",
    include_str!("../../src/backend/streaming/dock/commands.rs"),
);
