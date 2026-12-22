//! Polls and predictions of the channel whose chat is in front.
//! Port of `pollOverlay`; the cards are in `ui/polls.rs`.

use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use rune::{TextEdit, WindowHandle};

use crate::channel_points::{
    self, ChannelPointsPoll, ChannelPointsPrediction, ChannelPointsSnapshot,
};
use crate::diagnostics::{self, DebugCategory};
use crate::host::{self, HostExt};
use crate::settings::ChatProvider;
use crate::state::{Route, State};
use crate::streaming::{self, OverlayRect};
use crate::{format, geometry, overlay_window, points, watching};

const LABEL: &str = "poll-overlay";
/// A locked prediction stays up this long.
const LOCKED: Duration = Duration::from_secs(5);
pub const MIN_STAKE: u64 = 10;
const MAX_STAKE: u64 = 250_000;

struct Prediction {
    event: String,
    outcome: String,
    points: u64,
}

#[derive(Default)]
pub struct Polls {
    pub channel: String,
    poll: Option<ChannelPointsPoll>,
    prediction: Option<ChannelPointsPrediction>,
    /// By poll, the time left that Twitch last sent and when, for the countdown.
    received: HashMap<String, (Option<u64>, Instant)>,
    /// Closed by the user or over; not shown again.
    dismissed: HashSet<String>,
    /// Kept because Twitch reports a placed prediction late.
    placed: Option<Prediction>,
    locked: Option<(String, Instant)>,
    pub stake: TextEdit,
    pub busy: bool,
    pub error: Option<String>,
    window: Option<WindowHandle>,
    looking: bool,
    /// The embedded chat inside the main window.
    pub chat_area: Option<[f32; 4]>,
}

impl Polls {
    pub fn poll(&self) -> Option<&ChannelPointsPoll> {
        let poll = self.poll.as_ref()?;
        let on = poll.status == "ACTIVE" && self.poll_seconds() != Some(0);
        (on && !self.dismissed.contains(&poll.id)).then_some(poll)
    }

    pub fn poll_seconds(&self) -> Option<u64> {
        let (left, at) = self.received.get(&self.poll.as_ref()?.id)?;
        Some((*left)?.saturating_sub(at.elapsed().as_secs()))
    }

    pub fn prediction(&self) -> Option<&ChannelPointsPrediction> {
        let prediction = self.prediction.as_ref()?;
        let on = matches!(prediction.status.as_str(), "ACTIVE" | "LOCKED");
        (on && !self.dismissed.contains(&prediction.id)).then_some(prediction)
    }

    pub fn shown(&self) -> bool {
        self.poll().is_some() || self.prediction().is_some()
    }

    fn receive(&mut self, snapshot: &ChannelPointsSnapshot) {
        if let Some(poll) = &snapshot.poll {
            let left = poll.remaining_seconds;
            // The backend repeats what Twitch last pushed, also after a visit to
            // another channel; the countdown goes on.
            if self.received.get(&poll.id).map(|(known, _)| *known) != Some(left) {
                self.received
                    .insert(poll.id.clone(), (left, Instant::now()));
            }
        }
        self.poll.clone_from(&snapshot.poll);
        self.prediction.clone_from(&snapshot.prediction);
        if let (Some(prediction), Some(placed)) = (&mut self.prediction, &self.placed) {
            let known = prediction.predicted_outcome_id.as_ref();
            if prediction.id == placed.event && known.is_none_or(|id| *id == placed.outcome) {
                prediction.predicted_outcome_id = Some(placed.outcome.clone());
                prediction.predicted_points.get_or_insert(placed.points);
            }
        }
    }

    #[cfg(debug_assertions)]
    pub fn sample(
        channel: &str,
        poll: Option<ChannelPointsPoll>,
        prediction: Option<ChannelPointsPrediction>,
    ) -> Self {
        let received = poll.iter().map(|poll: &ChannelPointsPoll| {
            (poll.id.clone(), (poll.remaining_seconds, Instant::now()))
        });
        Self {
            received: received.collect(),
            channel: channel.into(),
            poll,
            prediction,
            stake: TextEdit::new("100"),
            ..Self::default()
        }
    }
}

