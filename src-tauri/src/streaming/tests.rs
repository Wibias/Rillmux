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

    include!("tests/chatterino_and_player.rs");
    include!("tests/status_and_dock.rs");
    include!("tests/overlays_and_hud.rs");
}
