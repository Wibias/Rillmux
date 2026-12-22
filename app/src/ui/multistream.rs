//! The Multistream page: layout, tile order, and adding channels.

use rune::{col, el, icon, row, Color, Cursor, Cx, El, Phase, SurfaceFit};

use super::components::*;
use super::search::section;
use super::settings::select;
use super::stream;
use crate::i18n::{t as tr, tf};
use crate::settings::{ChatProvider, Layout, MainSide};
use crate::state::State;
use crate::streaming::StreamSession;
use crate::theme::Theme;
use crate::twitch::{thumbnail, Channel, Stream};
use crate::{format, icons, watching};

const SLOT: f32 = 56.0;
const SLOT_GAP: f32 = 8.0;
const LIVE_CARD: f32 = 248.0;

pub fn layout_label(layout: Layout) -> String {
    tr(&format!("settings:layout{}", layout.as_str())).into()
}

pub fn side_label(side: MainSide) -> String {
    tr(match side {
        MainSide::Left => "settings:mainSideLeft",
        MainSide::Right => "settings:mainSideRight",
        MainSide::Top => "settings:mainSideTop",
        MainSide::Bottom => "settings:mainSideBottom",
    })
    .into()
}

pub fn is_uneven(layout: Layout) -> bool {
    matches!(layout, Layout::TwoPlusOne | Layout::ThreePlusOne)
}

pub fn layout_select(s: &State, t: &Theme) -> El {
    let options = Layout::ALL
        .iter()
        .map(|layout| (layout.as_str(), layout_label(*layout)));
    let current = s.settings.streaming.multistream_layout.as_str();
    select(
        "layout",
        tr("multistream:layoutLabel"),
        current,
        options.collect(),
        t,
        |s, picked| {
            let layout = Layout::parse(picked);
            let capacity = layout.capacity();
            if s.watching.open_channels().len() > capacity {
                s.watching.error = Some(format!(
                    "Layout holds {capacity} streams. Stop extras first."
                ));
                return;
            }
            s.edit_settings(|settings| settings.streaming.multistream_layout = layout);
        },
    )
}

pub fn side_select(s: &State, t: &Theme) -> El {
    let options = MainSide::ALL
        .iter()
        .map(|side| (side.as_str(), side_label(*side)));
    let current = s.settings.streaming.uneven_main_side.as_str();
    select(
        "main-side",
        tr("settings:unevenMainSide"),
        current,
        options.collect(),
        t,
        |s, picked| {
            s.edit_settings(|settings| {
                settings.streaming.uneven_main_side = MainSide::parse(picked)
            });
        },
    )
}

/// Where a tile dragged by `dy` from `from` would land.
fn drop_index(from: usize, dy: f32, count: usize) -> usize {
    let moved = (dy / (SLOT + SLOT_GAP)).round() as isize;
    from.saturating_add_signed(moved)
        .min(count.saturating_sub(1))
}

/// Tile order as it would be after the drop.
fn preview_order(slots: &[String], drag: Option<(usize, usize)>) -> Vec<String> {
    let mut order = slots.to_vec();
    if let Some((from, to)) = drag.filter(|(from, to)| *from < order.len() && *to < order.len()) {
        let slot = order.remove(from);
        order.insert(to, slot);
    }
    order
}

