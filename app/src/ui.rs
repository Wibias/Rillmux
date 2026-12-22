//! The window's views. Sizes come from the former stylesheets (1rem = 16px).

mod about;
mod accounts;
#[cfg(test)]
mod behaviour_tests;
mod browse;
mod channel;
mod components;
mod followed;
pub mod hud;
mod multistream;
mod onboarding;
pub mod polls;
pub mod raid;
#[cfg(debug_assertions)]
pub mod scenes;
mod search;
mod settings;
mod shell;
mod stream;
mod updates;
mod watching;

pub use followed::SEARCH as FOLLOWED_SEARCH;
pub use search::SEARCH as SEARCH_FIELD;
pub use shell::view;
