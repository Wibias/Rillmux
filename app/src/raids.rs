//! Following a raid: the prompt over the player and the switch to its target.
//! Port of `RaidBanner` and `followRaid`.

use std::time::{Duration, Instant};

use rune::WindowHandle;
use serde::Deserialize;

use crate::host::{self, AppHandle, HostExt};
use crate::state::State;
use crate::streaming::{self, OverlayRect, StreamSession};
use crate::twitch::{self, Stream};
use crate::{diagnostics, overlay_window, watching};

const LABEL: &str = "raid-overlay";
pub const SIZE: (f64, f64) = (420.0, 92.0);
/// How long an answered raid is not asked about again.
const COOLDOWN: Duration = Duration::from_secs(60);
const START_SECONDS: u64 = 90;
const GO_SECONDS: u64 = 15;

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Raid {
    pub from_channel: String,
    pub to_channel: String,
    to_user_id: String,
    remaining_seconds: Option<u64>,
    kind: Option<String>,
    /// The stream went offline by itself, as it does soon after a raid.
    #[serde(skip)]
    source_ended: bool,
}

impl Raid {
    /// Not once the user has closed the raiding stream.
    fn is_wanted(&self, sessions: &[StreamSession]) -> bool {
        self.source_ended
            || sessions
                .iter()
                .any(|s| s.channel.eq_ignore_ascii_case(&self.from_channel))
    }

    fn key(&self) -> (String, String) {
        (
            self.from_channel.to_lowercase(),
            self.to_channel.to_lowercase(),
        )
    }

    fn seconds(&self) -> u64 {
        let default = if self.kind.as_deref() == Some("start") {
            START_SECONDS
        } else {
            GO_SECONDS
        };
        self.remaining_seconds
            .filter(|seconds| *seconds > 0)
            .unwrap_or(default)
    }

    /// The raid is leaving now, not just announced.
    fn is_going(&self) -> bool {
        self.kind
            .as_deref()
            .is_none_or(|kind| kind.is_empty() || kind == "go")
    }
}

#[derive(Default)]
pub struct Raids {
    /// The first one is on screen.
    queue: Vec<Raid>,
    answered: Vec<((String, String), Instant)>,
    follow_at: Option<Instant>,
    /// Being looked up, to be opened next.
    following: Option<Raid>,
    window: Option<WindowHandle>,
}

impl Raids {
    pub fn shown(&self) -> Option<(&Raid, u64)> {
        let left = self.follow_at?.saturating_duration_since(Instant::now());
        Some((self.queue.first()?, left.as_secs_f64().ceil() as u64))
    }

    /// Take in an announcement. Returns the raid to follow at once: one the
    /// user was already asked about and that now leaves.
    fn receive(&mut self, raid: Raid) -> Option<Raid> {
        let key = raid.key();
        self.answered.retain(|(_, at)| at.elapsed() < COOLDOWN);
        if self.answered.iter().any(|(answered, _)| *answered == key) {
            return None;
        }
        if self.queue.iter().any(|waiting| waiting.key() == key) {
            return raid.is_going().then_some(raid);
        }
        self.queue.push(raid);
        None
    }

    fn drop_raid(&mut self, key: &(String, String)) {
        self.retain(|raid| raid.key() != *key);
    }

    /// Drop the raids whose stream the user closed.
    fn follow_sessions(&mut self, sessions: &[StreamSession]) {
        for raid in &mut self.queue {
            // One that ended stays listed for a few seconds, a closed one does not.
            raid.source_ended |= sessions
                .iter()
                .any(|s| !s.running && s.channel.eq_ignore_ascii_case(&raid.from_channel));
        }
        self.retain(|raid| raid.is_wanted(sessions));
    }

    /// The user stopped `channel`, or every stream.
    fn stop_source(&mut self, channel: Option<&str>) {
        let stopped = |raid: &Raid| {
            channel.is_none_or(|channel| channel.eq_ignore_ascii_case(&raid.from_channel))
        };
        self.following.take_if(|raid| stopped(raid));
        self.retain(|raid| !stopped(raid));
    }

    /// The target of `raid` is known. Returns whether to open it.
    fn found(&mut self, raid: &Raid, sessions: &[StreamSession]) -> bool {
        // Gone if the user stopped its stream meanwhile.
        let current = self.following.take_if(|known| known.key() == raid.key());
        current.is_some_and(|raid| raid.is_wanted(sessions))
    }

    /// Restart the countdown if another raid moved to the front.
    fn retain(&mut self, keep: impl Fn(&Raid) -> bool) {
        let first = self.queue.first().map(Raid::key);
        self.queue.retain(keep);
        if self.queue.first().map(Raid::key) != first {
            self.follow_at = None;
        }
    }

