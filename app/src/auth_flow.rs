//! Twitch account login. Port of `src/lib/auth/{store,sessionRestore}.ts`.

use std::time::Duration;

use rune::Tx;

use crate::auth::{self, AuthSession, DeviceCodeResponse, DevicePoll};
use crate::device_login::DeviceLogin;
use crate::host::{self, AppHandle};
use crate::state::State;

const TRANSIENT: [&str; 11] = [
    crate::http::NETWORK_UNAVAILABLE,
    "error sending request",
    "connection reset",
    "connection refused",
    "dns error",
    "failed to lookup address",
    "no such host",
    "network unreachable",
    "timed out",
    "timeout",
    "will retry later",
];

/// A connection problem that will pass, rather than a rejected login.
pub fn is_transient(error: &str) -> bool {
    let error = error.to_lowercase();
    let rejected = ["401", "unauthorized", "session expired"];
    !rejected.iter().any(|text| error.contains(text))
        && TRANSIENT.iter().any(|text| error.contains(text))
}

fn retry_delay(attempt: usize) -> Duration {
    const SECONDS: [u64; 4] = [2, 4, 8, 15];
    Duration::from_secs(SECONDS[attempt.min(SECONDS.len() - 1)])
}

pub struct Auth {
    pub session: Option<AuthSession>,
    pub loading: bool,
    pub device: Option<DeviceCodeResponse>,
    pub error: Option<String>,
    /// Replies to an abandoned restore or login are dropped.
    generation: u64,
    attempt: DeviceLogin,
}

impl Default for Auth {
    fn default() -> Self {
        Self {
            session: None,
            loading: true,
            device: None,
            error: None,
            generation: 0,
            attempt: DeviceLogin::default(),
        }
    }
}

impl Auth {
    pub fn logged_in(&self) -> bool {
        self.session.as_ref().is_some_and(|s| s.logged_in)
    }

    pub fn user_id(&self) -> Option<&str> {
        let session = self.session.as_ref().filter(|s| s.logged_in)?;
        session.user_id.as_deref()
    }

    pub fn is_offline(&self) -> bool {
        self.error.as_deref().is_some_and(is_transient)
    }

    #[cfg(test)]
    fn offers_login(&self) -> bool {
        !self.logged_in() && self.device.is_none() && !self.is_offline()
    }

    fn next_generation(&mut self) -> u64 {
        self.generation += 1;
        self.generation
    }
}

/// Apply a reply unless something newer has replaced its request. Returns
/// whether it was applied.
async fn apply(
    app: &AppHandle,
    generation: u64,
    f: impl FnOnce(&mut State, &mut Tx) + Send + 'static,
) -> bool {
    let (sender, receiver) = tokio::sync::oneshot::channel();
    app.ui().update_if(move |state, tx| {
        let current = state.auth.generation == generation;
        if current {
            f(state, tx);
        }
        let _ = sender.send(current);
        current
    });
    receiver.await.unwrap_or(false)
}

/// Restore the saved login, retrying for as long as the network is away.
pub fn restore(state: &mut State) {
    let Some(app) = state.app.clone() else { return };
    let generation = state.auth.next_generation();
    state.auth.loading = true;
    state.auth.error = None;
    host::spawn(async move {
        for attempt in 0.. {
            let reply = auth::get_session().await.map_err(|e| e.to_string());
            let retry = reply.as_ref().is_err_and(|error| is_transient(error));
            let current = apply(&app, generation, move |state, _| {
                state.auth.loading = false;
                match reply {
                    Ok(session) => {
                        state.auth.error = None;
                        state.auth.session = Some(session);
                        state.ensure();
                    }
                    Err(error) => state.auth.error = Some(error),
                }
            })
            .await;
            if !current || !retry {
                return;
            }
            tokio::time::sleep(retry_delay(attempt)).await;
        }
    });
}

