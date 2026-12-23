//! The app beyond its window: tray icon, notifications, `stg://` links, and
//! crash reports.

use std::collections::HashSet;

use rune::{CloseResponse, Tray, TrayEvent, TrayIcon, TrayItem, TraySpec, Tx};
use rune_notify::{Identity, Notification};

use crate::host::{self, AppHandle};
use crate::i18n::{t as tr, tf};
use crate::settings::Settings;
use crate::state::{Route, State};
use crate::twitch;
use crate::{diagnostics, watching, APP_ID};

pub const SCHEME: &str = "stg";
const MAX_NOTIFICATIONS: usize = 3;
static ICON: &[u8] = include_bytes!("../assets/32x32.png");

/// Not in a debug build, which may run beside the release and its icon.
pub fn add_tray(state: &mut State) {
    if cfg!(debug_assertions) || state.tray.is_some() {
        return;
    }
    let Some(app) = state.app.clone() else { return };
    let tray = TrayIcon::from_png(ICON).and_then(|icon| {
        let spec = TraySpec::new("main-tray", tr("common:appName"), icon)
            .tooltip(tr("common:appName"))
            .menu(vec![
                TrayItem::action("show", tr("common:appNameShort")),
                TrayItem::Separator,
                TrayItem::action("quit", tr("common:quit")),
            ]);
        Tray::new(spec, move |event| match event {
            TrayEvent::Activate { .. } => show(&app),
            TrayEvent::Menu(id) if id == "show" => show(&app),
            TrayEvent::Menu(id) if id == "quit" => app.ui().quit(),
            _ => {}
        })
    });
    match tray {
        Ok(tray) => state.tray = Some(tray),
        Err(error) => diagnostics::log_line(&format!("[tray] {error}")),
    }
}

fn show(app: &AppHandle) {
    app.ui().show();
    app.ui().focus();
}

/// Closing hides the window while a tray icon can bring it back. Otherwise it
/// quits, even with overlay windows still open.
pub fn on_close(state: &mut State, tx: &mut Tx) -> CloseResponse {
    match &state.app {
        Some(app) if state.settings.gui.close_to_tray && state.tray.is_some() => {
            state.images.clear();
            app.ui().hide();
        }
        _ => tx.quit(),
    }
    CloseResponse::Defer
}

/// Who was live at the last look, for whom.
#[derive(Default)]
pub struct Live {
    user: String,
    known: Option<HashSet<String>>,
}

impl Live {
    /// The logins that came online since. The first list only sets the scene.
    fn arrivals(&mut self, user: &str, live: Vec<String>) -> Vec<String> {
        if self.user != user {
            *self = Self {
                user: user.to_owned(),
                known: None,
            };
        }
        let now: HashSet<_> = live.iter().cloned().collect();
        match self.known.replace(now) {
            Some(before) => live
                .into_iter()
                .filter(|login| !before.contains(login))
                .collect(),
            None => Vec::new(),
        }
    }
}

/// Which arrivals to announce. They come in the order of the Followed list,
/// most viewers first, and many can go live within one refresh.
fn choose(mut arrivals: Vec<String>, settings: &Settings) -> Vec<String> {
    let muted = &settings.notifications.muted_followed;
    arrivals.retain(|login| !muted.contains(login));
    // A stable sort: within both groups the most watched stay ahead.
    let pinned = &settings.gui.pinned_followed;
    arrivals.sort_by_key(|login| !pinned.contains(login));
    arrivals.truncate(MAX_NOTIFICATIONS);
    arrivals
}

/// Once a second: announce followed channels that went live.
pub fn notify_live(state: &mut State) {
    let on = state.settings.notifications.followed_online;
    let user = state.auth.user_id().filter(|_| on).map(str::to_owned);
    let Some(user) = user else {
        state.live = Live::default();
        return;
    };
    let feed = &state.followed;
    // Half a list would announce the other half later.
    if !feed.loaded || feed.fetching || feed.partial || feed.error.is_some() || !feed.is_for(&user)
    {
        return;
    }
    let live = feed.items.iter().map(twitch::Stream::login).collect();
    let arrivals = state.live.arrivals(&user, live);
    let notes: Vec<_> = choose(arrivals, &state.settings)
        .iter()
        .filter_map(|login| {
            state
                .followed
                .items
                .iter()
                .find(|stream| stream.login() == *login)
        })
        .map(|stream| {
            let title = stream.title.trim();
            let body = if title.is_empty() {
                tr("routes:notifyLiveBody")
            } else {
                title
            };
            let name = tf("routes:notifyLiveTitle", &[("channel", &stream.user_name)]);
            Notification::new(format!("live-{}", stream.login()), name)
                .body(body)
                .info("login", stream.login())
        })
        .collect();
    if !notes.is_empty() {
        // Windows answers slowly the first time.
        host::runtime().spawn_blocking(move || {
            for note in &notes {
                rune_notify::post(note);
            }
        });
    }
}

/// Call before any window opens.
pub fn register_notifications() {
    if let Err(error) = rune_notify::register(&Identity::new(APP_ID, "Rillmux")) {
        diagnostics::log_line(&format!("[notify] {error}"));
    }
}

/// A click on a notification opens the channel.
pub fn listen_for_clicks(app: &AppHandle) {
    let app = app.clone();
    rune_notify::on_click(move |click| {
        show(&app);
        if let Some(login) = click.get("login").map(str::to_owned) {
            app.ui()
                .update(move |state, _| state.go(Route::Channel(login)));
        }
    });
}

