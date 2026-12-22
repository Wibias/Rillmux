//! The Channel Points chip on a player and its rewards list.

use rune::{
    col, el, row, text_input, Color, Cursor, Cx, Drag, El, Key, KeyEvent, ScrollSpec, SurfaceFit,
    Tx,
};

use super::components::*;
use crate::channel_points::ChannelPointsReward;
use crate::format;
use crate::hud::{self, Area, Hud, Unavailable};
use crate::i18n::{t as tr, tf};
use crate::settings::ThemeMode;
use crate::state::State;
use crate::theme::Theme;

fn placed(element: El, [x, y, width, height]: Area) -> El {
    element.absolute(x, y).size(width, height)
}

fn chip(s: &State, login: &str, hud: &Hud, area: Area, t: &Theme) -> El {
    let balance = s.points.known.get(login).map_or(0, |points| points.balance);
    let name = s
        .huds
        .named()
        .then(|| line(login, 12.0, MEDIUM, t.muted).max_w(104.0));
    let flash = s
        .points
        .flashes(login)
        .then(|| line("+50", 12.5, BOLD, t.success).shrink());
    let mut chip = placed(row(), area)
        .key("chip")
        .role("button")
        .label(tf("common:pointsHudCatalogTitle", &[("channel", login)]))
        .focusable(true)
        .focus_ring(2.0, -2.0, t.accent_light)
        .cursor(if hud.dragging() {
            Cursor::Grabbing
        } else {
            Cursor::Pointer
        })
        .hover_group()
        .px(12.0)
        .gap(7.0)
        .center()
        .radius(area[3] / 2.0)
        .fill(t.bg)
        .border(1.0, t.border_strong)
        .child(line("◆", 13.0, BOLD, t.accent_light).shrink())
        .children(name)
        .child(line(format::thousands(balance), 13.5, SEMIBOLD, t.text).shrink())
        .children(flash);
    if !hud.open && !hud.dragging() && !s.points.flashes(login) {
        chip = chip.group_opacity(0.4, 1.0);
    }
    let (dragged, pressed) = (login.to_owned(), login.to_owned());
    chip.on_drag(move |s: &mut State, drag: &mut Drag, _: &mut Tx| {
        hud::drag(s, &dragged, drag.phase, drag.cancelled());
    })
    .on_key(move |s: &mut State, event: &KeyEvent, _: &mut Tx| {
        let press = event.key == Key::Enter || event.key == Key::Text(" ".into());
        if press {
            hud::toggle(s, &pressed);
        }
        press
    })
}

fn reason(why: Unavailable) -> String {
    match why {
        Unavailable::Disabled => tr("common:pointsHudDisabled").into(),
        Unavailable::Paused => tr("common:pointsHudPaused").into(),
        Unavailable::OutOfStock => tr("common:pointsHudOutOfStock").into(),
        Unavailable::NotEnough => tr("common:pointsHudNotEnough").into(),
        Unavailable::Cooldown(seconds) => tf(
            "common:pointsHudCooldown",
            &[("seconds", &seconds.to_string())],
        ),
    }
}

/// What a reward asks for, shown under it once it is picked.
fn prompt(login: &str, reward: &ChannelPointsReward, hud: &Hud, t: &Theme) -> El {
    let explained = reward
        .prompt
        .as_deref()
        .map(str::trim)
        .filter(|prompt| !prompt.is_empty());
    let mut body = col()
        .w_full()
        .gap(8.0)
        .px(8.0)
        .pb(8.0)
        .children(explained.map(|prompt| paragraph(prompt, 12.5, t.muted)));
    let wants_text = reward.is_user_input_required;
    if wants_text {
        let (edited, entered, id) = (login.to_owned(), login.to_owned(), reward.id.clone());
        let label = tr("common:pointsHudInputPlaceholder");
        let input = text_input(&hud.input, style(13.0, REGULAR))
            .key("reward-text")
            .label(label)
            .placeholder(label, t.faint)
            .color(t.text)
            .grow(1.0)
            .min_w(0.0)
            .no_focus_ring()
            .on_edit_opt(move |s: &mut State| s.huds.get_mut(&edited).map(|hud| &mut hud.input))
            .on_submit(move |s: &mut State, _: &mut Tx| hud::redeem(s, &entered, &id));
        body = body.child(
            row()
                .w_full()
                .h(32.0)
                .px(9.0)
                .center_y()
                .radius(RADIUS)
                .fill(t.sunken)
                .border(1.0, t.border)
                .child(input),
        );
    }
    let (login, id) = (login.to_owned(), reward.id.clone());
    let empty = wants_text && hud.input.text.trim().is_empty();
    body.child(
        button(
            "reward-redeem",
            tr("common:pointsHudRedeem"),
            Look::Primary,
            t,
        )
        .off(hud.busy || empty)
        .on_press(move |s: &mut State| hud::redeem(s, &login, &id)),
    )
}