/// The channel whose polls are shown.
pub fn channel(state: &State) -> Option<String> {
    if !state.settings.streaming.channel_points_polls || !points::enabled(state) {
        return None;
    }
    let running = state.watching.running();
    let preferred = state
        .watching
        .active_chat
        .as_ref()
        .filter(|chat| running.contains(chat));
    preferred.cloned().or_else(|| running.into_iter().next())
}

pub fn receive(state: &mut State, login: &str, snapshot: &ChannelPointsSnapshot) {
    if state.polls.channel == login {
        state.polls.receive(snapshot);
        place_window(state);
    }
}

/// Seconds left to predict; zero once locked.
pub fn prediction_seconds(prediction: &ChannelPointsPrediction, now_ms: i64) -> Option<u64> {
    if prediction.status == "LOCKED" {
        return Some(0);
    }
    let created = format::parse_utc(prediction.created_at.as_deref()?)?;
    let end = created + prediction.window_seconds? as i64 * 1000;
    Some(((end - now_ms) / 1000).max(0) as u64)
}

/// The amount to bet: what was typed, within what Twitch and the balance allow.
pub fn stake(state: &State) -> u64 {
    let known = state.points.known.get(&state.polls.channel);
    let most = known
        .map_or(MIN_STAKE, |points| points.balance.min(MAX_STAKE))
        .max(MIN_STAKE);
    let typed = state.polls.stake.text.trim().parse().unwrap_or(MIN_STAKE);
    typed.clamp(MIN_STAKE, most)
}

/// Once a second: countdowns, the end of a locked prediction, and the window.
pub fn second(state: &mut State) -> bool {
    let current = channel(state).unwrap_or_default();
    let polls = &mut state.polls;
    let was_shown = polls.shown();
    if polls.channel != current {
        polls.channel = current;
        polls.poll = None;
        polls.prediction = None;
        polls.error = None;
    }
    let locked = polls
        .prediction()
        .filter(|p| p.status == "LOCKED")
        .map(|p| p.id.clone());
    match (locked, &polls.locked) {
        (Some(id), Some((known, at))) if id == *known => {
            if at.elapsed() >= LOCKED {
                polls.dismissed.insert(id);
            }
        }
        (Some(id), _) => polls.locked = Some((id, Instant::now())),
        (None, _) => polls.locked = None,
    }
    place_window(state);
    was_shown || state.polls.shown()
}

/// Keep the window over the chat while there is something to vote on.
fn place_window(state: &mut State) {
    let Some(app) = state.app.clone() else { return };
    if !state.polls.shown() {
        if let Some(window) = state.polls.window.take() {
            overlay_window::close(&app, LABEL, &window);
        }
        return;
    }
    if std::mem::replace(&mut state.polls.looking, true) {
        return;
    }
    let embedded = embedded_chat(state);
    watching::blocking(
        &app,
        move |_| embedded.or_else(streaming::poll_overlay_chat_host),
        |state, host, _| {
            state.polls.looking = false;
            let Some(app) = state.app.clone() else { return };
            let open = state
                .polls
                .window
                .take()
                .filter(|window| !window.is_closed());
            let Some(host) = host.filter(|_| state.polls.shown()) else {
                if let Some(window) = open {
                    overlay_window::close(&app, LABEL, &window);
                }
                return;
            };
            let scale = host::scale_at(host);
            let rect = geometry::poll(host, scale);
            state.polls.window = Some(match open {
                Some(window) => {
                    if let Some(host_window) = app.host_window(LABEL) {
                        let at = host::outer_rect(&host_window);
                        if at.is_none_or(|at| streaming::overlay_rect_drifted(at, rect, 4)) {
                            streaming::fit_overlay_webview(&host_window, rect.width, rect.height);
                            host::set_position(&host_window, rect.x, rect.y);
                        }
                    }
                    window
                }
                None => {
                    let view = crate::ui::polls::window;
                    overlay_window::open(&app, LABEL, "Poll", rect, scale, true, view)
                }
            });
            streaming::raise_poll_overlay_window();
        },
    );
}

