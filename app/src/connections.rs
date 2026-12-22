//! The two extra Twitch sessions (website, bonus claims), the raid
//! connection, and the check for installed tools.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use rune::{SecretInput, Tx};

use crate::channel_points_claim_auth::{
    self as claim_auth, ChannelPointsClaimAuthStatus, TvDeviceCodeResponse, TvDevicePoll,
};
use crate::device_login::DeviceLogin;
use crate::doctor::{self, DoctorReport, Package};
use crate::eventsub::{self, EventSubStatus};
use crate::host::{self, AppHandle};
use crate::state::{Route, State};
use crate::twitch_web_auth::{self as web_auth, TwitchWebAuthStatus};
use crate::watching;

const RECHECK: Duration = Duration::from_secs(30);
/// After this long an install can be started over.
const SLOW: Duration = Duration::from_secs(5 * 60);

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Install {
    Running,
    /// Still running, but it may hang.
    Slow,
    Failed,
}

struct Run {
    started: Instant,
    stop: Arc<AtomicBool>,
}

pub struct Connections {
    pub web: Option<Result<TwitchWebAuthStatus, String>>,
    pub web_busy: bool,
    pub web_error: Option<String>,
    pub token: SecretInput,

    pub claims: Option<Result<ChannelPointsClaimAuthStatus, String>>,
    pub claims_busy: bool,
    pub claims_error: Option<String>,
    pub device: Option<TvDeviceCodeResponse>,
    /// Polling for an abandoned device code stops.
    claims_generation: u64,
    claims_attempt: DeviceLogin,

    pub raids: Option<Result<EventSubStatus, String>>,
    checked_at: Option<Instant>,
    checking: bool,
    /// Counts session changes: a status read before one is out of date.
    changes: u64,

    pub doctor: Option<DoctorReport>,
    pub doctor_busy: bool,
    /// When the check behind `doctor` started. An older one must not replace it.
    doctor_started: Option<Instant>,
    pub installs: HashMap<Package, Install>,
    runs: HashMap<Package, Run>,
}

impl Default for Connections {
    fn default() -> Self {
        Self {
            web: None,
            web_busy: false,
            web_error: None,
            token: SecretInput::empty().single_line(),
            claims: None,
            claims_busy: false,
            claims_error: None,
            device: None,
            claims_generation: 0,
            claims_attempt: DeviceLogin::default(),
            raids: None,
            checked_at: None,
            checking: false,
            changes: 0,
            doctor: None,
            doctor_busy: false,
            doctor_started: None,
            installs: HashMap::new(),
            runs: HashMap::new(),
        }
    }
}

impl Connections {
    fn set_web(&mut self, status: TwitchWebAuthStatus) {
        self.web = Some(Ok(status));
        self.changes += 1;
    }

    fn set_claims(&mut self, status: ChannelPointsClaimAuthStatus) {
        self.claims = Some(Ok(status));
        self.changes += 1;
    }

    fn checked(&mut self, (started, report): Check) {
        if self.doctor_started.is_none_or(|shown| shown <= started) {
            self.doctor_started = Some(started);
            self.doctor = Some(report);
        }
    }

    /// Starts an attempt and ends the one before it. Nothing while one is running
    /// that is not slow yet.
    fn start(&mut self, package: Package, started: Instant) -> Option<Arc<AtomicBool>> {
        if self.installs.get(&package) == Some(&Install::Running) {
            return None;
        }
        self.installs.insert(package, Install::Running);
        let stop = Arc::<AtomicBool>::default();
        let run = Run {
            started,
            stop: stop.clone(),
        };
        if let Some(old) = self.runs.insert(package, run) {
            old.stop.store(true, Ordering::Relaxed);
        }
        Some(stop)
    }

