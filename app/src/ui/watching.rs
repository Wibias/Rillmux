//! The streams that are open.

use rune::{col, el, icon, row, Color, El};

use super::components::*;
use crate::i18n::{t as tr, tf};
use crate::settings::{ChatProvider, OpenMode};
use crate::state::{Route, State};
use crate::streaming::StreamSession;
use crate::theme::Theme;
use crate::{icons, watching};

fn session_row(s: &State, session: &StreamSession, place: Option<(usize, usize)>, t: &Theme) -> El {
    let id = &session.id;
    let mut title = row().gap(5.0).items_baseline().min_w(0.0);
    if let Some((index, _)) = place {
        title = title.child(line(format!("#{}", index + 1), 13.0, REGULAR, t.muted).shrink());
    }
    title = title.child(line(session.channel.as_str(), 14.0, SEMIBOLD, t.text));
    let color = match session.phase.as_str() {
        "ready" => t.success,
        "error" => t.danger_text,
        _ => t.muted,
    };
    // The game goes below, which leaves the first line to the channel.
    let game = session.game.as_deref().filter(|game| !game.is_empty());
    let status = row()
        .min_w(0.0)
        .gap(5.0)
        .child(
            line(watching::status_text(session), 12.0, REGULAR, color).help(session.status.clone()),
        )
        .children(game.map(|game| {
            // The status is what the row is for; the game gives way first.
            line(format!("• {game}"), 12.0, REGULAR, t.muted).shrink_by(1000.0)
        }));

    let mut actions = row().gap(6.0).center_y();
    if let Some((index, count)) = place {
        for (glyph, label, forward, enabled) in [
            ("↑", "Move up", false, index > 0),
            ("↓", "Move down", true, index + 1 < count),
        ] {
            let channel = session.channel.clone();
            actions = actions.child(
                button(format!("{label}-{id}"), glyph, Look::Secondary, t)
                    .label(label)
                    .px(8.0)
                    .off(!enabled)
                    .on_press(move |s: &mut State| watching::move_slot(s, &channel, forward)),
            );
        }
    }
    let chat = &s.settings.chat;
    if chat.provider == ChatProvider::Embedded && s.settings.chat_enabled(&session.channel) {
        let channel = session.channel.to_lowercase();
        let label = tf("routes:chatTitle", &[("channel", &session.channel)]);
        actions = actions.child(
            // The row names the channel already, and needs the room.
            button(
                format!("chat-{id}"),
                tr("multistream:chatPick"),
                Look::Secondary,
                t,
            )
            .label(label)
            .on_press(move |s: &mut State| {
                s.watching.active_chat = Some(channel.clone());
                crate::chat_view::sync(s);
            }),
        );
    }
    let mute = if session.muted { "Unmute" } else { "Mute" };
    let (mute_id, stop_id) = (id.clone(), id.clone());
    actions = actions
        .child(
            button(format!("mute-{id}"), mute, Look::Secondary, t)
                .on_press(move |s: &mut State| watching::toggle_mute(s, mute_id.clone())),
        )
        .child(
            button(format!("stop-{id}"), tr("common:stop"), Look::Stop, t)
                .on_press(move |s: &mut State| watching::stop(s, stop_id.clone())),
        );
    row()
        .key(format!("session-{id}"))
        .w_full()
        .px(12.0)
        .py(11.2)
        // Beside the chat in a small window, the buttons go below the text.
        .flex_wrap()
        .justify_end()
        .gaps(8.0, 12.0)
        .center_y()
        .radius(CARD)
        .fill(t.elevated)
        .border(1.0, t.border)
        .child(
            row()
                .key(format!("about-{id}"))
                .grow(1.0)
                .flex_basis(0.0)
                .min_w(228.0)
                .gap(12.0)
                .center_y()
                .child(icon(&icons::GRIP, 16.0).color(t.faint))
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(3.0)
                        .child(title)
                        .child(status),
                ),
        )
        .child(actions)
}

/// Twitch chat of the selected stream, right of the list.
fn chat(s: &State, t: &Theme) -> Option<El> {
    let sessions = !s.watching.sessions.is_empty();
    if s.settings.chat.provider != ChatProvider::Embedded || !sessions {
        return None;
    }
    let frame = col()
        .w(352.0)
        .h_full()
        .border_sides([0.0, 0.0, 0.0, 1.0], t.border);
    let Some(login) = watching::embedded_chat(s) else {
        return Some(
            frame
                .padding(16.0)
                .child(paragraph(tr("routes:chatEmpty"), 13.0, t.muted)),
        );
    };
    let mut page = el()
        .key("chat")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .fill(Color::srgb(0x0e0e10))
        .on_layout(crate::chat_view::place);
    if let Some(chat) = &s.chat {
        page = page.child(el().w_full().h_full().native_view(&chat.slot));
    }
    let title = tf("routes:chatTitle", &[("channel", &login)]);
    Some(
        frame
            .child(
                row()
                    .w_full()
                    .h(38.0)
                    .px(12.0)
                    .center_y()
                    .border_sides([0.0, 0.0, 1.0, 0.0], t.border)
                    .child(line(title, 13.0, SEMIBOLD, t.text)),
            )
            .children(s.chat_error.as_deref().map(|error| {
                el().w_full()
                    .padding(12.0)
                    .child(paragraph(error, 12.5, t.danger_text))
            }))
            .child(page),
    )
}

pub fn page(s: &State, t: &Theme) -> El {
    let mode = s.settings.streaming.stream_open_mode;
    let sessions = s.watching.ordered(mode);
    let stop_all = (!sessions.is_empty()).then(|| {
        button("stop-all", tr("routes:watchingStopAll"), Look::Stop, t).on_press(watching::stop_all)
    });
    let bar = subbar(
        tr("routes:watchingTitle"),
        tr("routes:watchingLede"),
        t,
        stop_all.into_iter().collect(),
    );
    let mut body = col().gap(10.0);
    if sessions.is_empty() {
        let browse = button("browse", tr("routes:watchingBrowse"), Look::Secondary, t)
            .on_press(|s: &mut State| s.go(Route::Streams));
        body = body.child(empty(
            tr("routes:watchingEmpty"),
            tr("routes:watchingEmptyBody"),
            t,
            Some(browse),
        ));
    }
    let count = sessions.len();
    let rows = sessions.into_iter().enumerate().map(|(index, session)| {
        let place = (mode == OpenMode::Multistream).then_some((index, count));
        session_row(s, session, place, t)
    });
    col().w_full().h_full().child(bar).child(
        row()
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .child(col().grow(1.0).min_w(0.0).h_full().child(scroll_body(
                "watching",
                body.children(rows),
                t,
            )))
            .children(chat(s, t)),
    )
}
