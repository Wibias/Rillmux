#[path = "support/sources.rs"]
mod sources;

fn function_body<'a>(source: &'a str, signature: &str, next_signature: &str) -> &'a str {
    let start = source.find(signature).expect("function signature");
    let rest = &source[start..];
    let end = rest.find(next_signature).unwrap_or(rest.len());
    &rest[..end]
}

#[test]
fn device_login_transport_failures_use_recovering_http_mapping() {
    let source = include_str!("../src/backend/auth/mod.rs");

    let start = function_body(
        source,
        "pub async fn start_device_flow()",
        "pub enum DevicePoll",
    );
    assert!(start.contains(".map_err(map_http)?;"));

    let poll = function_body(
        source,
        "pub async fn poll_device_token(device_code: &str)",
        "async fn refresh_if_needed",
    );
    assert!(poll.contains(".map_err(map_http)?;"));
}

#[test]
fn other_shared_http_entry_points_recover_transport_failures() {
    let helix = include_str!("../src/backend/helix.rs");
    assert!(helix.contains(".map_err(reset_on_transport)?;"));

    let website_auth = sources::TWITCH_WEB_AUTH;
    let validate = function_body(
        website_auth,
        "async fn validate_token(token: &str)",
        "pub async fn save(raw_token: &str)",
    );
    assert!(validate.contains(".map_err(reset_on_transport)?;"));

    let claim_auth = include_str!("../src/backend/channel_points_claim_auth.rs");
    assert_eq!(
        claim_auth.matches(".map_err(reset_on_transport)?;").count(),
        3
    );

    let eventsub = sources::EVENTSUB;
    let supervisor = function_body(
        eventsub,
        "async fn run_supervisor(app: AppHandle)",
        "async fn connect_eventsub",
    );
    assert!(supervisor.contains("crate::http::reset_shared_client();"));
}

#[test]
fn session_restore_sends_the_token_client_id_to_helix() {
    let source = include_str!("../src/backend/auth/mod.rs");
    let body = function_body(
        source,
        "async fn session_from_tokens(mut tokens: StoredTokens)",
        "pub async fn get_session()",
    );
    assert!(
        body.contains(".header(\"Client-Id\", &validate.client_id)"),
        "Helix /users must use the client id from oauth2/validate, not the app identity"
    );
}

#[test]
fn helix_and_eventsub_use_token_bound_credentials() {
    let helix = include_str!("../src/backend/helix.rs");
    assert!(helix.contains("credentials_for_api"));

    let eventsub = sources::EVENTSUB;
    let session = function_body(
        eventsub,
        "async fn run_session(app: AppHandle, initial_logins: HashSet<String>)",
        "fn subscription_auth_rejected",
    );
    assert!(session.contains("credentials_for_api"));
}
