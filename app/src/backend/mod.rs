//! Everything behind the interface: Twitch, streams, chat, and native windows.

pub(crate) mod auth;
pub(crate) mod branding;
pub(crate) mod channel_points;
pub(crate) mod channel_points_claim_auth;
pub(crate) mod channel_points_realtime;
pub(crate) mod device_login;
pub(crate) mod diagnostics;
pub(crate) mod dock;
pub(crate) mod doctor;
pub(crate) mod eventsub;
pub(crate) mod helix;
pub(crate) mod http;
pub(crate) mod overlay;
pub(crate) mod streaming;
pub(crate) mod twitch_gql_operations;
pub(crate) mod twitch_web_auth;
pub(crate) mod viewer_presence;
