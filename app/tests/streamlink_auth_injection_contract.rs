#[path = "support/sources.rs"]
mod sources;

#[test]
fn website_token_is_passed_via_ephemeral_config_not_process_command_line() {
    let auth = sources::TWITCH_WEB_AUTH;
    let streaming = sources::STREAMING_RUNTIME;

    assert!(auth.contains("streamlink_auth_config"));
    assert!(auth.contains("twitch-api-header=Authorization=OAuth"));
    assert!(!auth.contains("--twitch-api-header=Authorization=OAuth"));
    assert!(!auth.contains("fn streamlink_auth_arg"));
    assert!(streaming.contains("--config"));
    assert!(streaming.contains("streamlink_auth_config"));

    let auth_start = auth
        .find("pub(crate) fn streamlink_auth_config()")
        .expect("streamlink auth config function");
    let auth_end = auth[auth_start..]
        .find("pub(crate) fn load_session")
        .map(|offset| auth_start + offset)
        .expect("load_session after auth config");
    let auth_block = &auth[auth_start..auth_end];
    let cleanup = auth_block
        .find("remove_streamlink_auth()")
        .expect("legacy managed auth cleanup");
    let token_load = auth_block.find("load_token()").expect("token load");
    assert!(cleanup < token_load);

    // Without its login file Streamlink does not start, and the player closes.
    let failure = streaming
        .split_once("|| lookup.launch(state, output)")
        .and_then(|(_, after)| after.split_once("return Err(error);"))
        .expect("streamlink launch error handling")
        .0;
    assert!(failure.contains("close_fast_player(&mut fast_player, false);"));
}
