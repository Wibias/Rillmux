//! The window frame: title bar, navigation, account, and the current page.

use rune::{
    col, el, icon, row, spacer, Cursor, Cx, El, Icon, PopupItem, PopupMenu, ScrollSpec, Tx,
};

use super::components::*;
use super::{
    about, accounts, browse, channel, followed, multistream, onboarding, polls, search, settings,
    updates, watching,
};
use crate::auth_flow;
use crate::i18n::t as tr;
use crate::icons;
use crate::state::{Route, State};
use crate::theme::Theme;

pub const TITLE_BAR: f32 = 38.0;
static APP_ICON: &[u8] = include_bytes!("../../assets/app-icon-128.png");

fn title_bar(s: &State, cx: &Cx<State>, t: &Theme) -> El {
    // Rune draws the caption buttons in the trailing inset.
    let captions = cx.chrome_insets().trailing;
    row()
        .key("titlebar")
        .w_full()
        .h(TITLE_BAR)
        .pl(12.0)
        .pr(captions)
        .center_y()
        .fill(t.topbar)
        .border_sides([0.0, 0.0, 1.0, 0.0], t.border)
        .window_drag()
        .child(line(tr("common:appName"), 12.5, SEMIBOLD, t.muted))
        .child(spacer())
        .children(s.auth.logged_in().then(|| accounts::chips(s, t)))
}

fn brand(s: &State, t: &Theme) -> El {
    let mut mark = el().size(28.0, 28.0);
    if let Some(image) = s.images.embedded("app-icon", APP_ICON) {
        mark = mark.pixels_fit(image.pixels(), rune::SurfaceFit::Fit);
    }
    row()
        .w_full()
        .min_h(60.0)
        .px(16.0)
        .gap(10.4)
        .center_y()
        .child(mark)
        .child(
            col()
                .child(line(tr("common:appNameShort"), 15.2, BOLD, t.text))
                .child(line(tr("common:appTagline"), 11.5, REGULAR, t.muted)),
        )
}

/// Which sidebar entry a page belongs to.
fn section_of(route: &Route) -> Route {
    match route {
        Route::Game { .. } => Route::Games,
        Route::Team(_) => Route::Teams,
        Route::Channel(_) => Route::Search,
        other => other.clone(),
    }
}

fn nav_link(s: &State, route: Route, key: &'static str, glyph: &'static Icon, t: &Theme) -> El {
    let active = section_of(&s.route) == route;
    let count = match route {
        Route::Followed => s.followed.items.len(),
        Route::Watching => s.watching.running().len(),
        _ => 0,
    };
    // Twitch has more than what arrived.
    let more = if route == Route::Followed && s.followed.partial {
        "+"
    } else {
        ""
    };
    let (weight, color, glyph_color) = if active {
        (SEMIBOLD, t.text, t.accent_light)
    } else {
        (MEDIUM, t.text, t.muted)
    };
    let label = tr(key);
    let badge = (count > 0).then(|| {
        row()
            .min_w(23.0)
            .h(18.4)
            .px(6.0)
            .center()
            .radius(9.2)
            .fill(if active { t.accent } else { t.border })
            .child(line(
                format!("{count}{more}"),
                10.9,
                BOLD,
                if active { rune::Color::WHITE } else { t.muted },
            ))
    });
    let mut link = row()
        .key(key)
        .role("link")
        .label(label)
        .focusable(true)
        .press_on_return()
        .cursor(Cursor::Pointer)
        .focus_ring(2.0, -2.0, t.accent_light)
        .w_full()
        .min_h(37.6)
        .px(10.4)
        .gap(10.4)
        .center_y()
        .radius(RADIUS)
        .child(icon(glyph, 18.0).color(glyph_color))
        .child(line(label, 14.1, weight, color).grow(1.0))
        .children(badge)
        .on_press(move |s: &mut State| s.go(route.clone()));
    link = if active {
        link.fill(t.nav_active)
    } else {
        link.hover_fill(t.nav_hover)
    };
    link
}

fn nav_label(key: &str, t: &Theme) -> El {
    line(tr(key), 11.5, SEMIBOLD, t.faint)
        .px(10.4)
        .pt(12.0)
        .pb(5.0)
}

fn account(s: &State, t: &Theme) -> El {
    let frame = col()
        .w_full()
        .padding(9.6)
        .gap(8.0)
        .border_sides([1.0, 0.0, 0.0, 0.0], t.border);
    if let Some(session) = s.auth.session.as_ref().filter(|session| session.logged_in) {
        let login = session.login.clone().unwrap_or_default();
        let name = session
            .display_name
            .clone()
            .unwrap_or_else(|| login.clone());
        let mut picture = el().size(28.0, 28.0).radius(14.0).center().fill(t.border);
        let avatar = session
            .profile_image_url
            .as_deref()
            .and_then(|url| s.images.small(url, 28.0));
        picture = match avatar {
            Some(image) => picture.pixels_fit(image.pixels(), rune::SurfaceFit::Fill),
            None => picture.child(initial(&name, 28.0, t)),
        };
        return frame.child(
            row()
                .key("account")
                .role("button")
                .label(name.as_str())
                .focusable(true)
                .press_on_return()
                .cursor(Cursor::Pointer)
                .w_full()
                .padding(6.4)
                .gap(9.6)
                .center_y()
                .radius(RADIUS)
                .hover_fill(t.nav_hover)
                .child(picture)
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .child(line(name, 13.6, SEMIBOLD, t.text))
                        .child(line(
                            concat!("v", env!("CARGO_PKG_VERSION")),
                            11.0,
                            REGULAR,
                            t.faint,
                        )),
                )
                .child(icon(&icons::CHEVRON_DOWN, 14.0).color(t.muted))
                .on_press(|_: &mut State, tx: &mut Tx| {
                    let menu = PopupMenu::new().item(PopupItem::new("logout", tr("common:logout")));
                    tx.popup_menu(menu, "account", |s: &mut State, picked, _: &mut Tx| {
                        if picked == Some("logout") {
                            auth_flow::logout(s);
                        }
                    });
                }),
        );
    }
    frame.child(login(s, t))
}

