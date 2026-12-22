#[path = "support/sources.rs"]
mod sources;

#[test]
fn release_configuration_is_compiled_into_the_native_binary() {
    let auth = include_str!("../src/backend/auth/mod.rs");
    let desktop = include_str!("../src/desktop.rs");

    assert!(auth.contains("option_env!(\"TWITCH_CLIENT_ID\")"));
    assert!(desktop.contains("option_env!(\"SENTRY_DSN\")"));
}

#[test]
fn quitting_cleans_up_owned_streaming_processes() {
    let app = sources::APP;
    let start = app.find("fn stop_backend").expect("shutdown function");
    let body = &app[start..start + app[start..].find("\n}").expect("function end")];

    assert!(body.contains("streaming::stop_all"));
    assert!(body.contains("streaming::close_owned_chatterino"));
    assert!(body.contains("dock::clear_session"));
}
