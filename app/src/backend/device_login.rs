//! Settles whether a device login was cancelled or its credentials were stored.
//! Twitch may accept the code while the user presses Cancel.

use std::sync::{Arc, Mutex, MutexGuard};

#[derive(Clone, Copy, Default, PartialEq)]
enum Phase {
    #[default]
    Open,
    Cancelled,
    Stored,
}

/// One login attempt, shared by the interface and the task that polls Twitch.
#[derive(Clone, Default)]
pub struct DeviceLogin(Arc<Mutex<Phase>>);

impl DeviceLogin {
    fn phase(&self) -> MutexGuard<'_, Phase> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Returns `false` if the credentials are already stored.
    pub fn cancel(&self) -> bool {
        let mut phase = self.phase();
        if *phase == Phase::Open {
            *phase = Phase::Cancelled;
        }
        *phase == Phase::Cancelled
    }

    pub fn is_stored(&self) -> bool {
        *self.phase() == Phase::Stored
    }

    /// Run `save` unless the login was cancelled. Returns whether it ran.
    pub fn store<E>(&self, save: impl FnOnce() -> Result<(), E>) -> Result<bool, E> {
        // Held while saving, so a cancel waits and then learns the outcome.
        let mut phase = self.phase();
        if *phase == Phase::Cancelled {
            return Ok(false);
        }
        save()?;
        *phase = Phase::Stored;
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cancelled_login_stores_nothing() {
        let login = DeviceLogin::default();
        assert!(login.clone().cancel());
        let stored = login.store(|| -> Result<(), ()> { panic!("saved after a cancel") });
        assert_eq!(stored, Ok(false));
        assert!(!login.is_stored());
    }

    #[test]
    fn a_stored_login_cannot_be_cancelled() {
        let login = DeviceLogin::default();
        assert_eq!(login.store(|| Err("locked")), Err("locked"));
        assert_eq!(login.store(|| Ok::<(), ()>(())), Ok(true));
        assert!(!login.cancel());
        assert!(login.is_stored());
    }
}