fn slot_row(s: &State, login: &str, index: usize, count: usize, t: &Theme) -> El {
    let session = s
        .watching
        .sessions
        .iter()
        .find(|session| session.running && session.channel.eq_ignore_ascii_case(login));
    let user = s.users.get(login);
    let name = match (user, session) {
        (Some(user), _) if !user.display_name.is_empty() => user.display_name.clone(),
        (_, Some(session)) => session.channel.clone(),
        _ => login.to_owned(),
    };
    let partner = user.is_some_and(|user| user.is_partner());
    let game = session
        .and_then(|session| session.game.as_deref())
        .unwrap_or_default();
    let title = row()
        .gap(5.0)
        .center_y()
        .min_w(0.0)
        .child(line(name.as_str(), 14.0, SEMIBOLD, t.text))
        .children(partner.then(|| icon(&icons::VERIFIED, 14.0).color(t.accent_light)))
        .children((!game.is_empty()).then(|| line(format!("• {game}"), 13.0, REGULAR, t.muted)));
    let status = match session {
        Some(session) => {
            let color = match session.phase.as_str() {
                "ready" => t.success,
                "error" => t.danger,
                _ => t.muted,
            };
            line(watching::status_text(session), 12.0, REGULAR, color)
        }
        None => line(tr("routes:watchingStatusStarting"), 12.0, REGULAR, t.muted),
    };
    let dragged = matches!(s.slot_drag, Some((_, over)) if over == index);
    let key = login.to_owned();
    row()
        .key(format!("slot-{login}"))
        .w_full()
        .h(SLOT)
        .px(12.0)
        .gap(12.0)
        .center_y()
        .radius(4.0)
        .fill(if dragged { t.hover } else { t.elevated })
        .border(1.0, if dragged { t.accent } else { t.border })
        .cursor(Cursor::Grab)
        .on_drag(move |s: &mut State, drag, _| {
            if drag.phase == Phase::Down {
                return;
            }
            // The list may have changed since the press.
            let Some(from) = s.watching.slots.iter().position(|slot| *slot == key) else {
                s.slot_drag = None;
                return;
            };
            let to = drop_index(from, drag.dy, count);
            match drag.phase {
                Phase::Up => {
                    s.slot_drag = None;
                    if !drag.cancelled() {
                        watching::move_slot_to(s, from, to);
                    }
                }
                _ => s.slot_drag = Some((from, to)),
            }
        })
        .child(icon(&icons::GRIP, 16.0).color(t.faint))
        .child(avatar(s, login, &name, 29.6, t))
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(2.0)
                .child(title)
                .child(status),
        )
        .children(session.map(|session| slot_actions(s, login, session, t)))
}

fn slot_actions(s: &State, login: &str, session: &StreamSession, t: &Theme) -> El {
    let settings = &s.settings;
    let has_chat = settings.chat.provider == ChatProvider::Embedded && settings.chat_enabled(login);
    let chat = has_chat.then(|| {
        let active = s.watching.active_chat.as_deref() == Some(login);
        let label = if active {
            "multistream:chatActive"
        } else {
            "multistream:chatPick"
        };
        let login = login.to_owned();
        let pick = button(format!("chat-{login}"), tr(label), Look::Secondary, t)
            .checked(active)
            .on_press(move |s: &mut State| s.watching.active_chat = Some(login.clone()));
        if active {
            pick.fill(t.accent_soft).border(1.0, t.accent_line)
        } else {
            pick
        }
    });
    let id = &session.id;
    let mute = if session.muted {
        "multistream:unmute"
    } else {
        "multistream:mute"
    };
    let (mute_id, stop_id) = (id.clone(), id.clone());
    row()
        .gap(8.0)
        .center_y()
        .children(chat)
        .child(
            button(format!("mute-{id}"), tr(mute), Look::Secondary, t)
                .on_press(move |s: &mut State| watching::toggle_mute(s, mute_id.clone())),
        )
        .child(
            button(
                format!("stop-{id}"),
                tr("multistream:stop"),
                Look::Primary,
                t,
            )
            .on_press(move |s: &mut State| watching::stop(s, stop_id.clone())),
        )
}

fn slots(s: &State, t: &Theme) -> El {
    let order = preview_order(&s.watching.slots, s.slot_drag);
    let count = order.len();
    let body = col()
        .w_full()
        .gap(SLOT_GAP)
        .child(section(tr("multistream:currentStreams"), t));
    if order.is_empty() {
        return body.child(paragraph(tr("multistream:currentEmpty"), 13.0, t.muted));
    }
    let chatterino = order.iter().any(|login| s.settings.wants_chatterino(login));
    body.children(
        order
            .iter()
            .enumerate()
            .map(|(index, login)| slot_row(s, login, index, count, t)),
    )
    .child(paragraph(tr("multistream:dragHint"), 12.5, t.faint))
    .children(chatterino.then(|| paragraph(tr("multistream:chatterinoNote"), 12.5, t.muted)))
}

/// Add button, off while the channel is in the layout or the layout is full.
fn add_button(s: &State, stream: Stream, full: bool, t: &Theme) -> El {
    let login = stream.login();
    let added = s.watching.slots.contains(&login) || s.watching.starting.contains(&login);
    let label = if added {
        "multistream:added"
    } else {
        "multistream:add"
    };
    button(format!("add-{login}"), tr(label), Look::Secondary, t)
        .label(format!("{} {}", tr(label), stream::name(&stream)))
        .off(added || full)
        .on_press(move |s: &mut State| watching::watch(s, stream.clone()))
}