/// The login in `stg://watch/<login>` or `stg://channel/<login>`.
fn linked_login(link: &str) -> Option<String> {
    let link = url::Url::parse(link).ok()?;
    let plain = link.username().is_empty() && link.password().is_none() && link.port().is_none();
    if link.scheme() != SCHEME || !plain {
        return None;
    }
    let host = link.host_str().unwrap_or_default();
    let path = link.path().split('/').filter(|part| !part.is_empty());
    let parts: Vec<_> = Some(host)
        .filter(|host| !host.is_empty())
        .into_iter()
        .chain(path)
        .collect();
    let [action, login] = parts[..] else {
        return None;
    };
    let login = login.to_lowercase();
    let known = action.eq_ignore_ascii_case("watch") || action.eq_ignore_ascii_case("channel");
    let valid = login.len() <= 25
        && login
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_');
    (known && valid).then_some(login)
}

/// Any web page can open such a link, so it starts a stream only if allowed.
pub fn on_open_url(state: &mut State, link: &str, _: &mut Tx) {
    let Some(login) = linked_login(link) else {
        return;
    };
    let Some(app) = state.app.clone() else { return };
    show(&app);
    state.go(Route::Channel(login.clone()));
    if !state.settings.gui.deep_link_auto_watch {
        return;
    }
    host::spawn(async move {
        let Ok(page) = twitch::channel_stream(login).await else {
            return;
        };
        let Some(stream) = page.into_parts().0.into_iter().next() else {
            return;
        };
        app.ui().update(move |state, _| {
            watching::watch(state, stream);
            state.go(Route::Watching);
        });
    });
}

/// Run Streamlink once, so that Windows has it cached for the first stream.
pub fn warm_streamlink() {
    use std::os::windows::process::CommandExt;
    use std::process::{Command, Stdio};
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    host::runtime().spawn_blocking(|| {
        if let Some(path) = crate::doctor::find_streamlink_path() {
            let _ = Command::new(path)
                .arg("--version")
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .creation_flags(CREATE_NO_WINDOW)
                .status();
        }
    });
}

/// Crash reports, only while the user allows them and the build has an address.
pub fn crash_reports(enabled: bool) -> Option<sentry::ClientInitGuard> {
    let dsn = option_env!("SENTRY_DSN")
        .map(str::trim)
        .filter(|dsn| !dsn.is_empty() && enabled)?;
    let mut options = sentry::apply_defaults(sentry::ClientOptions::default());
    options.dsn = Some(dsn.parse().ok()?);
    options.release = Some(env!("CARGO_PKG_VERSION").into());
    options.send_default_pii = false;
    Some(sentry::init(options))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_name_a_channel_and_nothing_else() {
        assert_eq!(
            linked_login("stg://watch/Some_One").as_deref(),
            Some("some_one")
        );
        assert_eq!(linked_login("stg://channel/a/").as_deref(), Some("a"));
        assert_eq!(linked_login("stg:///watch/a").as_deref(), Some("a"));
        for bad in [
            "https://watch/a",
            "stg://watch",
            "stg://watch/a/b",
            "stg://delete/a",
            "stg://user@watch/a",
            "stg://watch:80/a",
            "stg://watch/a%20b",
            "stg://watch/abcdefghijklmnopqrstuvwxyz",
        ] {
            assert_eq!(linked_login(bad), None, "{bad}");
        }
    }

    #[test]
    fn muted_channels_take_no_place() {
        let mut settings = Settings::default();
        settings.notifications.muted_followed = vec!["a".into()];
        let arrivals = ["a", "b", "c", "d", "e"].map(String::from).to_vec();
        let chosen = choose(arrivals, &settings);
        assert_eq!(chosen.len(), MAX_NOTIFICATIONS);
        assert!(!chosen.contains(&"a".to_owned()));
    }

    #[test]
    fn pinned_channels_are_announced_first() {
        let mut settings = Settings::default();
        settings.gui.pinned_followed = vec!["e".into(), "d".into()];
        let arrivals = ["a", "b", "c", "d", "e"].map(String::from).to_vec();
        assert_eq!(choose(arrivals, &settings), ["d", "e", "a"]);
    }

    /// Nothing is posted here: the first whole list only fills the memory.
    #[test]
    fn half_a_list_is_not_remembered() {
        let mut state = State::default();
        crate::ui::scenes::followed(&mut state);
        state.settings.notifications.followed_online = true;
        let user = state.auth.user_id().unwrap().to_owned();
        state.followed.partial = true;
        state.followed = std::mem::take(&mut state.followed).of(&user);
        notify_live(&mut state);
        assert!(state.live.known.is_none());
        state.followed.partial = false;
        notify_live(&mut state);
        assert!(state.live.known.is_some());
    }

    #[test]
    fn only_channels_that_came_online_are_announced() {
        let mut live = Live::default();
        let list = |logins: &[&str]| logins.iter().map(|l| l.to_string()).collect::<Vec<_>>();
        assert!(live.arrivals("1", list(&["a", "b"])).is_empty());
        assert_eq!(live.arrivals("1", list(&["b", "c"])), ["c"]);
        assert_eq!(live.arrivals("1", list(&["a", "b", "c"])), ["a"]);
        // Another account starts over.
        assert!(live.arrivals("2", list(&["x"])).is_empty());
    }
}
