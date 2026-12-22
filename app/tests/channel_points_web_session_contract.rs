#[path = "support/sources.rs"]
mod sources;

#[test]
fn channel_points_uses_website_session_for_watch_and_context() {
    let presence = sources::VIEWER_PRESENCE;
    let realtime = sources::CHANNEL_POINTS_REALTIME;
    let points = sources::CHANNEL_POINTS;

    assert!(presence.contains("twitch_web_auth::load_session"));
    assert!(presence.contains("twitch_web_auth::WEB_CLIENT_ID"));
    assert!(presence.contains("twitch_web_auth::client_session_id"));
    assert!(presence.contains("format!(\"OAuth {token}\")"));
    assert!(!presence.contains("channel_points_claim_auth::"));

    assert!(realtime.contains("twitch_web_auth::load_session"));
    assert!(!realtime.contains("channel_points_claim_auth::"));

    // Balance/context polling remains Website-authenticated.
    assert!(points.contains("twitch_web_auth::load_session"));
    assert!(points.contains("twitch_web_auth::WEB_CLIENT_ID"));
    assert!(points.contains("twitch_web_auth::client_session_id"));

    // Only the protected +50 claim uses the isolated TV identity.
    assert!(points.contains("channel_points_claim_auth::load_session"));
    assert!(points.contains("channel_points_claim_auth::TV_CLIENT_ID"));
    assert!(!points.contains("Client-Integrity"));
}