fn live_card(s: &State, live: &Stream, full: bool, t: &Theme) -> El {
    let mut thumb = el()
        .size(LIVE_CARD - 2.0, (LIVE_CARD - 2.0) * 9.0 / 16.0)
        .fill(t.sunken);
    if let Some(image) = s
        .images
        .get(&thumbnail(&live.thumbnail_url, 320, 180, s.now))
    {
        thumb = thumb.pixels_fit(image.pixels(), SurfaceFit::Fill);
    }
    let badge = row()
        .absolute(6.4, 6.4)
        .h(16.0)
        .px(5.6)
        .center()
        .radius(3.0)
        .fill(t.danger)
        .child(line(
            tr("routes:liveBadge").to_uppercase(),
            9.9,
            800,
            Color::WHITE,
        ));
    let viewers = format!("{} viewers", format::viewers(live.viewer_count));
    col()
        .key(format!("live-{}", live.id))
        .w(LIVE_CARD)
        .padding(1.0)
        .radius(4.0)
        .fill(t.elevated)
        .border(1.0, t.border)
        .child(el().child(thumb).child(badge))
        .child(
            col()
                .w_full()
                .padding(10.0)
                .gap(3.0)
                .child(
                    row()
                        .w_full()
                        .gap(8.0)
                        .center_y()
                        .child(line(stream::name(live), 13.6, SEMIBOLD, t.text).grow(1.0))
                        .child(add_button(s, live.clone(), full, t)),
                )
                .child(line(live.game_name.as_str(), 12.5, REGULAR, t.muted))
                .child(line(viewers, 12.0, REGULAR, t.faint)),
        )
}

fn result_row(s: &State, channel: &Channel, full: bool, t: &Theme) -> El {
    let mut thumb = el().size(36.0, 36.0).radius(18.0).fill(t.sunken);
    if let Some(image) = s.images.small(&channel.thumbnail_url, 36.0) {
        thumb = thumb.pixels_fit(image.pixels(), SurfaceFit::Fill);
    }
    let (label, color) = if channel.is_live {
        ("multistream:live", t.danger)
    } else {
        ("multistream:offline", t.faint)
    };
    let found = Stream {
        user_id: channel.id.clone(),
        user_login: channel.broadcaster_login.clone(),
        user_name: channel.display_name.clone(),
        title: channel.title.clone(),
        game_name: channel.game_name.clone(),
        ..Stream::default()
    };
    row()
        .key(format!("result-{}", channel.id))
        .w_full()
        .padding(8.0)
        .gap(12.0)
        .center_y()
        .radius(4.0)
        .fill(t.elevated)
        .border(1.0, t.border)
        .child(thumb)
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(2.0)
                .child(line(stream::name(&found), 13.6, SEMIBOLD, t.text))
                .child(line(channel.title.as_str(), 12.5, REGULAR, t.muted)),
        )
        .child(line(tr(label), 12.0, SEMIBOLD, color))
        .child(add_button(s, found, full, t))
}

fn divider(key: &str, t: &Theme) -> El {
    line(tr(key), 12.5, SEMIBOLD, t.muted).w_full().pt(6.0)
}

fn follows_live(s: &State, full: bool, t: &Theme) -> El {
    let feed = &s.followed;
    let body = col()
        .w_full()
        .gap(10.0)
        .child(paragraph(tr("multistream:searchMinChars"), 13.0, t.muted))
        .child(divider("multistream:followedLiveTitle", t));
    let failed = feed.error.as_deref().map(|error| {
        let key = if feed.partial {
            "routes:followedPartial"
        } else {
            "routes:followedError"
        };
        error_panel(tr(key), Some(error), t).child(retry_button(t))
    });
    if feed.items.is_empty() {
        let note = if feed.loaded {
            "multistream:followedEmpty"
        } else {
            "common:loading"
        };
        let note = feed
            .error
            .is_none()
            .then(|| paragraph(tr(note), 13.0, t.muted));
        return body.children(failed).children(note);
    }
    body.children(failed).child(
        row()
            .key("ms-live")
            .w_full()
            .pb(10.0)
            .gap(12.0)
            .items_start()
            .scroll_x()
            .children(feed.items.iter().map(|live| live_card(s, live, full, t))),
    )
}

