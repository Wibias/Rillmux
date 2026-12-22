//! The two extra Twitch sessions (website, bonus claims), the raid
//! connection, and the check for installed tools.

use std::time::{Duration, Instant};

use rune::{SecretInput, Tx};

use crate::channel_points_claim_auth::{
    self as claim_auth, ChannelPointsClaimAuthStatus, TvDeviceCodeResponse, TvDevicePoll,
};
use crate::device_login::DeviceLogin;
use crate::doctor::{self, DoctorReport};
use crate::eventsub::{self, EventSubStatus};
use crate::host::{self, AppHandle};
use crate::state::{Route, State};
use crate::twitch_web_auth::{self as web_auth, TwitchWebAuthStatus};
use crate::watching;

const RECHECK: Duration = Duration::from_secs(30);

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

pub fn check_tools(state: &mut State) {
    let Some(app) = state.app.clone() else { return };
    if std::mem::replace(&mut state.connections.doctor_busy, true) {
        return;
    }
    let streamlink = state.settings.streamlink.clone();
    watching::blocking(
        &app,
        move |_| doctor::run_doctor(streamlink.source.as_str(), Some(&streamlink.custom_path)),
        |state, report, _| {
            state.connections.doctor_busy = false;
            state.connections.doctor = Some(report);
        },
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
