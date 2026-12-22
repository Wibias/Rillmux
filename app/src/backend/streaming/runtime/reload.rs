// Enter in mpv reloads the stream: mpv drops the connection and opens it anew.
//
// Streamlink ends with its connection, so that nothing is left behind once the
// player or Rillmux is gone. A reload therefore gets a new Streamlink.

/// How long the player may wait for its new Streamlink.
const RELOAD_GRACE: Duration = Duration::from_secs(30);

/// Whether Enter opens the stream again; without the loop mpv just stops.
fn reloads_on_enter(player_args: &[String]) -> bool {
    player_args
        .iter()
        .filter_map(|arg| arg.strip_prefix("--loop-playlist"))
        .next_back()
        .is_some_and(|value| !matches!(value, "=no" | "=1"))
}

/// Streamlink says this only when the player left, not when the stream ended.
fn player_left(line: &str) -> bool {
    line.contains("HTTP connection closed")
}

impl FastPlayerCtx {
    fn reloaded_on(&self, port: u16) -> Self {
        Self {
            pipe: self.pipe.clone(),
            port,
            player_path: self.player_path.clone(),
            fallback_argv: self.fallback_argv.clone(),
            lookup: self.lookup.clone(),
            reload: true,
            // The file is watched until the player is gone, across reloads.
            rewind_disk_bytes: None,
            volume: self.volume,
            fired: Arc::default(),
            goodbye: Arc::default(),
            osd: Mutex::default(),
            no_close: self.no_close,
        }
    }
}

/// Gives the player of a session a new Streamlink. `None` if the user closed
/// the player or Streamlink does not start.
fn reload_stream(
    state: &SharedStreaming,
    id: &str,
    channel: &str,
    fx: &FastPlayerCtx,
) -> Option<(
    FastPlayerCtx,
    std::process::ChildStdout,
    std::process::ChildStderr,
)> {
    // The old Streamlink ends meanwhile, which must not end the session.
    state.inner.lock().ok()?.get_mut(id)?.offline_until = Some(Instant::now() + RELOAD_GRACE);
    if player_is_closing(state, id) {
        return None;
    }
    // Else mpv keeps trying the old address. A player that does not answer
    // cannot be given a new one either.
    mpv_ipc_command(&fx.pipe, &["stop"], Duration::from_millis(800)).ok()?;
    let message = format!("Reloading {channel}…");
    let _ = mpv_ipc_command(
        &fx.pipe,
        &["show-text", &message, "30000"],
        Duration::from_millis(800),
    );
    let port = free_loopback_port().ok()?;
    let mut streamlink = fx.lookup.launch(state, serve_on(port)).ok()?;
    // Without a first connection it would wait forever after a crash.
    end_with_app(&streamlink.job, true);
    let output = streamlink.child.stdout.take();
    let errors = streamlink.child.stderr.take();
    let swapped = state.inner.lock().ok().is_some_and(|mut map| {
        let Some(session) = map.get_mut(id) else {
            return false;
        };
        std::mem::swap(&mut session.child, &mut streamlink.child);
        std::mem::swap(&mut session.job, &mut streamlink.job);
        std::mem::swap(
            &mut session._streamlink_auth_config,
            &mut streamlink.auth_config,
        );
        session.offline_until = None;
        true
    });
    // The old one, or the new one if the stream was stopped meanwhile.
    streamlink.stop();
    swapped.then_some((fx.reloaded_on(port), output?, errors?))
}

/// Ends a reload. A Streamlink that the player did not take would wait forever.
fn settle_reload(state: &StreamingState, id: &str, attached: bool) {
    let Ok(mut map) = state.inner.lock() else {
        return;
    };
    let Some(session) = map.get_mut(id) else {
        return;
    };
    if attached {
        end_with_app(&session.job, false);
    } else {
        let _ = session.child.kill();
    }
}

/// Lets a session end whose player stays open; others say goodbye first.
fn reload_failed(state: &StreamingState, id: &str, fx: &FastPlayerCtx) {
    if fx.no_close {
        if let Ok(mut map) = state.inner.lock() {
            if let Some(session) = map.get_mut(id) {
                session.offline_until = None;
            }
        }
    }
    fx.goodbye.store(false, Ordering::SeqCst);
}
