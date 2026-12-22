//! Channel Points balances of the open streams, shared by the HUD, the poll
//! window, and the status line.

use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use crate::channel_points::{self, ChannelPointsError, ChannelPointsSnapshot};
use crate::diagnostics::{self, DebugCategory};
use crate::host;
use crate::state::State;
use crate::viewer_presence::{self, ViewerPresenceStatus};
use crate::{format, hud, polls};

const REFRESH: Duration = Duration::from_secs(15);
/// Polls are pushed; this is for when the push connection is down.
const POLL_REFRESH: Duration = Duration::from_secs(10);
/// How long the "+50" stays on the chip.
const FLASH: Duration = Duration::from_secs(2);

#[derive(Default)]
pub struct Points {
    pub known: HashMap<String, ChannelPointsSnapshot>,
    errors: HashMap<String, String>,
    asked: HashMap<String, Instant>,
    pending: HashSet<String>,
    claimed: HashMap<String, Instant>,
    pub presence: Option<ViewerPresenceStatus>,
}

impl Points {
    /// A bonus was just claimed.
    pub fn flashes(&self, login: &str) -> bool {
        self.claimed.contains_key(login)
    }

    pub fn receive(&mut self, login: &str, snapshot: ChannelPointsSnapshot) {
        if snapshot.bonus_claimed {
            self.claimed.insert(login.to_owned(), Instant::now());
        }
        // The balance is fine then, but claiming the bonus was not.
        match &snapshot.claim_error {
            Some(error) => self.errors.insert(login.to_owned(), error.clone()),
            None => self.errors.remove(login),
        };
        self.known.insert(login.to_owned(), snapshot);
    }
}

pub fn enabled(state: &State) -> bool {
    state.settings.streaming.channel_points && state.connections.web_ready()
}

/// Once a second: refresh what is due. Returns whether anything shown changed.
pub fn second(state: &mut State) -> bool {
    let running = if enabled(state) {
        state.watching.running()
    } else {
        Vec::new()
    };
    let points = &mut state.points;
    let before = (points.known.len(), points.claimed.len());
    points.known.retain(|login, _| running.contains(login));
    points.errors.retain(|login, _| running.contains(login));
    points.asked.retain(|login, _| running.contains(login));
    points.claimed.retain(|_, at| at.elapsed() < FLASH);
    let changed = before != (points.known.len(), points.claimed.len());
    let polled = polls::channel(state);
    for login in running {
        let with_poll = polled.as_ref() == Some(&login);
        let every = if with_poll { POLL_REFRESH } else { REFRESH };
        let asked = state.points.asked.get(&login);
        if asked.is_none_or(|at| at.elapsed() >= every) {
            refresh(state, login, with_poll);
        }
    }
    changed
}

fn refresh(state: &mut State, login: String, with_poll: bool) {
    let Some(app) = state.app.clone() else { return };
    if !state.points.pending.insert(login.clone()) {
        return;
    }
    state.points.asked.insert(login.clone(), Instant::now());
    host::spawn(async move {
        let before = channel_points::cached_snapshot(&login).map(|known| known.balance);
        let reply = channel_points::refresh(&login, with_poll).await;
        log_refresh(&login, before, &reply);
        app.ui().update(move |state, _| {
            state.points.pending.remove(&login);
            match reply {
                Ok(snapshot) => {
                    if with_poll {
                        polls::receive(state, &login, &snapshot);
                    }
                    state.points.receive(&login, snapshot);
                    // The balance decides how wide the chip is.
                    hud::layout(state, &login);
                }
                Err(error) => {
                    state.points.errors.insert(login, error.to_string());
                }
            }
        });
    });
}