    /// Whether an install has just become slow.
    pub fn mark_slow(&mut self, now: Instant) -> bool {
        let mut changed = false;
        for (package, run) in &self.runs {
            if now.saturating_duration_since(run.started) >= SLOW {
                let shown = self.installs.insert(*package, Install::Slow);
                changed |= shown != Some(Install::Slow);
            }
        }
        changed
    }

    /// The check decides whether an install worked, not winget's exit code.
    fn installed(&mut self, package: Package, stop: &Arc<AtomicBool>, check: Check) {
        self.checked(check);
        let current = |run: &Run| Arc::ptr_eq(&run.stop, stop);
        if !self.runs.get(&package).is_some_and(current) {
            // A newer attempt has replaced this one.
            return;
        }
        self.runs.remove(&package);
        if (self.doctor.as_ref()).is_some_and(|report| report.has(package)) {
            self.installs.remove(&package);
        } else {
            self.installs.insert(package, Install::Failed);
        }
    }

    pub fn web_ready(&self) -> bool {
        matches!(&self.web, Some(Ok(status)) if status.configured && status.playback_ready)
    }

    pub fn claims_ready(&self) -> bool {
        matches!(&self.claims, Some(Ok(status)) if status.configured)
    }

    pub fn unknown(&self) -> bool {
        self.web.is_none() || self.claims.is_none() || self.raids.is_none()
    }
}

/// Read every status again.
pub fn refresh(state: &mut State) {
    let Some(app) = state.app.clone() else { return };
    if std::mem::replace(&mut state.connections.checking, true) {
        return;
    }
    let changes = state.connections.changes;
    watching::blocking(
        &app,
        |_| {
            (
                web_auth::get_status().map_err(|e| e.to_string()),
                claim_auth::get_status().map_err(|e| e.to_string()),
                eventsub::status(),
            )
        },
        move |state, (web, claims, raids), _| {
            let connections = &mut state.connections;
            connections.checking = false;
            if connections.changes != changes {
                refresh(state);
                return;
            }
            connections.checked_at = Some(Instant::now());
            connections.web = Some(web);
            connections.claims = Some(claims);
            connections.raids = Some(raids);
        },
    );
}

/// The refresh button: say "Checking…" until the answer is there.
pub fn refresh_shown(state: &mut State) {
    let connections = &mut state.connections;
    (connections.web, connections.claims, connections.raids) = (None, None, None);
    refresh(state);
}

/// Keep what About and the setup wizard show current.
pub fn ensure(state: &mut State) {
    let shown = state.route == Route::About || !state.settings.gui.onboarding_done;
    if !shown {
        return;
    }
    if state
        .connections
        .checked_at
        .is_none_or(|at| at.elapsed() >= RECHECK)
    {
        refresh(state);
    }
    if state.connections.doctor.is_none() {
        check_tools(state);
    }
}

type Check = (Instant, DoctorReport);

fn check(streamlink: &crate::settings::Streamlink) -> Check {
    let started = Instant::now();
    let custom = Some(streamlink.custom_path.as_str());
    let report = doctor::run_doctor(streamlink.source.as_str(), custom);
    (started, report)
}

pub fn check_tools(state: &mut State) {
    let Some(app) = state.app.clone() else { return };
    if std::mem::replace(&mut state.connections.doctor_busy, true) {
        return;
    }
    let streamlink = state.settings.streamlink.clone();
    watching::blocking(
        &app,
        move |_| check(&streamlink),
        |state, check, _| {
            state.connections.doctor_busy = false;
            state.connections.checked(check);
        },
    );
}

pub fn install(state: &mut State, package: Package) {
    let Some(app) = state.app.clone() else { return };
    let Some(stop) = state.connections.start(package, Instant::now()) else {
        return;
    };
    let streamlink = state.settings.streamlink.clone();
    watching::blocking(
        &app,
        move |_| {
            doctor::install(package, &stop);
            (stop, check(&streamlink))
        },
        move |state, (stop, check), _| state.connections.installed(package, &stop, check),
    );
}

