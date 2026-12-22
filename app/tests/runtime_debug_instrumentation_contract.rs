#[path = "support/sources.rs"]
mod sources;

#[test]
fn stream_and_window_lifecycle_is_instrumented() {
    let app = sources::APP;
    for event in [
        "stream.start",
        "stream.stop",
        "chatterino.change",
        "debug_chatterino_windows",
        "DebugCategory::Windows, \"layout\"",
    ] {
        assert!(app.contains(event), "missing event {event}");
    }

    let hwnd = include_str!("../src/backend/streaming/debug_observability.rs");
    for marker in [
        "chatterino.hwnd",
        "IsWindow",
        "GetWindowRect",
        "GetLastError",
        "InternalGetWindowText",
        "IsWindowVisible",
        "IsIconic",
        "split_match=",
        "selected=",
    ] {
        assert!(hwnd.contains(marker), "missing HWND evidence {marker}");
    }
}

#[test]
fn channel_points_credit_claim_and_rewards_are_instrumented() {
    let app = sources::APP;
    for event in [
        "presence.sync",
        "balance.snapshot",
        "claim.result",
        "reward.catalog",
        "reward.redeem",
    ] {
        assert!(app.contains(event), "missing event {event}");
    }

    let realtime = sources::CHANNEL_POINTS_REALTIME;
    for event in [
        "hermes.connect.attempt",
        "hermes.auth.ack",
        "hermes.subscription.ack",
        "hermes.ready",
        "hermes.not_ready",
        "hermes.reconnect",
    ] {
        assert!(realtime.contains(event), "missing Hermes event {event}");
    }
}

#[test]
fn polls_predictions_and_raids_are_instrumented() {
    let app = sources::APP;
    for event in ["poll.vote", "prediction.vote"] {
        assert!(app.contains(event), "missing event {event}");
    }

    let realtime = sources::CHANNEL_POINTS_REALTIME;
    for event in [
        "poll.subscription.request",
        "poll.subscription.ack",
        "poll.subscription.fallback",
        "poll.pubsub",
    ] {
        assert!(
            realtime.contains(event),
            "missing poll runtime event {event}"
        );
    }

    let eventsub = sources::EVENTSUB;
    for event in [
        "eventsub.welcome",
        "eventsub.subscription.created",
        "eventsub.reconnect.complete",
        "raid.received.native",
    ] {
        assert!(eventsub.contains(event), "missing EventSub event {event}");
    }
}