pub fn embedded_shown(state: &State) -> bool {
    state.route == Route::Watching
        && state.settings.chat.provider == ChatProvider::Embedded
        && watching::embedded_chat(state).is_some()
}

/// The embedded chat on screen. It is a native view above anything the main
/// window draws, so a poll has to float over it as well.
fn embedded_chat(state: &State) -> Option<OverlayRect> {
    let [x, y, width, height] = state.polls.chat_area.filter(|_| embedded_shown(state))?;
    let main = state.app.as_ref()?.host_window("main")?;
    let (inner, scale) = (host::inner_rect(&main)?, host::scale_factor(&main) as f32);
    let px = |logical: f32| (logical * scale).round() as i32;
    Some(OverlayRect {
        x: inner.x + px(x),
        y: inner.y + px(y),
        width: px(width),
        height: px(height),
    })
}

pub fn dismiss(state: &mut State) {
    let polls = &mut state.polls;
    let poll = polls.poll().map(|poll| poll.id.clone());
    let prediction = polls.prediction().map(|prediction| prediction.id.clone());
    polls.dismissed.extend(poll.into_iter().chain(prediction));
    polls.error = None;
    place_window(state);
}

pub fn vote(state: &mut State, choice: String) {
    let Some(app) = state.app.clone() else { return };
    let polls = &mut state.polls;
    let Some(poll) = polls.poll().filter(|poll| poll.voted_choice_id.is_none()) else {
        return;
    };
    let (login, id, cost) = (polls.channel.clone(), poll.id.clone(), poll.cost);
    if std::mem::replace(&mut polls.busy, true) {
        return;
    }
    polls.error = None;
    host::spawn(async move {
        let reply = channel_points::vote_poll(&login, &id, &choice, cost).await;
        let (id, ok) = (diagnostics::redact_id(&id), reply.is_ok());
        let detail = format!("channel={login} poll_id={id} cost={cost} ok={ok}");
        diagnostics::log_event(DebugCategory::Polls, "poll.vote", &detail);
        app.ui().update(move |state, _| {
            finished(state, &login, reply.map_err(|error| error.to_string()));
        });
    });
}

pub fn predict(state: &mut State, outcome: String) {
    let points = stake(state);
    let Some(app) = state.app.clone() else { return };
    let polls = &mut state.polls;
    let open = polls.prediction().filter(|prediction| {
        prediction.predicted_outcome_id.is_none()
            && prediction.status == "ACTIVE"
            && prediction_seconds(prediction, format::now_ms()) != Some(0)
    });
    let Some(prediction) = open else { return };
    let (login, event) = (polls.channel.clone(), prediction.id.clone());
    if std::mem::replace(&mut polls.busy, true) {
        return;
    }
    polls.error = None;
    host::spawn(async move {
        let reply = channel_points::vote_prediction(&login, &event, &outcome, points).await;
        let (id, ok) = (diagnostics::redact_id(&event), reply.is_ok());
        let detail = format!("channel={login} event_id={id} points={points} ok={ok}");
        diagnostics::log_event(DebugCategory::Polls, "prediction.vote", &detail);
        app.ui().update(move |state, _| {
            let mut reply = reply.map_err(|error| error.to_string());
            match &mut reply {
                Ok(snapshot) => {
                    // Twitch's answer may leave the prediction out.
                    if snapshot.prediction.is_none() {
                        let current = state.polls.prediction.clone();
                        snapshot.prediction = current.filter(|current| current.id == event);
                    }
                    state.polls.placed = Some(Prediction {
                        event,
                        outcome,
                        points,
                    });
                }
                Err(error) if is_closed(error) => {
                    state.polls.dismissed.insert(event);
                }
                Err(_) => {}
            }
            finished(state, &login, reply);
        });
    });
}

/// Betting ended between drawing the card and the click.
fn is_closed(error: &str) -> bool {
    let error = error.to_lowercase();
    [
        "no longer accepting",
        "predictionevent",
        "makepredictionpayload",
    ]
    .iter()
    .any(|sign| error.contains(sign))
}