fn results(s: &State, full: bool, t: &Theme) -> El {
    let feed = &s.ms_found;
    let follows = |channel: &&Channel| {
        let login = &channel.broadcaster_login;
        s.follows
            .items
            .iter()
            .any(|f| f.broadcaster_login.eq_ignore_ascii_case(login))
    };
    let (mine, others): (Vec<_>, Vec<_>) = feed.items.iter().partition(follows);
    let mut body = col().w_full().gap(8.0);
    if !mine.is_empty() {
        body = body
            .child(divider("multistream:followedSection", t))
            .children(mine.iter().map(|channel| result_row(s, channel, full, t)));
    }
    body = body.child(divider("multistream:allSection", t));
    if let Some(error) = &feed.error {
        let message = tr("routes:searchChannelsError");
        body = body.child(error_panel(message, Some(error), t).child(retry_button(t)));
    }
    // The feed still holds the previous search until the first reply.
    let loading = feed.fetching || !feed.is_for(&s.ms_query);
    let note = match others.is_empty() {
        true if loading => Some("common:loading"),
        true if mine.is_empty() && feed.error.is_none() => Some("routes:searchEmpty"),
        _ => None,
    };
    body.children(others.iter().map(|channel| result_row(s, channel, full, t)))
        .children(note.map(|key| paragraph(tr(key), 13.0, t.muted)))
}

pub fn page(s: &State, _: &Cx<State>, t: &Theme) -> El {
    let multi = s.multistream();
    let stop_all = (multi && !s.watching.sessions.is_empty()).then(|| {
        button("stop-all", tr("multistream:stopAll"), Look::Secondary, t)
            .on_press(watching::stop_all)
    });
    let bar = subbar(
        tr("multistream:title"),
        tr("multistream:lede"),
        t,
        stop_all.into_iter().collect(),
    );
    let page = col().w_full().h_full().child(bar);
    if !multi {
        let open = button("open-streaming", tr("common:settings"), Look::Secondary, t).on_press(
            |s: &mut State| {
                s.form.tab = crate::settings_form::Tab::Streaming;
                s.go(crate::state::Route::Settings);
            },
        );
        let note = empty(
            tr("multistream:title"),
            tr("multistream:seamlessNote"),
            t,
            Some(open),
        );
        return page.child(scroll_body("multistream", note));
    }
    let layout = s.settings.streaming.multistream_layout;
    let (used, capacity) = (s.watching.slots.len(), layout.capacity());
    let full = used >= capacity;
    let choice = |label: &str, control: El| {
        row()
            .gap(10.0)
            .center_y()
            .child(line(label, 13.0, SEMIBOLD, t.text))
            .child(control.w(210.0))
    };
    let mut usage = tf(
        "multistream:slotsUsed",
        &[("used", &used.to_string()), ("cap", &capacity.to_string())],
    );
    if full {
        usage = format!("{usage} — {}", tr("multistream:layoutFull"));
    }
    let controls = row()
        .w_full()
        .flex_wrap()
        .gaps(10.0, 24.0)
        .center_y()
        .child(choice(tr("multistream:layoutLabel"), layout_select(s, t)))
        .children(
            is_uneven(layout).then(|| choice(tr("settings:unevenMainSide"), side_select(s, t))),
        )
        .child(line(usage, 13.0, REGULAR, t.muted));

    let mut add = col()
        .w_full()
        .gap(10.0)
        .child(section(tr("multistream:searchTitle"), t));
    add = if s.auth.logged_in() {
        let search = field(
            "ms-search",
            &s.ms_search,
            tr("multistream:searchPlaceholder"),
            Some(&icons::SEARCH),
            None,
            t,
            |s| &mut s.ms_search,
            |_, _| {},
        );
        let found = if s.ms_query.chars().count() >= 2 {
            results(s, full, t)
        } else {
            follows_live(s, full, t)
        };
        add.child(search.w_full().max_w(448.0)).child(found)
    } else {
        add.child(paragraph(tr("multistream:loginRequired"), 13.0, t.muted))
    };
    let footnote = row()
        .w_full()
        .gap(7.0)
        .center_y()
        .child(icon(&icons::INFO, 14.0).color(t.faint))
        .child(line(tr("multistream:layoutHint"), 12.5, REGULAR, t.faint));
    let body = col()
        .gap(20.0)
        .child(controls)
        .child(slots(s, t))
        .child(add)
        .child(footnote);
    page.child(scroll_body("multistream", body))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_drag_lands_on_the_nearest_tile_and_stays_in_the_list() {
        let step = SLOT + SLOT_GAP;
        assert_eq!(drop_index(1, step * 0.4, 4), 1);
        assert_eq!(drop_index(1, step * 0.6, 4), 2);
        assert_eq!(drop_index(1, step * -9.0, 4), 0);
        assert_eq!(drop_index(1, step * 9.0, 4), 3);
    }

    #[test]
    fn the_preview_is_the_order_after_the_drop() {
        let slots = ["a", "b", "c"].map(String::from);
        assert_eq!(preview_order(&slots, Some((0, 2))), ["b", "c", "a"]);
        assert_eq!(preview_order(&slots, None), slots);
        assert_eq!(preview_order(&slots, Some((5, 0))), slots);
    }
}
