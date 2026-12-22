#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn streamlink_quality_handles_missing_frame_rates() {
        let q = streamlink_selector("1080p60");
        for available in [["1080p50", "720p"], ["1080p", "720p"]] {
            assert_eq!(
                q.split(',').find(|s| available.contains(s)),
                Some(available[0])
            );
        }
        assert!(q.starts_with("1080p60,"));
        for exact in ["audio_only", "worst", "best", "720p60,480p"] {
            assert_eq!(streamlink_selector(exact), exact);
        }
    }

    #[cfg(windows)]
    #[test]
    fn a_prepared_stream_is_used_once_and_only_as_asked_for() {
        let lookup = |channel: &str| Lookup {
            program: "ping".into(),
            options: Vec::new(),
            target: [channel.into(), "best".into()],
            login: crate::twitch_web_auth::login_changes(),
        };
        let prepared = |seconds: &str, since: Instant| {
            let mut ping = Command::new("ping");
            let child = ping
                .args(["-n", seconds, "127.0.0.1"])
                .stdout(Stdio::null())
                .spawn()
                .unwrap();
            let job = assign_job(&child);
            let limit = |end| process_job::end_with_app(job.as_ref().unwrap(), end);
            assert!(limit(true) && limit(false));
            Prepared {
                lookup: lookup("a"),
                port: 1,
                since,
                streamlink: Streamlink {
                    child,
                    job,
                    auth_config: None,
                },
            }
        };
        let state = StreamingState::new();
        let put = |known| *state.prepared.lock().unwrap() = Some(known);

        put(prepared("30", Instant::now()));
        assert!(take_prepared(&state, &lookup("b")).is_none());
        let other_login = Lookup {
            login: u64::MAX,
            ..lookup("a")
        };
        assert!(take_prepared(&state, &other_login).is_none());
        let mut taken = take_prepared(&state, &lookup("a")).expect("it fits");
        assert!(take_prepared(&state, &lookup("a")).is_none());
        assert!(matches!(taken.streamlink.child.try_wait(), Ok(None)));
        taken.streamlink.stop();

        put(prepared("30", Instant::now() - PREPARED_FOR));
        assert!(take_prepared(&state, &lookup("a")).is_none());
        discard_prepared(&state, |_| true);
        assert!(state.prepared.lock().unwrap().is_none());

        let mut ended = prepared("1", Instant::now());
        ended.streamlink.child.wait().unwrap();
        put(ended);
        assert!(take_prepared(&state, &lookup("a")).is_none());
    }

    #[test]
    fn an_older_setting_does_not_load_streamlink_again() {
        let state = Arc::new(StreamingState::new());
        let (on, off) = (state.next_ahead_revision(), state.next_ahead_revision());
        keep_warm(&state, off, None);
        keep_warm(&state, on, Some("C:/nowhere/bin/streamlinkw.exe".into()));
        let slot = state.warm.lock().unwrap();
        assert!(slot.wanted.is_none() && !slot.starting);
    }

    #[cfg(windows)]
    #[test]
    fn a_warm_streamlink_takes_its_arguments_later() {
        let state = Arc::new(StreamingState::new());
        let settled = || {
            let until = Instant::now() + Duration::from_secs(20);
            while state.warm.lock().unwrap().starting {
                assert!(Instant::now() < until, "still loading");
                thread::sleep(Duration::from_millis(10));
            }
        };
        let keep_warm = |program| keep_warm(&state, state.next_ahead_revision(), program);
        keep_warm(Some("C:/nowhere/bin/streamlinkw.exe".into()));
        settled();
        assert!(state.warm.lock().unwrap().wanted.is_none(), "given up");

        // Only release builds and developers have the bundled one.
        let Some(program) = bundled_streamlink() else {
            return;
        };
        // An installed one is found as `\\?\C:\...`.
        let program = program.canonicalize().unwrap();
        keep_warm(Some(program.clone()));
        settled();
        let args = ["--version".to_owned()];
        assert!(run_warm(&state, Path::new("other"), &args).is_none());
        let mut streamlink = run_warm(&state, &program, &args).expect("loaded");
        let mut said = String::new();
        let stdout = streamlink.child.stdout.as_mut().unwrap();
        stdout.read_to_string(&mut said).unwrap();
        assert!(said.starts_with("streamlink "), "{said}");
        settled();
        assert!(state.warm.lock().unwrap().ready.is_some(), "the next one");
        keep_warm(None);
        assert!(state.warm.lock().unwrap().ready.is_none());
    }

    include!("tests/chatterino_and_player.rs");
    include!("tests/status_and_dock.rs");
    include!("tests/overlays_and_hud.rs");
}