/// The website session drives presence: start or stop it to match.
fn web_changed(state: &mut State) {
    watching::restart_presence(state);
}

pub fn save_token(state: &mut State) {
    let Some(app) = state.app.clone() else { return };
    let connections = &mut state.connections;
    let token = connections
        .token
        .expose_secret(|token| token.trim().to_owned());
    if token.is_empty() || connections.web_busy {
        return;
    }
    connections.web_busy = true;
    connections.web_error = None;
    host::spawn(async move {
        let reply = web_auth::save(&token).await.map_err(|e| e.to_string());
        app.ui().update(move |state, _| {
            state.connections.web_busy = false;
            match reply {
                Ok(status) => {
                    // Kept after a failure, so a typo can be corrected.
                    state.connections.token = SecretInput::empty().single_line();
                    state.connections.set_web(status);
                    state.open_panel = None;
                    web_changed(state);
                }
                Err(error) => state.connections.web_error = Some(error),
            }
        });
    });
}

pub fn clear_token(state: &mut State) {
    let Some(app) = state.app.clone() else { return };
    if std::mem::replace(&mut state.connections.web_busy, true) {
        return;
    }
    state.connections.web_error = None;
    let presence = state.presence.clone();
    watching::blocking(
        &app,
        move |_| {
            // Both use the session that is about to go.
            crate::channel_points_realtime::clear();
            if let Some(presence) = presence {
                crate::viewer_presence::cancel_all(&presence);
            }
            web_auth::clear().map_err(|e| e.to_string())
        },
        |state, reply, _| {
            state.connections.web_busy = false;
            match reply {
                Ok(status) => {
                    state.connections.set_web(status);
                    state.open_panel = None;
                    web_changed(state);
                }
                Err(error) => state.connections.web_error = Some(error),
            }
        },
    );
}

/// Apply a reply unless the login was cancelled. Returns whether it was applied.
async fn apply_claims(
    app: &AppHandle,
    generation: u64,
    f: impl FnOnce(&mut State, &mut Tx) + Send + 'static,
) -> bool {
    let (sender, receiver) = tokio::sync::oneshot::channel();
    app.ui().update_if(move |state, tx| {
        let current = state.connections.claims_generation == generation;
        if current {
            f(state, tx);
        }
        let _ = sender.send(current);
        current
    });
    receiver.await.unwrap_or(false)
}

/// Device login for the session that claims the +50 bonuses.
pub fn connect_claims(state: &mut State) {
    let Some(app) = state.app.clone() else { return };
    let connections = &mut state.connections;
    if connections.claims_busy {
        return;
    }
    connections.claims_generation += 1;
    connections.claims_busy = true;
    connections.claims_error = None;
    let generation = connections.claims_generation;
    let attempt = DeviceLogin::default();
    connections.claims_attempt = attempt.clone();
    let fail = |state: &mut State, error: String| {
        state.connections.device = None;
        state.connections.claims_busy = false;
        state.connections.claims_error = Some(error);
    };
    host::spawn(async move {
        let device = match claim_auth::start_device_flow().await {
            Ok(device) => device,
            Err(error) => {
                let error = error.to_string();
                apply_claims(&app, generation, move |state, _| fail(state, error)).await;
                return;
            }
        };
        let code = device.device_code.clone();
        let mut interval = Duration::from_secs(device.interval.max(1));
        let opened = apply_claims(&app, generation, move |state, tx| {
            if let Err(error) = tx.open_url(&device.verification_uri) {
                state.connections.claims_error = Some(error.to_string());
            }
            state.connections.device = Some(device);
        })
        .await;
        if !opened {
            return;
        }
        loop {
            tokio::time::sleep(interval).await;
            // Cancelling the login ends the loop here.
            if !apply_claims(&app, generation, |_, _| {}).await {
                return;
            }
            match claim_auth::poll_device_token(&code, &attempt).await {
                Ok(TvDevicePoll::Pending) => {}
                Ok(TvDevicePoll::SlowDown) => {
                    interval = (interval + Duration::from_secs(5)).min(RECHECK);
                }
                Ok(TvDevicePoll::Done { status }) => {
                    apply_claims(&app, generation, move |state, _| {
                        state.connections.set_claims(status);
                        state.connections.device = None;
                        state.connections.claims_busy = false;
                        state.open_panel = None;
                    })
                    .await;
                    return;
                }
                Err(error) => {
                    let error = error.to_string();
                    apply_claims(&app, generation, move |state, _| fail(state, error)).await;
                    return;
                }
            }
        }
    });
}