fn finished(state: &mut State, login: &str, reply: Result<ChannelPointsSnapshot, String>) {
    state.polls.busy = false;
    match reply {
        Ok(snapshot) => {
            receive(state, login, &snapshot);
            state.points.receive(login, snapshot);
        }
        // Not over the polls of a channel shown since.
        Err(error) if state.polls.channel == login => state.polls.error = Some(error),
        Err(_) => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::scenes;

    #[test]
    fn a_late_error_is_not_shown_on_another_channel() {
        let mut state = State::default();
        state.polls = Polls::sample("b", None, None);
        state.polls.busy = true;
        finished(&mut state, "a", Err("no".into()));
        assert!(!state.polls.busy);
        assert_eq!(state.polls.error, None);
        finished(&mut state, "b", Err("no".into()));
        assert_eq!(state.polls.error.as_deref(), Some("no"));
    }

    #[test]
    fn a_placed_prediction_survives_a_late_snapshot() {
        let mut polls = Polls {
            placed: Some(Prediction {
                event: "e".into(),
                outcome: "yes".into(),
                points: 50,
            }),
            ..Polls::default()
        };
        let mut snapshot = scenes::snapshot("a", 1000, Vec::new());
        snapshot.prediction = Some(scenes::prediction("e", "ACTIVE"));
        polls.receive(&snapshot);
        let prediction = polls.prediction().unwrap();
        assert_eq!(prediction.predicted_outcome_id.as_deref(), Some("yes"));
        assert_eq!(prediction.predicted_points, Some(50));
        // Another prediction is not touched.
        snapshot.prediction = Some(scenes::prediction("other", "ACTIVE"));
        polls.receive(&snapshot);
        assert_eq!(polls.prediction().unwrap().predicted_outcome_id, None);
    }

    #[test]
    fn a_repeated_poll_does_not_restart_its_countdown() {
        let mut snapshot = scenes::snapshot("a", 1000, Vec::new());
        let mut poll = scenes::poll();
        poll.remaining_seconds = Some(30);
        let id = poll.id.clone();
        snapshot.poll = Some(poll);
        let mut polls = Polls::default();
        polls.receive(&snapshot);
        let earlier = polls.received[&id];
        polls.receive(&snapshot);
        assert_eq!(polls.received[&id], earlier);
        // Nor does a visit to another channel, which clears the poll.
        polls.poll = None;
        polls.receive(&snapshot);
        assert_eq!(polls.received[&id], earlier);
        // Twitch sent a new time.
        snapshot.poll.as_mut().unwrap().remaining_seconds = Some(25);
        polls.receive(&snapshot);
        assert_eq!(polls.received[&id].0, Some(25));
    }

    #[test]
    fn a_resolved_or_dismissed_prediction_is_not_shown() {
        let mut polls = Polls::sample("a", None, Some(scenes::prediction("e", "RESOLVED")));
        assert!(!polls.shown());
        polls.prediction = Some(scenes::prediction("e", "LOCKED"));
        assert!(polls.shown());
        polls.dismissed.insert("e".into());
        assert!(!polls.shown());
    }

    #[test]
    fn the_prediction_countdown_starts_when_it_was_created() {
        let prediction = scenes::prediction("e", "ACTIVE");
        let created = format::parse_utc(prediction.created_at.as_deref().unwrap()).unwrap();
        assert_eq!(prediction_seconds(&prediction, created + 30_500), Some(89));
        assert_eq!(prediction_seconds(&prediction, created + 500_000), Some(0));
    }

    #[test]
    fn the_stake_stays_within_the_balance() {
        let mut state = State::default();
        state.polls = Polls::sample("a", None, None);
        state
            .points
            .receive("a", scenes::snapshot("a", 60, Vec::new()));
        assert_eq!(stake(&state), 60);
        state.polls.stake = TextEdit::new("3");
        assert_eq!(stake(&state), 10);
        state.polls.stake = TextEdit::new("x");
        assert_eq!(stake(&state), 10);
    }

    #[test]
    fn closed_predictions_are_recognised() {
        assert!(is_closed("This event is no longer accepting predictions"));
        assert!(!is_closed("network unavailable"));
    }
}