/// For the debug log: the balance, the bonus, and the catalog Twitch sent.
fn log_refresh(
    login: &str,
    before: Option<u64>,
    reply: &Result<ChannelPointsSnapshot, ChannelPointsError>,
) {
    let snapshot = match reply {
        Ok(snapshot) => snapshot,
        Err(error) => {
            let detail = format!("channel={login} error={error}");
            diagnostics::log_event(DebugCategory::PointsCredit, "context.failed", &detail);
            return;
        }
    };
    let balance = snapshot.balance;
    diagnostics::log_event(
        DebugCategory::PointsCredit,
        "balance.snapshot",
        &format!("channel={login} balance={balance} previous={before:?}"),
    );
    if snapshot.bonus_available || snapshot.bonus_claimed || snapshot.claim_error.is_some() {
        diagnostics::log_event(
            DebugCategory::PointsClaim,
            "claim.result",
            &format!(
                "channel={login} available={} claimed={} http_status={:?} error={:?}",
                snapshot.bonus_available,
                snapshot.bonus_claimed,
                snapshot.claim_http_status,
                snapshot.claim_error
            ),
        );
    }
    let count = snapshot.rewards.len();
    let detail = format!("channel={login} count={count}");
    diagnostics::log_event(DebugCategory::Rewards, "reward.catalog", &detail);
}

/// Twitch pushed something: the backend already keeps the newest values.
pub fn on_push(state: &mut State) {
    if !enabled(state) {
        return;
    }
    let polled = polls::channel(state);
    for login in state.watching.running() {
        let Some(snapshot) = channel_points::cached_snapshot(&login) else {
            continue;
        };
        if polled.as_ref() == Some(&login) {
            polls::receive(state, &login, &snapshot);
        }
        state.points.receive(&login, snapshot);
        hud::layout(state, &login);
    }
}

pub fn read_presence(state: &mut State) {
    if let Some(presence) = &state.presence {
        state.points.presence = viewer_presence::get_status(presence).ok();
    }
}

/// The line under the connections, and whether it reports a problem.
pub fn describe(state: &State) -> Option<(String, bool)> {
    if !state.settings.streaming.channel_points {
        return None;
    }
    let points = &state.points;
    let Some(presence) = &points.presence else {
        return Some(("Diagnostics unavailable.".into(), false));
    };
    let mut parts = Vec::new();
    let mut failed = !points.errors.is_empty();
    if !presence.enabled {
        parts.push("Channel Points presence is disabled.".to_owned());
    } else if presence.workers.is_empty() {
        parts.push("Waiting for a ready Streamlink session.".to_owned());
    }
    for worker in presence.workers.iter().filter(|_| presence.enabled) {
        let login = &worker.channel_login;
        let http = worker
            .last_http_status
            .map_or(String::new(), |code| format!(" HTTP {code}"));
        parts.push(match (&worker.last_error, worker.last_stage.as_str()) {
            (Some(error), stage) => {
                failed = true;
                format!("{login}: {stage}{http} — {error}")
            }
            (None, "telemetry-accepted") if worker.last_success_unix_ms.is_some() => {
                format!("{login}: telemetry accepted{http}")
            }
            (None, stage) => format!("{login}: {stage}{http}"),
        });
    }
    let sorted = |mut lines: Vec<String>| {
        lines.sort();
        lines
    };
    let balance = |(login, snapshot): (&String, &ChannelPointsSnapshot)| {
        format!("{login}: {} points", format::thousands(snapshot.balance))
    };
    parts.extend(sorted(points.known.iter().map(balance).collect()));
    let error = |(login, error): (&String, &String)| format!("{login}: {error}");
    parts.extend(sorted(points.errors.iter().map(error).collect()));
    Some((parts.join(" | "), failed))
}

/// Spend points on a reward, then show the new balance.
pub fn redeem(state: &mut State, login: &str, reward: String, text: Option<String>) {
    let Some(app) = state.app.clone() else { return };
    let login = login.to_owned();
    host::spawn(async move {
        let reply = channel_points::redeem_reward(&login, &reward, text).await;
        let (id, ok) = (diagnostics::redact_id(&reward), reply.is_ok());
        let detail = format!("channel={login} reward_id={id} ok={ok}");
        diagnostics::log_event(DebugCategory::Rewards, "reward.redeem", &detail);
        app.ui().update(move |state, _| {
            let error = match reply {
                Ok(snapshot) => {
                    state.points.receive(&login, snapshot);
                    None
                }
                Err(error) => Some(error.to_string()),
            };
            hud::redeemed(state, &login, error);
        });
    });
}
