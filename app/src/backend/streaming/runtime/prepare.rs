// Streamlink started ahead of the click, while the pointer rests on a stream.
//
// With `--player-external-http` Streamlink asks Twitch for the stream, opens
// its local server, and then waits without downloading anything. A click only
// has to point mpv at that server.

/// Twitch's answer goes stale, so a later start asks again.
const PREPARED_FOR: Duration = Duration::from_secs(60);

#[derive(Clone, Debug, PartialEq)]
struct Lookup {
    program: PathBuf,
    options: Vec<String>,
    target: [String; 2],
    login: u64,
}

struct Streamlink {
    child: Child,
    job: JobSlot,
    auth_config: Option<crate::twitch_web_auth::StreamlinkAuthConfig>,
}

struct Prepared {
    lookup: Lookup,
    port: u16,
    since: Instant,
    streamlink: Streamlink,
}

impl Lookup {
    fn new(req: &LaunchRequest) -> Result<Self, StreamError> {
        let source = req.streamlink_source.as_deref().unwrap_or("bundled");
        let (program, _) = resolve_streamlink(source, req.streamlink_custom_path.as_deref())?;
        Ok(Self {
            program,
            options: streamlink_options(req),
            target: [
                format!("twitch.tv/{}", stream_channel(req)?),
                streamlink_selector(&stream_quality(req)?),
            ],
            login: crate::twitch_web_auth::login_changes(),
        })
    }

    fn launch(
        &self,
        state: &SharedStreaming,
        output: Vec<String>,
    ) -> Result<Streamlink, StreamError> {
        let auth_config = crate::twitch_web_auth::streamlink_auth_config()
            .map_err(|error| StreamError::Message(error.to_string()))?;
        let mut args = Vec::new();
        if let Some(config) = &auth_config {
            args.push("--config".to_owned());
            args.push(config.path().to_string_lossy().into_owned());
        }
        args.extend_from_slice(&self.options);
        args.extend(output);
        args.extend_from_slice(&self.target);
        let warm = run_warm(state, &self.program, &args);
        crate::diagnostics::log_event(
            crate::diagnostics::DebugCategory::Windows,
            "streamlink.launch",
            &format!("warm={}", warm.is_some()),
        );
        if let Some(streamlink) = warm {
            return Ok(Streamlink {
                auth_config,
                ..streamlink
            });
        }
        let mut command = Command::new(&self.program);
        command.args(args).stdin(Stdio::null());
        Streamlink::spawn(command, auth_config)
    }
}

impl Streamlink {
    fn spawn(
        mut command: Command,
        auth_config: Option<crate::twitch_web_auth::StreamlinkAuthConfig>,
    ) -> Result<Self, StreamError> {
        command.stdout(Stdio::piped()).stderr(Stdio::piped());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            command.creation_flags(CREATE_NO_WINDOW);
        }
        let child = command.spawn()?;
        // The player Streamlink may spawn joins the job, so stopping can kill
        // the whole tree.
        let job = assign_job(&child);
        Ok(Self {
            child,
            job,
            auth_config,
        })
    }

    fn stop(mut self) {
        terminate_job(&mut self.job);
        let _ = self.child.kill();
        wait_child_timeout(&mut self.child, Duration::from_secs(2));
    }
}

impl Prepared {
    /// Streamlink ends by itself if the channel is offline.
    fn fits(&mut self, lookup: &Lookup) -> bool {
        self.lookup == *lookup
            && self.lookup.login == crate::twitch_web_auth::login_changes()
            && self.since.elapsed() < PREPARED_FOR
            && matches!(self.streamlink.child.try_wait(), Ok(None))
    }
}

/// Serve the stream on loopback only; mpv attaches once the URL is printed.
fn serve_on(port: u16) -> Vec<String> {
    [
        "--player-external-http",
        "--player-external-http-interface",
        "127.0.0.1",
        "--player-external-http-port",
        &port.to_string(),
        // Exit when the stream ends so the player can be cleaned up.
        "--player-external-http-continuous",
        "no",
    ]
    .map(str::to_owned)
    .into()
}

fn starts_fast(req: &LaunchRequest) -> bool {
    cfg!(windows)
        && req.player_id.as_deref().unwrap_or("mpv") == "mpv"
        && req.player_input.as_deref().unwrap_or("default") == "default"
}

pub fn prepare_stream(
    state: &SharedStreaming,
    revision: u64,
    req: &LaunchRequest,
) -> Result<(), StreamError> {
    // The web browser option opens a browser, which only a click may do.
    if !starts_fast(req) || req.webbrowser.unwrap_or(false) {
        return Ok(());
    }
    let lookup = Lookup::new(req)?;
    // Held while Streamlink starts, so a click meanwhile finds it.
    let mut slot = state.prepared.lock().unwrap_or_else(|e| e.into_inner());
    if revision != state.ahead_revision() {
        return Ok(());
    }
    if slot.as_mut().is_some_and(|known| known.fits(&lookup)) {
        return Ok(());
    }
    if let Some(old) = slot.take() {
        old.streamlink.stop();
    }
    let port = free_loopback_port()?;
    crate::diagnostics::log_event(
        crate::diagnostics::DebugCategory::Windows,
        "streamlink.prepare",
        &format!("channel={}", req.channel),
    );
    let streamlink = lookup.launch(state, serve_on(port))?;
    // Nobody would stop it after a crash.
    end_with_app(&streamlink.job, true);
    let since = Instant::now();
    *slot = Some(Prepared {
        lookup,
        port,
        since,
        streamlink,
    });
    drop(slot);
    let state = state.clone();
    crate::host::spawn(async move {
        tokio::time::sleep(PREPARED_FOR).await;
        discard_prepared(&state, |known| known.since == since);
    });
    Ok(())
}

fn take_prepared(state: &StreamingState, lookup: &Lookup) -> Option<Prepared> {
    let mut slot = state.prepared.lock().unwrap_or_else(|e| e.into_inner());
    let taken = slot.take_if(|known| known.fits(lookup))?;
    end_with_app(&taken.streamlink.job, false);
    Some(taken)
}

fn discard_prepared(state: &StreamingState, which: impl Fn(&Prepared) -> bool) {
    let mut slot = state.prepared.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(old) = slot.take_if(|known| which(known)) {
        old.streamlink.stop();
    }
}