/// Signing in: the button, the code to enter, or why it is not possible.
pub fn login(s: &State, t: &Theme) -> El {
    let frame = col().w_full().gap(8.0);
    if let Some(device) = &s.auth.device {
        return frame
            .child(paragraph(tr("common:authDevicePrompt"), 12.0, t.muted))
            .child(accounts::device_code(s, &device.user_code, t))
            .child(
                button("login-cancel", tr("common:cancel"), Look::Secondary, t)
                    .w_full()
                    .on_press(auth_flow::cancel_login),
            );
    }
    if s.auth.is_offline() {
        return frame.child(paragraph(
            tr("common:authNetworkUnavailable"),
            12.0,
            t.muted,
        ));
    }
    frame
        .children(
            s.auth
                .error
                .as_deref()
                .map(|error| paragraph(error, 12.0, t.danger_text)),
        )
        .child(
            button("login", tr("common:login"), Look::Primary, t)
                .w_full()
                .off(s.auth.loading)
                .on_press(auth_flow::login),
        )
}

fn sidebar(s: &State, t: &Theme) -> El {
    let heart = if section_of(&s.route) == Route::Followed {
        &icons::HEART_FILLED
    } else {
        &icons::HEART
    };
    let links = col()
        .w_full()
        .px(9.6)
        .gap(3.2)
        .child(nav_label("nav:browse", t))
        .child(nav_link(s, Route::Followed, "nav:followed", heart, t))
        .child(nav_link(
            s,
            Route::Streams,
            "nav:streams",
            &icons::STREAMS,
            t,
        ))
        .child(nav_link(
            s,
            Route::Games,
            "nav:games",
            &icons::CATEGORIES,
            t,
        ))
        .child(nav_link(s, Route::Search, "nav:search", &icons::SEARCH, t))
        .child(nav_link(s, Route::Teams, "nav:teams", &icons::TEAMS, t))
        .child(nav_link(
            s,
            Route::Watching,
            "nav:watching",
            &icons::WATCHING,
            t,
        ))
        .child(nav_link(
            s,
            Route::Multistream,
            "nav:multistream",
            &icons::MULTISTREAM,
            t,
        ))
        .child(nav_label("nav:system", t))
        .child(nav_link(
            s,
            Route::Settings,
            "nav:settings",
            &icons::SETTINGS,
            t,
        ))
        .child(nav_link(s, Route::About, "nav:about", &icons::ABOUT, t));
    col()
        .key("sidebar")
        .role("navigation")
        .w(NAV_WIDTH)
        .h_full()
        .fill(t.nav_bg)
        .border_sides([0.0, 1.0, 0.0, 0.0], t.border)
        .child(brand(s, t))
        .child(with_scroll_bar(
            col()
                .key("nav-links")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec {
                    stick_bottom: false,
                })
                .child(links),
            t,
        ))
        .child(account(s, t))
}

/// Why the last launch failed, on every page until dismissed.
fn launch_error(s: &State, t: &Theme) -> Option<El> {
    let error = s.watching.error.as_deref()?;
    let missing = error.to_lowercase().contains("streamlink") && error.contains("not found");
    let detail = if missing {
        tr("routes:launchErrorStreamlinkHelp")
    } else {
        error
    };
    let dismiss = button("dismiss-error", tr("common:close"), Look::Secondary, t)
        .on_press(|s: &mut State| s.watching.error = None);
    Some(
        el().w_full().px(PAGE_X).pt(12.0).child(
            error_panel(tr("routes:launchError"), Some(detail), t)
                .key("launch-error")
                .child(dismiss),
        ),
    )
}

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let theme = Theme::resolve(s.settings.theme, cx.system_dark());
    let t = &theme;
    // Panels go last, so they are drawn above the page.
    let mut layer = Vec::new();
    let page = match &s.route {
        Route::Followed => followed::page(s, cx, t, &mut layer),
        Route::Streams => browse::streams(s, cx, t, &mut layer),
        Route::Games => browse::games(s, cx, t),
        Route::Game { name, .. } => browse::game_streams(s, name, cx, t, &mut layer),
        Route::Search => search::page(s, cx, t),
        Route::Teams => search::teams(s, t),
        Route::Team(name) => search::team(s, name, cx, t),
        Route::Channel(login) => channel::page(s, login, cx, t),
        Route::Watching => watching::page(s, t),
        Route::Multistream => multistream::page(s, cx, t),
        Route::Settings => settings::page(s, cx, t, &mut layer),
        Route::About => about::page(s, t),
    };
    layer.extend(polls::corner(s, cx, t));
    layer.extend(onboarding::view(s, t).or_else(|| updates::view(s, t)));
    // Its buttons are in the title bar and in the wizard.
    layer.extend(accounts::panel(s, t));
    let main = col()
        .key("main")
        .role("main")
        .grow(1.0)
        .w(0.0)
        .min_w(0.0)
        .h_full()
        .children(launch_error(s, t))
        .child(
            page.key(format!("page-{:?}", s.route))
                // Rune would fade the page and all on it in over 0.3 s.
                .mount_whole()
                .transition(rune::Transition::none())
                .h(0.0)
                .grow(1.0)
                .min_h(0.0),
        );
    col()
        .w_full()
        .h_full()
        .fill(t.bg)
        .child(title_bar(s, cx, t))
        .child(
            row()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .child(sidebar(s, t))
                .child(main),
        )
        .children(layer)
}
