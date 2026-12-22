//! Named states with made-up data, for `--snap` screenshots and view tests.

use crate::auth::AuthSession;
use crate::channel_points::{
    ChannelPointsPoll, ChannelPointsPollChoice, ChannelPointsPrediction,
    ChannelPointsPredictionOutcome, ChannelPointsReward, ChannelPointsSnapshot,
};
use crate::channel_points_claim_auth::ChannelPointsClaimAuthStatus;
use crate::connections::Install;
use crate::doctor::{DoctorReport, Package, ToolStatus};
use crate::feed::Feed;
use crate::hud::Huds;
use crate::polls::Polls;
use crate::raids::Raids;
use crate::settings::{FollowedView, OpenMode, PlayerInput, RewindStore, ThemeMode};
use crate::settings_form::{sync_drafts, Tab};
use crate::state::{Route, State};
use crate::streaming::StreamSession;
use crate::twitch::{Channel, Follow, Game, Stream};
use crate::updates::{Phase, Updates};

type Scene = (&'static str, fn(&mut State));

pub static ALL: &[Scene] = &[
    ("login", |s| {
        s.auth.loading = false;
        s.settings.gui.onboarding_done = true;
    }),
    ("followed", followed),
    ("followed-list", |s| {
        followed(s);
        s.settings.gui.followed_view = FollowedView::List;
    }),
    ("followed-detail", |s| {
        followed(s);
        s.settings.gui.followed_view = FollowedView::List;
        let first = &mut s.followed.items[0];
        first.is_mature = true;
        first.tags = Some(vec!["English".into(), "Cozy".into(), "NoSpoilers".into()]);
        s.followers = [("u0".to_owned(), 1_234_567)].into();
        s.open_row = Some("s0".into());
    }),
    ("watching-empty", |s| {
        followed(s);
        s.route = Route::Watching;
    }),
    ("followed-no-match", |s| {
        followed(s);
        s.settings.gui.hide_mature_followed = true;
        s.followed_search = rune::TextEdit::new("nothing");
    }),
    ("followed-pins", |s| {
        followed(s);
        s.settings.theme = ThemeMode::Light;
        s.settings.gui.pinned_followed = vec!["streamer3".into(), "streamer7".into()];
    }),
    ("streams", |s| {
        followed(s);
        s.streams = Feed::loaded(streams(40));
        s.route = Route::Streams;
    }),
    ("streams-error", |s| {
        followed(s);
        s.streams.error = Some("network_unavailable".into());
        s.route = Route::Streams;
    }),
    ("streams-stale", |s| {
        followed(s);
        s.streams = Feed::loaded(streams(40));
        s.streams.error = Some("network_unavailable".into());
        s.route = Route::Streams;
    }),
    ("games", |s| {
        followed(s);
        s.games = Feed::loaded(games(30));
        s.route = Route::Games;
    }),
    ("search", |s| {
        followed(s);
        s.route = Route::Search;
    }),
    ("channel", |s| {
        followed(s);
        s.channel_stream = Feed::loaded(streams(1));
        s.route = Route::Channel("streamer0".into());
    }),
    ("watching", |s| {
        followed(s);
        s.settings.streaming.stream_open_mode = OpenMode::Multistream;
        s.watching.sessions = vec![
            session("streamer1", "ready"),
            session("fourteen_chars", "ads"),
        ];
        s.watching.slots = vec!["fourteen_chars".into(), "streamer1".into()];
        s.route = Route::Watching;
    }),
    ("multistream", multistream),
    ("multistream-results", |s| {
        multistream(s);
        s.ms_search = rune::TextEdit::new("stream");
        s.ms_query = "stream".into();
        s.ms_found = Feed::loaded(channels(6)).of("stream");
        s.follows = Feed::loaded(vec![Follow {
            broadcaster_id: "u2".into(),
            broadcaster_login: "streamer2".into(),
        }]);
    }),
    ("multistream-off", |s| {
        followed(s);
        s.route = Route::Multistream;
    }),
    ("settings", |s| settings(s, Tab::Interface)),
    ("settings-streaming", |s| {
        settings(s, Tab::Streaming);
        s.settings.streaming.stream_open_mode = OpenMode::Multistream;
    }),
    ("settings-player", |s| settings(s, Tab::Player)),
    ("settings-player-help", |s| {
        settings(s, Tab::Player);
        s.open_panel = Some("player-help");
    }),
    ("settings-player-disk", |s| {
        settings(s, Tab::Player);
        s.settings.player.mpv.rewind_store = RewindStore::Disk;
        s.open_panel = Some("disk-help");
    }),
    ("settings-player-input", |s| {
        settings(s, Tab::Player);
        s.settings.player.mpv.rewind_store = RewindStore::Disk;
        s.settings.player.input = PlayerInput::Http;
    }),
    ("settings-notifications", |s| {
        settings(s, Tab::Notifications);
        s.settings.notifications.muted_followed = vec!["streamer4".into()];
    }),
    ("settings-hotkeys", |s| settings(s, Tab::Hotkeys)),
    ("settings-channels", |s| {
        settings(s, Tab::Channels);
        s.settings.edit_channel("streamer1", |channel| {
            channel.quality = Some("720p60".into())
        });
        sync_drafts(s);
    }),
    ("settings-general", |s| {
        settings(s, Tab::General);
        s.settings.theme = ThemeMode::Light;
        s.settings.gui.debug_mode = true;
    }),
    ("about", about),
    ("website-panel", |s| {
        followed(s);
        s.open_panel = Some("website-chip");
    }),
    ("claims-panel", |s| {
        about(s);
        s.open_panel = Some("claims-chip");
    }),
    ("onboarding", |s| onboarding(s, 0)),
    ("onboarding-player", |s| {
        onboarding(s, 1);
        missing_player(s);
    }),
    ("onboarding-player-installing", |s| {
        onboarding(s, 1);
        missing_player(s);
        let installs = &mut s.connections.installs;
        installs.insert(Package::Mpv, Install::Running);
    }),
    ("onboarding-player-slow", |s| {
        onboarding(s, 1);
        missing_player(s);
        let installs = &mut s.connections.installs;
        installs.insert(Package::Mpv, Install::Slow);
    }),
    ("onboarding-player-failed", |s| {
        onboarding(s, 1);
        missing_player(s);
        let installs = &mut s.connections.installs;
        installs.insert(Package::Mpv, Install::Failed);
    }),
    ("onboarding-player-no-winget", |s| {
        onboarding(s, 1);
        missing_player(s);
        if let Some(report) = &mut s.connections.doctor {
            report.winget = false;
        }
    }),
    ("onboarding-chat", |s| onboarding(s, 2)),
    ("onboarding-chat-found", |s| {
        onboarding(s, 2);
        if let Some(report) = &mut s.connections.doctor {
            report.chatterino = report.mpv.clone();
        }
    }),
    ("onboarding-login", |s| {
        onboarding(s, 3);
        s.auth.session = None;
    }),
    ("onboarding-connections", |s| onboarding(s, 4)),
    ("changelog", |s| {
        about(s);
        s.updates.changelog = Some(5);
    }),
    ("update", |s| {
        about(s);
        s.updates = Updates::sample(Phase::Downloading(42), NOTES);
    }),
    ("update-failed", |s| {
        about(s);
        s.settings.theme = ThemeMode::Light;
        s.updates = Updates::sample(Phase::Failed, NOTES);
    }),
    ("poll", |s| {
        followed(s);
        s.polls = Polls::sample("streamer1", Some(poll()), None);
    }),
    ("prediction", |s| {
        followed(s);
        s.polls = Polls::sample("streamer1", None, Some(prediction("p", "ACTIVE")));
        s.points
            .receive("streamer1", snapshot("streamer1", 5000, Vec::new()));
        overlay("poll-overlay", (360.0, 340.0), super::polls::window);
    }),
    ("hud", |s| {
        hud(s, false);
        overlay("points-hud-streamer1", (200.0, 36.0), super::hud::view);
    }),
    ("hud-open", |s| {
        hud(s, true);
        s.huds.get_mut("streamer1").unwrap().picked = Some("say-hello".into());
        overlay("points-hud-streamer1", (280.0, 396.0), super::hud::view);
    }),
    ("raid", |s| {
        followed(s);
        s.watching.sessions = vec![session("streamer1", "ready")];
        s.raids = Raids::sample("streamer1", "streamer2");
        let (width, height) = crate::raids::SIZE;
        overlay(
            "raid-overlay",
            (width as f32, height as f32),
            super::raid::view,
        );
    }),
    ("watching-chat", |s| {
        followed(s);
        s.watching.sessions = vec![session("streamer1", "ready")];
        s.route = Route::Watching;
    }),
];

/// Also render an overlay window: `--window <key>`.
fn overlay(key: &str, size: (f32, f32), view: fn(&State, &mut rune::Cx<State>) -> rune::El) {
    let options = rune::WindowOptions::default()
        .transparent(true)
        .borderless(true);
    let spec = rune::SharedWindowSpec::new(key, key, size, view);
    rune::scene_window(spec.min_size((1.0, 1.0)).options(options));
}

const NOTES: &str = "## Fixed\n\n- The **monitor switch** stays in the corner.\n- See [the notes](https://example.com/notes).\n";

fn onboarding(s: &mut State, step: usize) {
    about(s);
    s.route = Route::Followed;
    s.settings.gui.onboarding_done = false;
    s.onboarding_step = step;
}

fn missing_player(s: &mut State) {
    if let Some(report) = &mut s.connections.doctor {
        report.mpv = report.chatterino.clone();
    }
}

/// The chip on `streamer1`'s player, with its list open or not.
pub fn hud(s: &mut State, open: bool) {
    followed(s);
    let rewards = vec![
        reward("Say hello", 100, true),
        reward("Hydrate", 300, false),
        reward("Pick the next game", 50_000, false),
    ];
    s.points
        .receive("streamer1", snapshot("streamer1", 12_345, rewards));
    let width = crate::hud::chip_width(s, "streamer1");
    s.huds = Huds::sample("streamer1", open, width);
}

fn reward(title: &str, cost: u64, asks: bool) -> ChannelPointsReward {
    ChannelPointsReward {
        id: title.to_lowercase().replace(' ', "-"),
        title: title.into(),
        cost,
        image_url: None,
        is_paused: false,
        in_stock: true,
        is_enabled: true,
        is_user_input_required: asks,
        prompt: asks.then(|| "Your message is read out on stream.".into()),
        cooldown_seconds: 0,
    }
}

pub fn snapshot(
    login: &str,
    balance: u64,
    rewards: Vec<ChannelPointsReward>,
) -> ChannelPointsSnapshot {
    ChannelPointsSnapshot {
        channel_login: login.into(),
        balance,
        bonus_available: false,
        bonus_claimed: false,
        claim_http_status: None,
        claim_error: None,
        poll: None,
        prediction: None,
        rewards,
    }
}

pub fn poll() -> ChannelPointsPoll {
    let choice = |id: &str, votes: u64| ChannelPointsPollChoice {
        id: id.into(),
        title: format!("Option {id}"),
        votes,
        points: 0,
        total_voters: votes,
    };
    ChannelPointsPoll {
        id: "poll".into(),
        title: "What should we play next?".into(),
        status: "ACTIVE".into(),
        remaining_seconds: Some(90),
        cost: 100,
        voted_choice_id: Some("b".into()),
        choices: vec![choice("a", 1200), choice("b", 800)],
    }
}

pub fn prediction(id: &str, status: &str) -> ChannelPointsPrediction {
    let outcome = |id: &str, points: u64| ChannelPointsPredictionOutcome {
        id: id.into(),
        title: format!("Outcome {id}"),
        points,
        users: 12,
    };
    ChannelPointsPrediction {
        id: id.into(),
        title: "Will they win this round?".into(),
        status: status.into(),
        created_at: Some("2023-11-14T20:13:20Z".into()),
        window_seconds: Some(120),
        predicted_outcome_id: None,
        predicted_points: None,
        outcomes: vec![outcome("yes", 125_000), outcome("no", 80_000)],
    }
}

fn multistream(s: &mut State) {
    followed(s);
    s.settings.streaming.stream_open_mode = OpenMode::Multistream;
    s.watching.sessions = vec![session("streamer1", "ready"), session("streamer2", "ads")];
    s.watching.slots = vec!["streamer2".into(), "streamer1".into()];
    s.route = Route::Multistream;
}

fn settings(s: &mut State, tab: Tab) {
    followed(s);
    s.route = Route::Settings;
    s.form.tab = tab;
    sync_drafts(s);
}

fn about(s: &mut State) {
    followed(s);
    s.route = Route::About;
    s.connections.web = Some(Err("The website session expired".into()));
    s.connections.claims = Some(Ok(ChannelPointsClaimAuthStatus {
        configured: true,
        login: Some("viewer".into()),
        user_id: Some("1".into()),
    }));
    let found = ToolStatus {
        found: true,
        path: Some("C:/Tools/tool.exe".into()),
        version: Some("7.1.0".into()),
        source: Some("system".into()),
    };
    s.connections.doctor = Some(DoctorReport {
        streamlink: found.clone(),
        mpv: found,
        chatterino: ToolStatus {
            found: false,
            path: None,
            version: None,
            source: None,
        },
        min_streamlink_version: "6.0.0".into(),
        winget: true,
    });
}

fn channels(count: usize) -> Vec<Channel> {
    let channel = |index: usize| Channel {
        id: format!("u{index}"),
        broadcaster_login: format!("streamer{index}"),
        display_name: format!("Streamer{index}"),
        title: "What the channel is playing".into(),
        is_live: index.is_multiple_of(2),
        ..Channel::default()
    };
    (0..count).map(channel).collect()
}

pub fn followed(s: &mut State) {
    // `--theme dark|light` picks.
    s.settings.theme = ThemeMode::System;
    s.auth.loading = false;
    s.auth.session = Some(AuthSession {
        logged_in: true,
        user_id: Some("1".into()),
        login: Some("viewer".into()),
        display_name: Some("Viewer".into()),
        profile_image_url: None,
        scopes: Vec::new(),
    });
    s.now = 1_700_010_000_000;
    s.settings.gui.onboarding_done = true;
    s.followed = Feed::loaded(streams(23));
}

pub fn streams(count: usize) -> Vec<Stream> {
    let stream = |index: usize| Stream {
        id: format!("s{index}"),
        user_id: format!("u{index}"),
        user_login: format!("streamer{index}"),
        user_name: format!("Streamer{index}"),
        game_id: "g1".into(),
        game_name: "Just Chatting".into(),
        title: "A stream title that is a little too long to fit on one line".into(),
        viewer_count: 90_000 / (index as u64 + 1),
        started_at: "2023-11-14T20:13:20Z".into(),
        language: "en".into(),
        is_mature: index % 5 == 4,
        ..Stream::default()
    };
    (0..count).map(stream).collect()
}

fn games(count: usize) -> Vec<Game> {
    let game = |index: usize| Game {
        id: format!("g{index}"),
        name: format!("Category number {index}"),
        ..Game::default()
    };
    (0..count).map(game).collect()
}

pub fn session(channel: &str, phase: &str) -> StreamSession {
    StreamSession {
        id: channel.into(),
        channel: channel.into(),
        quality: "best".into(),
        title: None,
        game: Some("Just Chatting".into()),
        running: true,
        status: phase.into(),
        phase: phase.into(),
        ready: phase == "ready",
        muted: false,
    }
}