/// Device login: open Twitch's page and poll until the code is entered there.
pub fn login(state: &mut State) {
    let Some(app) = state.app.clone() else { return };
    let generation = state.auth.next_generation();
    state.auth.loading = true;
    state.auth.device = None;
    state.auth.error = None;
    let attempt = DeviceLogin::default();
    state.auth.attempt = attempt.clone();
    host::spawn(async move {
        let mut failures = 0;
        let device = loop {
            let error = match auth::start_device_flow().await {
                Ok(device) => break device,
                Err(error) => error.to_string(),
            };
            let retry = is_transient(&error);
            if !fail(&app, generation, error).await || !retry {
                return;
            }
            tokio::time::sleep(retry_delay(failures)).await;
            failures += 1;
        };
        let code = device.device_code.clone();
        let mut interval = Duration::from_secs(device.interval.max(1));
        let opened = apply(&app, generation, move |state, tx| {
            let opened = tx.open_url(&device.verification_uri);
            state.auth.error = opened.err().map(|error| error.to_string());
            state.auth.loading = false;
            state.auth.device = Some(device);
        })
        .await;
        if !opened {
            return;
        }
        loop {
            tokio::time::sleep(interval).await;
            // Cancelling the login ends the loop here.
            if !apply(&app, generation, |_, _| {}).await {
                return;
            }
            match auth::poll_device_token(&code, &attempt).await {
                Ok(DevicePoll::Done { session }) => {
                    apply(&app, generation, move |state, _| {
                        state.auth.device = None;
                        state.auth.error = None;
                        state.auth.session = Some(session);
                        state.ensure();
                    })
                    .await;
                    return;
                }
                // RFC 8628: back off by 5 s each time Twitch says so.
                Ok(DevicePoll::SlowDown) => {
                    interval = (interval + Duration::from_secs(5)).min(Duration::from_secs(30));
                }
                Ok(DevicePoll::Pending) => {}
                Err(error) => {
                    let error = error.to_string();
                    if !is_transient(&error) {
                        fail(&app, generation, error).await;
                        return;
                    }
                    if attempt.is_stored() {
                        // Logged in; only reading the account failed.
                        apply(&app, generation, |state, _| {
                            state.auth.device = None;
                            restore(state);
                        })
                        .await;
                        return;
                    }
                }
            }
        }
    });
}

async fn fail(app: &AppHandle, generation: u64, error: String) -> bool {
    apply(app, generation, move |state, _| {
        state.auth.loading = false;
        state.auth.device = None;
        state.auth.error = Some(error);
    })
    .await
}

pub fn cancel_login(state: &mut State) {
    if !state.auth.attempt.cancel() {
        // Too late: the reply is about to show the account.
        return;
    }
    state.auth.next_generation();
    state.auth.device = None;
    state.auth.loading = false;
}

pub fn logout(state: &mut State) {
    let Some(app) = state.app.clone() else { return };
    let generation = state.auth.next_generation();
    state.auth.attempt.cancel();
    state.auth.loading = true;
    let presence = state.presence.clone();
    host::spawn(async move {
        // Both use the account that is about to be signed out.
        crate::channel_points_realtime::clear();
        if let Some(presence) = presence {
            crate::viewer_presence::cancel_all(&presence);
        }
        let reply = auth::logout().await.map_err(|e| e.to_string());
        apply(&app, generation, move |state, _| {
            state.auth.loading = false;
            state.auth.device = None;
            match reply {
                Ok(()) => {
                    state.auth.error = None;
                    state.auth.session = None;
                    state.forget_account();
                }
                Err(error) => state.auth.error = Some(error),
            }
        })
        .await;
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_connection_problems_are_retried() {
        assert!(is_transient("network_unavailable"));
        assert!(is_transient("error sending request for url"));
        assert!(!is_transient("401 Unauthorized: timed out"));
        assert!(!is_transient("session expired"));
        assert!(!is_transient("invalid client"));
    }

    #[test]
    fn login_is_not_offered_while_offline_or_in_progress() {
        let mut auth = Auth::default();
        assert!(auth.offers_login());
        auth.error = Some("network_unavailable".into());
        assert!(!auth.offers_login());
    }
}
