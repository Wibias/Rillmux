//! One channel: its stream, notifications, launch override, and teams.

use rune::{col, row, Cx, El, Tx};

use super::browse::{content_width, login_required, notice, placeholder};
use super::components::*;
use super::{search::section, stream};
use crate::i18n::t as tr;
use crate::state::{Route, State};
use crate::theme::Theme;
use crate::{format, watching};

fn card(t: &Theme) -> El {
    col()
        .w_full()
        .padding(14.0)
        .gap(10.0)
        .items_start()
        .radius(CARD)
        .fill(t.elevated)
        .border(1.0, t.border)
}

fn save_quality(s: &mut State, _: &mut Tx) {
    let Route::Channel(login) = s.route.clone() else {
        return;
    };
    let quality = s.channel_quality.text.trim().to_owned();
    s.edit_settings(|settings| {
        settings.edit_channel(&login, |channel| {
            channel.quality = (!quality.is_empty()).then_some(quality);
        });
    });
}

fn notifications(s: &State, login: &str, t: &Theme) -> El {
    let on = !s
        .settings
        .notifications
        .muted_followed
        .iter()
        .any(|m| m == login);
    let global = s.settings.notifications.followed_online;
    let login = login.to_owned();
    let toggle = check_row("notify-live", tr("routes:channelNotifyLive"), on, t).on_press(
        move |s: &mut State| {
            s.edit_settings(|settings| {
                let muted = &mut settings.notifications.muted_followed;
                match muted.iter().position(|m| *m == login) {
                    Some(index) => drop(muted.remove(index)),
                    None => muted.push(login.clone()),
                }
            });
        },
    );
    card(t)
        .child(section(tr("routes:channelNotifyTitle"), t))
        .child(toggle)
        .children((!global).then(|| paragraph(tr("routes:channelNotifyGlobalOff"), 12.5, t.muted)))
}

fn quality_override(s: &State, login: &str, t: &Theme) -> El {
    let saved = s
        .settings
        .channels
        .get(login)
        .and_then(|c| c.quality.as_ref());
    let form = row()
        .w_full()
        .gap(8.0)
        .center_y()
        .child(
            field(
                "channel-quality",
                &s.channel_quality,
                &s.settings.streaming.quality,
                None,
                None,
                t,
                |s| &mut s.channel_quality,
                save_quality,
            )
            .grow(1.0)
            .max_w(280.0),
        )
        .child(
            button(
                "override-save",
                tr("routes:channelOverrideSave"),
                Look::Primary,
                t,
            )
            .on_press(save_quality),
        )
        .children(saved.map(|_| {
            button(
                "override-clear",
                tr("routes:channelOverrideClear"),
                Look::Secondary,
                t,
            )
            .on_press(|s: &mut State, tx: &mut Tx| {
                s.channel_quality.clear();
                save_quality(s, tx);
            })
        }));
    card(t)
        .child(section(tr("routes:channelOverrideTitle"), t))
        .child(line(
            tr("routes:channelOverrideQuality"),
            12.8,
            REGULAR,
            t.muted,
        ))
        .child(form)
}

pub fn page(s: &State, login: &str, cx: &Cx<State>, t: &Theme) -> El {
    let user = s.users.get(login);
    let live = s.channel_stream.items.first();
    let name = user.map_or(login, |user| user.display_name.as_str());
    let url = format::channel_url(login);
    let mut actions = vec![button(
        "open-twitch",
        tr("routes:streamOpenTwitch"),
        Look::Secondary,
        t,
    )
    .on_press(move |_: &mut State, tx: &mut Tx| {
        let _ = tx.open_url(&url);
    })];
    if let Some(live) = live.cloned() {
        actions.push(
            button("channel-watch", tr("common:watch"), Look::Primary, t)
                .on_press(move |s: &mut State| watching::watch(s, live.clone())),
        );
    }
    let page = col().w_full().h_full().child(subbar(name, "", t, actions));
    if !s.auth.logged_in() {
        return page.child(login_required(tr("routes:browseLoginRequired"), t));
    }
    let mut body = col().gap(16.0);
    if let Some(user) = user.filter(|user| !user.description.is_empty()) {
        body = body.child(
            row()
                .w_full()
                .gap(14.0)
                .center_y()
                .child(avatar(s, login, name, 56.0, t))
                .child(
                    paragraph(user.description.as_str(), 13.0, t.muted)
                        .grow(1.0)
                        .w(0.0),
                ),
        );
    }
    let offline = tr("routes:channelOffline");
    let error = tr("routes:streamsError");
    body = match (
        live,
        placeholder(&s.channel_stream, error, offline, 420.0, t),
    ) {
        (Some(live), _) => {
            let width = content_width(cx).min(420.0);
            body.children(notice(&s.channel_stream, error, t))
                .child(stream::card(s, live, "channel", width, t))
        }
        (None, panel) => body.children(panel),
    };
    body = body
        .child(notifications(s, login, t))
        .child(quality_override(s, login, t));
    // Until the profile is there, the list may still be another channel's.
    let has_teams = user.is_some_and(|user| s.channel_teams.is_for(&user.id));
    if has_teams && !s.channel_teams.items.is_empty() {
        let teams = s.channel_teams.items.iter().map(|team| {
            let name = team.team_name.clone();
            button(
                format!("team-{name}"),
                &team.team_display_name,
                Look::Secondary,
                t,
            )
            .on_press(move |s: &mut State| s.go(Route::Team(name.clone())))
        });
        body = body
            .child(section(tr("routes:channelTeams"), t))
            .child(row().w_full().flex_wrap().gaps(8.0, 8.0).children(teams));
    }
    page.child(scroll_body("channel", body, t))
}
