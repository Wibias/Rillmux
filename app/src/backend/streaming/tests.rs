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
            login: 0,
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
            login: 1,
            ..lookup("a")
        };
        assert!(take_prepared(&state, &other_login).is_none());
        let mut taken = take_prepared(&state, &lookup("a")).expect("it fits");
        assert!(take_prepared(&state, &lookup("a")).is_none());
        assert!(matches!(taken.streamlink.child.try_wait(), Ok(None)));
        taken.discard();

        // Twitch's answer is too old.
        put(prepared("30", Instant::now() - PREPARED_FOR));
        assert!(take_prepared(&state, &lookup("a")).is_none());
        // What nobody clicked goes.
        discard_prepared(&state, |_| true);
        assert!(state.prepared.lock().unwrap().is_none());

        // Streamlink has ended: the channel was offline.
        let mut ended = prepared("1", Instant::now());
        ended.streamlink.child.wait().unwrap();
        put(ended);
        assert!(take_prepared(&state, &lookup("a")).is_none());
    }

    include!("tests/chatterino_and_player.rs");
    include!("tests/status_and_dock.rs");
    include!("tests/overlays_and_hud.rs");
}