    #[cfg(debug_assertions)]
    pub fn sample(from: &str, to: &str) -> Self {
        let raid = Raid {
            from_channel: from.into(),
            to_channel: to.into(),
            ..Raid::default()
        };
        Self {
            queue: vec![raid],
            follow_at: Some(Instant::now() + Duration::from_secs(GO_SECONDS)),
            ..Self::default()
        }
    }
}

pub fn on_raid(state: &mut State, payload: serde_json::Value) {
    if !state.settings.streaming.follow_raids {
        return;
    }
    let Ok(raid) = serde_json::from_value::<Raid>(payload) else {
        return;
    };
    if raid.from_channel.is_empty() || raid.to_channel.is_empty() {
        return;
    }
    log("raid.received", &raid);
    match state.raids.receive(raid) {
        Some(raid) => follow(state, raid),
        None => show(state),
    }
}

/// Called at the click: the session list only follows a moment later.
pub fn on_stop(state: &mut State, channel: Option<&str>) {
    state.raids.stop_source(channel);
    show(state);
}

pub fn on_cancelled(state: &mut State, payload: serde_json::Value) {
    if let Ok(raid) = serde_json::from_value::<Raid>(payload) {
        state.raids.drop_raid(&raid.key());
        show(state);
    }
}

fn log(event: &str, raid: &Raid) {
    let (from, to) = raid.key();
    let detail = format!("from={from} to={to}");
    diagnostics::log_event(diagnostics::DebugCategory::Raids, event, &detail);
}

/// Once a second: count down, and follow at zero. Returns whether the prompt changed.
pub fn second(state: &mut State) -> bool {
    if state.raids.queue.is_empty() {
        return false;
    }
    if !state.settings.streaming.follow_raids {
        state.raids.retain(|_| false);
        show(state);
        return true;
    }
    state.raids.follow_sessions(&state.watching.sessions);
    // Closes the prompt or moves on to the next raid, if the first one went.
    show(state);
    if state.raids.follow_at.is_some_and(|at| at <= Instant::now()) {
        answer(state, true);
    }
    true
}

/// "Follow now" or "Stay" on the raid that is shown.
pub fn answer(state: &mut State, accept: bool) {
    let Some(raid) = state.raids.queue.first().cloned() else {
        return;
    };
    if accept {
        follow(state, raid);
    } else {
        state.raids.answered.push((raid.key(), Instant::now()));
        state.raids.drop_raid(&raid.key());
        show(state);
    }
}

/// Open the prompt for the first raid in the queue, or close it.
fn show(state: &mut State) {
    let Some(app) = state.app.clone() else { return };
    let raids = &mut state.raids;
    if raids.follow_at.is_some() {
        return;
    }
    if let Some(window) = raids.window.take() {
        overlay_window::close(&app, LABEL, &window);
    }
    let Some(raid) = raids.queue.first().cloned() else {
        return;
    };
    raids.follow_at = Some(Instant::now() + Duration::from_secs(raid.seconds()));
    let from = raid.from_channel.clone();
    watching::blocking(
        &app,
        move |app| {
            streaming::raid_overlay_host(&from).or_else(|| {
                let main = host::outer_rect(&app.host_window("main")?)?;
                Some(OverlayRect {
                    x: main.x + 16,
                    y: main.y + 16,
                    ..main
                })
            })
        },
        move |state, host, _| {
            // Answered while the player was being looked up.
            let current = state
                .raids
                .queue
                .first()
                .is_some_and(|first| first.key() == raid.key());
            if let (true, Some(host), Some(app)) = (current, host, state.app.clone()) {
                state.raids.window = Some(open(&app, host));
            }
        },
    );
}

fn open(app: &AppHandle, host: OverlayRect) -> WindowHandle {
    let scale = host::scale_at(host);
    let rect = OverlayRect {
        width: (SIZE.0 * scale) as i32,
        height: (SIZE.1 * scale) as i32,
        ..host
    };
    overlay_window::open(app, LABEL, "Raid", rect, scale, true, crate::ui::raid::view)
}

fn follow(state: &mut State, raid: Raid) {
    let Some(app) = state.app.clone() else { return };
    if state.raids.following.is_some() {
        return;
    }
    state.raids.following = Some(raid.clone());
    log("raid.follow", &raid);
    state.raids.answered.push((raid.key(), Instant::now()));
    state.raids.drop_raid(&raid.key());
    show(state);
    host::spawn(async move {
        let target = target(&raid).await;
        app.ui().update(move |state, _| {
            if state.raids.found(&raid, &state.watching.sessions) {
                watching::replace(state, &raid.from_channel, target);
            }
        });
    });
}

