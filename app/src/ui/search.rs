//! Search for channels and categories, and teams by name.

use rune::{col, el, row, Cursor, Cx, El, SurfaceFit, Tx};

use super::browse::{content_width, game_layout, game_row, login_required, notice, placeholder};
use super::components::*;
use super::stream;
use crate::i18n::{t as tr, tf};
use crate::icons;
use crate::state::{Route, State};
use crate::theme::Theme;
use crate::twitch::{Channel, Stream};

pub const SEARCH: &str = "search-field";

pub fn section(title: &str, t: &Theme) -> El {
    line(title, 16.0, SEMIBOLD, t.text).role("heading")
}

fn submit(s: &mut State, _: &mut Tx) {
    s.searched = s.search.text.trim().to_owned();
    s.ensure();
}

fn channel_result(s: &State, channel: &Channel, t: &Theme) -> El {
    let mut thumb = el()
        .size(108.0, 108.0 * 9.0 / 16.0)
        .radius(RADIUS)
        .fill(t.sunken);
    if let Some(image) = s.images.small(&channel.thumbnail_url, 108.0) {
        thumb = thumb.pixels_fit(image.pixels(), SurfaceFit::Fit);
    }
    let name = if channel.display_name.is_empty() {
        &channel.broadcaster_login
    } else {
        &channel.display_name
    };
    let status = if channel.is_live {
        line(
            tr("routes:liveBadge").to_uppercase(),
            11.0,
            BOLD,
            t.danger_text,
        )
    } else {
        line(tr("routes:teamOffline"), 11.0, REGULAR, t.faint)
    };
    let login = channel.broadcaster_login.to_lowercase();
    row()
        .key(format!("channel-{}", channel.id))
        .role("button")
        .label(name.as_str())
        .focusable(true)
        .press_on_return()
        .cursor(Cursor::Pointer)
        .focus_ring(2.0, 1.0, t.accent_light)
        .w_full()
        .padding(8.0)
        .gap(12.0)
        .center_y()
        .radius(CARD)
        .fill(t.elevated)
        .hover_fill(t.hover)
        .border(1.0, t.border)
        .child(thumb)
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(2.0)
                .child(line(name.as_str(), 14.0, BOLD, t.text))
                .child(line(channel.title.as_str(), 12.5, REGULAR, t.muted))
                .child(line(channel.game_name.as_str(), 12.0, REGULAR, t.faint)),
        )
        .child(status)
        .on_press(move |s: &mut State| s.go(Route::Channel(login.clone())))
}

pub fn page(s: &State, cx: &Cx<State>, t: &Theme) -> El {
    let bar = subbar(tr("routes:searchTitle"), tr("routes:searchLede"), t, vec![]);
    let page = col().w_full().h_full().child(bar);
    if !s.auth.logged_in() {
        return page.child(login_required(tr("routes:browseLoginRequired"), t));
    }
    let form = row()
        .w_full()
        .gap(8.8)
        .center_y()
        .child(
            field(
                SEARCH,
                &s.search,
                tr("routes:searchPlaceholder"),
                Some(&icons::SEARCH),
                Some(&s.settings.hotkeys.focus_search),
                t,
                |s| &mut s.search,
                submit,
            )
            .grow(1.0),
        )
        .child(
            button("search-go", tr("common:search"), Look::Primary, t)
                .h(37.6)
                .on_press(submit),
        );
    let mut body = col().gap(16.0).child(form);
    if s.searched.is_empty() {
        let idle = empty(
            tr("routes:searchIdleTitle"),
            tr("routes:searchIdleBody"),
            t,
            None,
        );
        return page.child(scroll_body("search", body.child(idle), t));
    }
    let width = content_width(cx);
    let nothing = tr("routes:searchEmpty");
    body = body.child(section(tr("routes:searchChannels"), t));
    let error = tr("routes:searchChannelsError");
    body = match placeholder(&s.found_channels, error, nothing, width, t) {
        Some(panel) => body.child(panel),
        None => {
            let found = s.found_channels.items.iter();
            body.children(notice(&s.found_channels, error, t)).child(
                col()
                    .w_full()
                    .gap(8.0)
                    .children(found.map(|c| channel_result(s, c, t))),
            )
        }
    };
    body = body.child(section(tr("routes:searchCategories"), t));
    let error = tr("routes:searchCategoriesError");
    body = match placeholder(&s.found_games, error, nothing, width, t) {
        Some(panel) => body.child(panel),
        None => {
            let (columns, card, height) = game_layout(width);
            let rows = s.found_games.items.chunks(columns);
            body.children(notice(&s.found_games, error, t))
                .children(rows.map(|games| game_row(s, games, card, height, t)))
        }
    };
    page.child(scroll_body("search", body, t))
}

