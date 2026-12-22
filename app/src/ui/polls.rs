//! The poll and prediction cards, in their own window and in the main one.

use rune::{col, row, text_input, Color, Cursor, Cx, El, ScrollSpec, Tx};

use super::components::*;
use crate::channel_points::{ChannelPointsPoll, ChannelPointsPrediction};
use crate::format;
use crate::i18n::{t as tr, tf};
use crate::polls;
use crate::state::State;
use crate::theme::Theme;

fn choice(id: &str, title: &str, detail: String, chosen: bool, off: bool, t: &Theme) -> El {
    let (fill, border) = if chosen {
        (t.accent_soft, t.accent_line)
    } else if off {
        (Color::TRANSPARENT, t.border)
    } else {
        (t.sunken, t.border)
    };
    let choice = row()
        .key(format!("choice-{id}"))
        .role("button")
        .label(format!("{title}, {detail}"))
        .focusable(true)
        .press_on_return()
        .cursor(Cursor::Pointer)
        .focus_ring(2.0, 1.0, t.accent_light)
        .w_full()
        .min_h(34.0)
        .px(10.0)
        .gap(10.0)
        .center_y()
        .radius(RADIUS)
        .fill(fill)
        .border(1.0, border)
        .child(line(title, 13.0, MEDIUM, t.text).grow(1.0))
        .child(line(detail, 12.0, REGULAR, t.muted).shrink());
    if chosen || off {
        // Not faded: people still read the result.
        choice.disabled(true).cursor(Cursor::Default)
    } else {
        choice.hover_fill(t.hover)
    }
}

fn head(title: String, question: &str, t: &Theme) -> El {
    row()
        .w_full()
        .gap(10.0)
        .items_start()
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(3.0)
                .child(line(title, 13.0, BOLD, t.text).role("heading"))
                .child(paragraph(question, 13.0, t.text).max_lines(3)),
        )
        .child(
            button(
                "poll-dismiss",
                tr("common:pollVoteDismiss"),
                Look::Secondary,
                t,
            )
            .on_press(polls::dismiss),
        )
}

fn seconds_left(seconds: u64) -> String {
    tf(
        "common:pollVoteRemaining",
        &[("seconds", &seconds.to_string())],
    )
}

fn poll_card(s: &State, poll: &ChannelPointsPoll, t: &Theme) -> El {
    let title = tf("common:pollVoteTitle", &[("channel", &s.polls.channel)]);
    let mut detail = tf(
        "common:pollVoteCost",
        &[("cost", &format::thousands(poll.cost))],
    );
    if let Some(seconds) = s.polls.poll_seconds() {
        detail = format!("{detail} · {}", seconds_left(seconds));
    }
    let off = poll.voted_choice_id.is_some() || s.polls.busy;
    let choices = poll.choices.iter().map(|option| {
        let chosen = poll.voted_choice_id.as_deref() == Some(option.id.as_str());
        let detail = if chosen {
            tr("common:pollVoted").to_owned()
        } else {
            format::thousands(option.votes)
        };
        let id = option.id.clone();
        choice(&option.id, &option.title, detail, chosen, off, t)
            .on_press(move |s: &mut State| polls::vote(s, id.clone()))
    });
    col()
        .w_full()
        .gap(9.0)
        .child(head(title, &poll.title, t))
        .child(line(detail, 12.5, REGULAR, t.muted))
        .child(col().w_full().gap(6.0).children(choices))
}

fn stake(s: &State, t: &Theme) -> El {
    let label = tr("common:pollPredictionStake");
    let input = text_input(&s.polls.stake, style(13.0, REGULAR))
        .key("stake")
        .label(label)
        .placeholder(polls::MIN_STAKE.to_string(), t.faint)
        .color(t.text)
        .grow(1.0)
        .min_w(0.0)
        .no_focus_ring()
        .on_edit(|s: &mut State| &mut s.polls.stake)
        // Show the amount that will be used.
        .on_submit(|s: &mut State, _: &mut Tx| {
            s.polls.stake = rune::TextEdit::new(polls::stake(s).to_string());
        });
    row()
        .w_full()
        .gap(10.0)
        .center_y()
        .child(line(label, 12.5, MEDIUM, t.text).grow(1.0).a11y_hidden())
        .child(
            row()
                .w(104.0)
                .h(32.0)
                .px(9.0)
                .center_y()
                .radius(RADIUS)
                .fill(t.sunken)
                .border(1.0, t.border)
                .child(input),
        )
}