fn reward(
    s: &State,
    login: &str,
    reward: &ChannelPointsReward,
    balance: u64,
    hud: &Hud,
    t: &Theme,
) -> El {
    let why = hud::unavailable(reward, balance);
    let image = reward
        .image_url
        .as_deref()
        .and_then(|url| s.images.small(url, 28.0));
    let picture = match image {
        Some(image) => el()
            .size(28.0, 28.0)
            .pixels_fit(image.pixels(), SurfaceFit::Fit),
        None => row()
            .size(28.0, 28.0)
            .center()
            .child(line("◆", 15.0, BOLD, t.accent_light)),
    };
    let picture = picture.dim(if why.is_some() { 0.45 } else { 1.0 });
    let cost = format::thousands(reward.cost);
    let below = why.map_or_else(|| tf("common:pointsHudCost", &[("cost", &cost)]), reason);
    let (picked, id) = (
        hud.picked.as_deref() == Some(reward.id.as_str()),
        reward.id.clone(),
    );
    let owner = login.to_owned();
    let head = row()
        .key(format!("reward-{id}"))
        .role("button")
        .label(format!("{}, {below}", reward.title))
        .focusable(true)
        .press_on_return()
        .cursor(Cursor::Pointer)
        .focus_ring(2.0, -2.0, t.accent_light)
        .w_full()
        .min_h(44.0)
        .px(8.0)
        .py(6.0)
        .gap(9.0)
        .center_y()
        .radius(RADIUS)
        .hover_fill(t.hover)
        .child(picture)
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .child(line(reward.title.as_str(), 13.0, SEMIBOLD, t.text))
                .child(line(below, 11.5, REGULAR, t.muted)),
        )
        .children(why.map(|_| line(cost, 12.0, MEDIUM, t.muted).shrink()))
        .off(why.is_none() && hud.busy && !picked)
        .on_press(move |s: &mut State| hud::pick(s, &owner, &id));
    // Its price stays readable: it is what people save for.
    let head = if why.is_some() {
        head.disabled(true).cursor(Cursor::Default)
    } else {
        head
    };
    col()
        .w_full()
        .radius(RADIUS)
        .fill(if picked { t.sunken } else { Color::TRANSPARENT })
        .child(head)
        .children((picked && why.is_none()).then(|| prompt(login, reward, hud, t)))
}

fn catalog(s: &State, login: &str, hud: &Hud, area: Area, t: &Theme) -> El {
    let known = s.points.known.get(login);
    let balance = known.map_or(0, |points| points.balance);
    let rewards = known
        .map(|points| hud::sorted(&points.rewards, balance))
        .unwrap_or_default();
    let mut list = col().w_full().gap(2.0).px(6.0).pb(8.0);
    if rewards.is_empty() {
        list = list.child(paragraph(tr("common:pointsHudEmpty"), 12.5, t.muted).px(6.0));
    }
    let rows = rewards
        .into_iter()
        .map(|one| reward(s, login, one, balance, hud, t));
    placed(col(), area)
        .key("catalog")
        .role("dialog")
        .label(tf("common:pointsHudCatalogTitle", &[("channel", login)]))
        .radius(CARD)
        .fill(t.bg)
        .border(1.0, t.border_strong)
        .child(
            line(
                tf("common:pointsHudCatalogTitle", &[("channel", login)]),
                13.0,
                BOLD,
                t.text,
            )
            .role("heading")
            .px(12.0)
            .py(9.0),
        )
        .children(hud.error.as_deref().map(|error| {
            paragraph(error, 12.0, t.danger_text)
                .role("alert")
                .px(12.0)
                .pb(6.0)
        }))
        .child(with_scroll_bar(
            col()
                .key("rewards")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec {
                    stick_bottom: false,
                })
                .child(list.children(rows)),
            t,
        ))
}

/// One window per player; its label says whose.
pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let login = cx.window_key().and_then(hud::login_of).unwrap_or_default();
    overlay(s, login)
}

fn overlay(s: &State, login: &str) -> El {
    // Over video, so always dark.
    let theme = Theme::resolve(ThemeMode::Dark, true);
    let root = el().w_full().h_full();
    let Some((hud, (at, list))) = s.huds.get(login).and_then(|hud| Some((hud, hud.areas()?)))
    else {
        return root;
    };
    root.child(chip(s, login, hud, at, &theme))
        .children(list.map(|list| catalog(s, login, hud, list, &theme)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::scenes;

    fn runtime(open: bool) -> rune::Runtime<State> {
        let mut state = State::default();
        scenes::hud(&mut state, open);
        let view = |s: &State, _: &mut Cx<State>| overlay(s, "streamer1");
        let mut rt = rune::Runtime::new(state, view, (280.0, 420.0), rune::Env::new(true, 1.0));
        rt.frame(0.0);
        rt
    }

    #[test]
    fn a_reward_that_asks_opens_its_prompt_first() {
        let mut rt = runtime(true);
        assert!(rt.find("reward-redeem").is_none());
        rt.click("reward-say-hello");
        rt.frame(0.1);
        assert!(rt.find("reward-redeem").is_some());
        assert!(rt.find("reward-text").is_some());
        // Nothing typed yet.
        rt.click("reward-redeem");
        assert!(!rt.state.huds.get("streamer1").unwrap().busy);
    }

    #[test]
    fn a_reward_that_costs_too_much_cannot_be_picked() {
        let mut rt = runtime(true);
        rt.click("reward-pick-the-next-game");
        assert!(!rt.state.huds.get("streamer1").unwrap().busy);
    }

    #[test]
    fn the_closed_chip_shows_only_the_balance() {
        let rt = runtime(false);
        assert!(rt.find("chip").is_some());
        assert!(rt.find("catalog").is_none());
    }
}