fn open_team(s: &mut State, _: &mut Tx) {
    let name = s.team_search.text.trim().to_lowercase();
    if !name.is_empty() {
        s.go(Route::Team(name));
    }
}

pub fn teams(s: &State, t: &Theme) -> El {
    let bar = subbar(tr("routes:teamsTitle"), tr("routes:teamsLede"), t, vec![]);
    let page = col().w_full().h_full().child(bar);
    if !s.auth.logged_in() {
        return page.child(login_required(tr("routes:browseLoginRequired"), t));
    }
    let form = row()
        .w_full()
        .gap(8.8)
        .center_y()
        .child(
            field(
                "team-field",
                &s.team_search,
                tr("routes:teamsPlaceholder"),
                Some(&icons::TEAMS),
                None,
                t,
                |s| &mut s.team_search,
                open_team,
            )
            .grow(1.0),
        )
        .child(
            button("team-go", tr("common:search"), Look::Primary, t)
                .h(37.6)
                .on_press(open_team),
        );
    let idle = empty(
        tr("routes:teamsIdleTitle"),
        tr("routes:teamsIdleBody"),
        t,
        None,
    );
    page.child(scroll_body(
        "teams",
        col().gap(16.0).child(form).child(idle),
        t,
    ))
}

pub fn team(s: &State, name: &str, cx: &Cx<State>, t: &Theme) -> El {
    let team = s.team.items.first();
    let title = match team {
        Some(team) => team.team_display_name.clone(),
        None => tf("routes:teamTitle", &[("team", name)]),
    };
    let page = col()
        .w_full()
        .h_full()
        .child(subbar(&title, tr("routes:teamsTitle"), t, vec![]));
    if !s.auth.logged_in() {
        return page.child(login_required(tr("routes:browseLoginRequired"), t));
    }
    let width = content_width(cx);
    // Twitch answers an unknown name with 404.
    let not_found = tr("routes:teamsNotFound");
    if let Some(panel) = placeholder(&s.team, not_found, not_found, width, t) {
        return page.child(scroll_body("team", panel, t));
    }
    let members = team
        .and_then(|team| team.users.as_deref())
        .unwrap_or_default();
    if members.is_empty() {
        return page.child(scroll_body(
            "team",
            empty(tr("routes:teamEmpty"), "", t, None),
            t,
        ));
    }
    let live: Vec<&Stream> = s.team_live.items.iter().collect();
    let offline = members
        .iter()
        .filter(|member| !live.iter().any(|stream| stream.user_id == member.user_id));
    let chips = offline.map(|member| {
        let login = member.user_login.to_lowercase();
        button(
            format!("member-{login}"),
            &member.user_name,
            Look::Secondary,
            t,
        )
        .on_press(move |s: &mut State| s.go(Route::Channel(login.clone())))
    });
    let mut body = col().gap(16.0);
    // Without this, members whose streams did not load look offline.
    body = body.children(s.team_live.error.as_ref().map(|detail| {
        error_panel(tr("routes:streamsError"), Some(detail), t).child(retry_button(t))
    }));
    if !live.is_empty() {
        body = body
            .child(section(tr("routes:teamLive"), t))
            .child(stream::grid(s, &live, "team", width, t));
    }
    body = body
        .child(section(tr("routes:teamMembers"), t))
        .child(row().w_full().flex_wrap().gaps(8.0, 8.0).children(chips));
    page.child(scroll_body("team", body, t))
}