fn prediction_card(s: &State, prediction: &ChannelPointsPrediction, t: &Theme) -> El {
    let title = tf(
        "common:pollPredictionTitle",
        &[("channel", &s.polls.channel)],
    );
    let seconds = polls::prediction_seconds(prediction, format::now_ms());
    let locked = prediction.status == "LOCKED" || seconds == Some(0);
    let detail = match seconds {
        _ if locked => tr("common:pollPredictionLocked").to_owned(),
        Some(seconds) => seconds_left(seconds),
        None => tr("common:pollPredictionStake").to_owned(),
    };
    let placed = prediction.predicted_outcome_id.as_deref();
    let off = locked || placed.is_some() || s.polls.busy;
    let choices = prediction.outcomes.iter().map(|outcome| {
        let chosen = placed == Some(outcome.id.as_str());
        let detail = if chosen {
            let points = prediction
                .predicted_points
                .unwrap_or_else(|| polls::stake(s));
            tf(
                "common:pollPredicted",
                &[("points", &format::thousands(points))],
            )
        } else {
            format!(
                "{} · {}",
                format::thousands(outcome.points),
                format::thousands(outcome.users)
            )
        };
        let id = outcome.id.clone();
        choice(&outcome.id, &outcome.title, detail, chosen, off, t)
            .on_press(move |s: &mut State| polls::predict(s, id.clone()))
    });
    let confirmation = placed.map(|_| {
        line(
            format!("✓ {}", tr("common:pollPredictionPlaced")),
            12.5,
            SEMIBOLD,
            t.success,
        )
        .role("status")
    });
    col()
        .w_full()
        .gap(9.0)
        .child(head(title, &prediction.title, t))
        .child(line(detail, 12.5, REGULAR, t.muted))
        .children(confirmation)
        .children((!locked && placed.is_none()).then(|| stake(s, t)))
        .child(col().w_full().gap(6.0).children(choices))
}

/// A poll goes first: it is the shorter of the two.
fn card(s: &State, t: &Theme) -> Option<El> {
    let card = match (s.polls.poll(), s.polls.prediction()) {
        (Some(poll), _) => poll_card(s, poll, t),
        (None, Some(prediction)) => prediction_card(s, prediction, t),
        (None, None) => return None,
    };
    let error = s.polls.error.as_deref();
    Some(card.children(error.map(|error| paragraph(error, 12.0, t.danger_text).role("alert"))))
}

fn frame(t: &Theme) -> El {
    col()
        .padding(12.0)
        .radius(CARD)
        .fill(t.elevated)
        .border(1.0, t.accent_line)
}

/// The window over the chat.
pub fn window(s: &State, cx: &mut Cx<State>) -> El {
    let theme = Theme::resolve(s.settings.theme, cx.system_dark());
    let root = col()
        .w_full()
        .h_full()
        .justify_end()
        .fill(Color::TRANSPARENT);
    root.children(card(s, &theme).map(|card| {
        let viewport = frame(&theme)
            .key("poll")
            .role("dialog")
            .label(tr("common:pollVoteDismiss"))
            .w_full()
            .max_h(cx.window_size().1)
            .scroll(ScrollSpec {
                stick_bottom: false,
            })
            .child(card);
        with_scroll_bar(viewport, &theme)
    }))
}

/// The card in the lower right of the main window.
pub fn corner(s: &State, cx: &Cx<State>, t: &Theme) -> Option<El> {
    let card = card(s, t)?;
    let viewport = frame(t)
        .key("poll-corner")
        .pin(None, None, Some(16.0), Some(16.0))
        .w(352.0)
        .max_h(cx.window_size().1 * 0.6)
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .child(card);
    Some(with_scroll_bar(viewport, t))
}