pub fn cancel_claims(state: &mut State) {
    let connections = &mut state.connections;
    if !connections.claims_attempt.cancel() {
        // Too late: the reply is about to show the session.
        return;
    }
    connections.claims_generation += 1;
    connections.claims_busy = false;
    connections.device = None;
}

pub fn clear_claims(state: &mut State) {
    let Some(app) = state.app.clone() else { return };
    if std::mem::replace(&mut state.connections.claims_busy, true) {
        return;
    }
    state.connections.claims_error = None;
    watching::blocking(
        &app,
        |_| claim_auth::clear().map_err(|e| e.to_string()),
        |state, reply, _| {
            state.connections.claims_busy = false;
            match reply {
                Ok(status) => {
                    state.connections.set_claims(status);
                    state.open_panel = None;
                }
                Err(error) => state.connections.claims_error = Some(error),
            }
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::doctor::ToolStatus;

    fn report(mpv: bool) -> DoctorReport {
        let tool = |found| ToolStatus {
            found,
            path: None,
            version: None,
            source: None,
        };
        DoctorReport {
            streamlink: tool(true),
            mpv: tool(mpv),
            chatterino: tool(false),
            min_streamlink_version: String::new(),
            winget: true,
        }
    }

    fn state(connections: &Connections, package: Package) -> Option<Install> {
        connections.installs.get(&package).copied()
    }

    #[test]
    fn an_install_only_worked_when_the_tool_is_there() {
        let mut connections = Connections::default();
        let start = Instant::now();
        let first = connections.start(Package::Mpv, start).unwrap();
        connections.start(Package::Chatterino7, start).unwrap();

        connections.installed(Package::Mpv, &first, (start, report(false)));
        assert!(state(&connections, Package::Mpv) == Some(Install::Failed));
        assert!(state(&connections, Package::Chatterino7) == Some(Install::Running));

        let later = start + Duration::from_secs(1);
        let second = connections.start(Package::Mpv, later).unwrap();
        connections.installed(Package::Mpv, &second, (later, report(true)));
        assert!(state(&connections, Package::Mpv).is_none());
        // A check from before the install that only reports now.
        connections.checked((start, report(false)));
        assert!(connections.doctor.is_some_and(|report| report.mpv.found));
    }

    #[test]
    fn a_slow_install_can_be_started_over() {
        let mut connections = Connections::default();
        let start = Instant::now();
        let first = connections.start(Package::Mpv, start).unwrap();
        assert!(!connections.mark_slow(start + SLOW - Duration::from_secs(1)));
        assert!(connections.start(Package::Mpv, start).is_none());

        let later = start + SLOW;
        assert!(connections.mark_slow(later));
        assert!(!connections.mark_slow(later));
        assert!(state(&connections, Package::Mpv) == Some(Install::Slow));
        assert!(!first.load(Ordering::Relaxed));

        let second = connections.start(Package::Mpv, later).unwrap();
        assert!(first.load(Ordering::Relaxed) && !second.load(Ordering::Relaxed));
        connections.installed(Package::Mpv, &first, (later, report(false)));
        assert!(state(&connections, Package::Mpv) == Some(Install::Running));
        connections.installed(Package::Mpv, &second, (later, report(false)));
        assert!(state(&connections, Package::Mpv) == Some(Install::Failed));
    }
}