/// The raided stream, or enough of one to open it when Twitch does not list it yet.
async fn target(raid: &Raid) -> Stream {
    let login = raid.to_channel.to_lowercase();
    let live = twitch::channel_stream(login.clone()).await;
    if let Some(stream) = live
        .ok()
        .and_then(|page| page.into_parts().0.into_iter().next())
    {
        return stream;
    }
    Stream {
        user_id: raid.to_user_id.clone(),
        user_name: raid.to_channel.clone(),
        user_login: login,
        ..Stream::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn raid(from: &str, to: &str, kind: &str) -> Raid {
        serde_json::from_value(serde_json::json!({
            "fromChannel": from, "toChannel": to, "toUserId": "1", "kind": kind,
        }))
        .unwrap()
    }

    #[test]
    fn a_raid_is_asked_about_once_and_followed_when_it_leaves() {
        let mut raids = Raids::default();
        assert_eq!(raids.receive(raid("A", "B", "start")), None);
        assert_eq!(raids.receive(raid("a", "b", "start")), None);
        assert_eq!(raids.queue.len(), 1);
        assert!(raids.receive(raid("a", "b", "go")).is_some());
    }

    #[test]
    fn an_answered_raid_stays_quiet() {
        let mut state = State::default();
        state.raids = Raids::sample("a", "b");
        answer(&mut state, false);
        assert!(state.raids.queue.is_empty());
        assert_eq!(state.raids.receive(raid("a", "b", "go")), None);
        assert!(state.raids.queue.is_empty());
    }

    #[test]
    fn the_countdown_restarts_only_for_a_new_first_raid() {
        let mut raids = Raids::sample("a", "b");
        raids.receive(raid("c", "d", "start"));
        raids.drop_raid(&("c".into(), "d".into()));
        assert!(raids.follow_at.is_some());
        raids.receive(raid("c", "d", "start"));
        raids.drop_raid(&("a".into(), "b".into()));
        assert!(raids.follow_at.is_none());
    }

    #[test]
    fn closing_the_raiding_stream_drops_its_raid() {
        let mut raids = Raids::sample("A", "b");
        let mut source = crate::ui::scenes::session("a", "ready");
        raids.follow_sessions(std::slice::from_ref(&source));
        assert_eq!(raids.queue.len(), 1);
        raids.follow_sessions(&[]);
        assert!(raids.queue.is_empty());
        assert!(raids.follow_at.is_none());

        // A stream that ended by itself is still followed.
        let mut raids = Raids::sample("A", "b");
        source.running = false;
        raids.follow_sessions(&[source]);
        raids.follow_sessions(&[]);
        assert_eq!(raids.queue.len(), 1);
    }

    #[test]
    fn a_stop_during_the_lookup_wins_over_the_old_session_list() {
        let mut state = State::default();
        state.watching.sessions = vec![crate::ui::scenes::session("a", "ready")];
        let id = state.watching.sessions[0].id.clone();
        let raid = raid("A", "b", "go");
        let stops: [&dyn Fn(&mut State); 2] =
            [&watching::stop_all, &|s| watching::stop(s, id.clone())];
        for stop in stops {
            state.raids.following = Some(raid.clone());
            stop(&mut state);
            // Still listed until the list is read again.
            assert!(!state.raids.found(&raid, &state.watching.sessions));
        }
        state.raids.following = Some(raid.clone());
        on_stop(&mut state, Some("other"));
        assert!(state.raids.found(&raid, &state.watching.sessions));
    }

    #[test]
    fn a_stop_drops_the_raid_of_a_stream_that_had_ended() {
        let mut state = State::default();
        state.raids = Raids::sample("a", "b");
        state.raids.queue[0].source_ended = true;
        watching::stop_all(&mut state);
        assert!(state.raids.queue.is_empty());
    }

    #[test]
    fn turning_raids_off_stops_the_countdown() {
        let mut state = State::default();
        state.raids = Raids::sample("a", "b");
        state.settings.streaming.follow_raids = false;
        assert!(second(&mut state));
        assert!(state.raids.queue.is_empty());
        assert!(state.raids.follow_at.is_none());
    }

    #[test]
    fn countdown_defaults_depend_on_the_kind() {
        assert_eq!(raid("a", "b", "start").seconds(), 90);
        assert_eq!(raid("a", "b", "go").seconds(), 15);
    }
}
