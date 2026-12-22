//! The Channel Points chip on each player: where it is, dragging it, and the
//! rewards list. Port of `channelPointsHud`; its look is in `ui/hud.rs`.

use std::collections::HashMap;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::{Duration, Instant};

use rune::{Phase, TextEdit, WindowHandle};

use crate::channel_points::ChannelPointsReward;
use crate::geometry::{self, Place};
use crate::host::{self, AppHandle};
use crate::state::State;
use crate::streaming::{self, OverlayRect};
use crate::{format, overlay_window, points};

const LABEL: &str = "points-hud-";
const MAX_WINDOWS: usize = 8;
/// How often a player's position is read while it moves, and at rest.
const MOVING: Duration = Duration::from_millis(250);
const RESTING: Duration = Duration::from_millis(1000);
const RESTING_AFTER: u32 = 4;
/// A player window may vanish briefly while its stream reloads.
const MISSING_GRACE: Duration = Duration::from_secs(8);

struct Drag {
    pointer: (i32, i32),
    chip: OverlayRect,
    moved: bool,
}

#[derive(Default)]
pub struct Hud {
    window: Option<WindowHandle>,
    place: Option<Place>,
    drag: Option<Drag>,
    /// The chip and, when open, the rewards list, on screen.
    areas: Option<(OverlayRect, Option<OverlayRect>)>,
    pub open: bool,
    /// The reward whose prompt is shown.
    pub picked: Option<String>,
    pub input: TextEdit,
    pub busy: bool,
    pub error: Option<String>,
}

/// An area inside the overlay window, in logical pixels.
pub type Area = [f32; 4];

impl Hud {
    fn window_rect(&self) -> Option<OverlayRect> {
        let (chip, list) = self.areas?;
        Some(list.map_or(chip, |list| streaming::union_overlay_rect(chip, list)))
    }

    /// Where the chip and the open list are inside the window.
    pub fn areas(&self) -> Option<(Area, Option<Area>)> {
        let (chip, list) = self.areas?;
        let (window, scale) = (self.window_rect()?, self.place?.scale);
        let logical = |physical: i32| (f64::from(physical) / scale) as f32;
        let area = |rect: OverlayRect| {
            [
                logical(rect.x - window.x),
                logical(rect.y - window.y),
                logical(rect.width),
                logical(rect.height),
            ]
        };
        Some((area(chip), list.map(area)))
    }

    pub fn dragging(&self) -> bool {
        self.drag.as_ref().is_some_and(|drag| drag.moved)
    }

    fn close_list(&mut self) {
        self.open = false;
        self.picked = None;
        self.error = None;
    }
}

enum Watch {
    Channels(Vec<String>),
    /// A player just moved.
    Now,
}

#[derive(Default)]
pub struct Huds {
    by_login: HashMap<String, Hud>,
    watched: Vec<String>,
    sampler: Option<mpsc::Sender<Watch>>,
}

impl Huds {
    pub fn get(&self, login: &str) -> Option<&Hud> {
        self.by_login.get(login)
    }

    pub fn get_mut(&mut self, login: &str) -> Option<&mut Hud> {
        self.by_login.get_mut(login)
    }

    /// Several chips are open, so each says whose it is.
    pub fn named(&self) -> bool {
        self.watched.len() > 1
    }

    pub fn start(&mut self, app: &AppHandle) {
        let (sender, receiver) = mpsc::channel();
        let app = app.clone();
        let thread = std::thread::Builder::new().name("rillmux-hud".into());
        if thread
            .spawn(move || follow_players(&app, &receiver))
            .is_ok()
        {
            self.sampler = Some(sender);
        }
    }

    pub fn nudge(&self) {
        if let Some(sampler) = self.sampler.as_ref().filter(|_| !self.watched.is_empty()) {
            let _ = sampler.send(Watch::Now);
        }
    }

    #[cfg(debug_assertions)]
    pub fn sample(login: &str, open: bool, chip_width: f64) -> Self {
        let player = OverlayRect {
            x: 0,
            y: 0,
            width: 640,
            height: 480,
        };
        let place = Place {
            player,
            caption: None,
            scale: 1.0,
        };
        let chip = geometry::chip(&place, None, chip_width);
        let hud = Hud {
            place: Some(place),
            areas: Some((chip, open.then(|| geometry::catalog(&place, chip)))),
            open,
            ..Hud::default()
        };
        Self {
            by_login: HashMap::from([(login.to_owned(), hud)]),
            ..Self::default()
        }
    }
}

pub fn label(login: &str) -> String {
    format!("{LABEL}{login}")
}

pub fn login_of(label: &str) -> Option<&str> {
    label.strip_prefix(LABEL)
}

/// Report where the watched players are whenever that changes.
fn follow_players(app: &AppHandle, messages: &mpsc::Receiver<Watch>) {
    let mut channels: Vec<String> = Vec::new();
    let mut known: HashMap<String, (Option<Place>, Instant)> = HashMap::new();
    let mut still = 0;
    loop {
        let message = if channels.is_empty() {
            messages.recv().map_err(|_| RecvTimeoutError::Disconnected)
        } else {
            messages.recv_timeout(if still < RESTING_AFTER {
                MOVING
            } else {
                RESTING
            })
        };
        match message {
            Err(RecvTimeoutError::Disconnected) => return,
            Err(RecvTimeoutError::Timeout) => {}
            Ok(message) => {
                still = 0;
                // A moving player nudges many times a second.
                for message in std::iter::once(message).chain(messages.try_iter()) {
                    if let Watch::Channels(wanted) = message {
                        known.retain(|login, _| wanted.contains(login));
                        channels = wanted;
                    }
                }
            }
        }
        let mut changed = Vec::new();
        for login in &channels {
            streaming::restack_hud_above_player(app, &label(login));
            let found = streaming::channel_points_hud_placement(login);
            let missing = found.is_none();
            let place = found.filter(|found| !found.hidden).map(|found| Place {
                player: found.player,
                caption: found.caption_avoid,
                scale: host::scale_at(found.player),
            });
            let now = Instant::now();
            match known.get_mut(login) {
                Some((Some(_), seen)) if missing && seen.elapsed() < MISSING_GRACE => continue,
                Some((last, seen)) => {
                    if !missing {
                        *seen = now;
                    }
                    if *last == place {
                        continue;
                    }
                    *last = place;
                }
                None => {
                    known.insert(login.clone(), (place, now));
                }
            }
            changed.push((login.clone(), place));
        }
        if changed.is_empty() {
            still += 1;
            continue;
        }
        still = 0;
        app.ui().update(move |state, _| {
            for (login, place) in changed {
                placed(state, &login, place);
            }
        });
    }
}

/// Once a second: one chip per open stream, or none.
pub fn sync(state: &mut State) {
    let mut wanted = Vec::new();
    if state.settings.streaming.channel_points_hud && points::enabled(state) {
        wanted = state.watching.running();
        wanted.truncate(MAX_WINDOWS);
    }
    let huds = &mut state.huds;
    if huds.watched == wanted {
        return;
    }
    let gone: Vec<_> = huds
        .by_login
        .keys()
        .filter(|login| !wanted.contains(login))
        .cloned()
        .collect();
    huds.watched.clone_from(&wanted);
    if let Some(sampler) = &huds.sampler {
        let _ = sampler.send(Watch::Channels(wanted));
    }
    for login in gone {
        remove(state, &login);
    }
    layout_all(state);
}

fn remove(state: &mut State, login: &str) {
    let window = state.huds.by_login.remove(login).and_then(|hud| hud.window);
    if let (Some(app), Some(window)) = (&state.app, window) {
        overlay_window::close(app, &label(login), &window);
    }
}

fn placed(state: &mut State, login: &str, place: Option<Place>) {
    // Unwatched while the report was on its way.
    if !state.huds.watched.iter().any(|watched| watched == login) {
        return;
    }
    let Some(place) = place else {
        remove(state, login);
        return;
    };
    state
        .huds
        .by_login
        .entry(login.to_owned())
        .or_default()
        .place = Some(place);
    layout(state, login);
}

/// Roughly what the chip's text needs, in logical pixels.
pub fn chip_width(state: &State, login: &str) -> f64 {
    let balance = state
        .points
        .known
        .get(login)
        .map_or(0, |points| points.balance);
    let mut width = 48.0 + format::thousands(balance).len() as f64 * 8.0;
    if state.huds.named() {
        width += (login.len() as f64 * 6.6).min(104.0) + 7.0;
    }
    if state.points.flashes(login) {
        width += 32.0;
    }
    width
}

pub fn layout_all(state: &mut State) {
    let logins: Vec<_> = state.huds.by_login.keys().cloned().collect();
    for login in logins {
        layout(state, &login);
    }
}

/// Put the window where the chip and its list belong now.
pub fn layout(state: &mut State, login: &str) {
    let width = chip_width(state, login);
    let offset = state.settings.streaming.channel_points_hud_offset;
    let Some(app) = state.app.clone() else { return };
    let Some(hud) = state.huds.by_login.get_mut(login) else {
        return;
    };
    let Some(place) = hud.place.filter(|_| hud.drag.is_none()) else {
        return;
    };
    let before = hud.window_rect();
    let chip = geometry::chip(&place, offset, width);
    hud.areas = Some((chip, hud.open.then(|| geometry::catalog(&place, chip))));
    let Some(rect) = hud.window_rect() else {
        return;
    };
    let label = label(login);
    match hud.window.as_ref().filter(|window| !window.is_closed()) {
        Some(_) if before == Some(rect) => {}
        Some(_) => {
            streaming::place_hud_overlay(
                &app,
                &label,
                rect.x,
                rect.y,
                rect.width,
                rect.height,
                true,
            );
        }
        None => {
            let view = crate::ui::hud::view;
            let title = "Channel Points";
            hud.window = Some(overlay_window::open(
                &app,
                &label,
                title,
                rect,
                place.scale,
                false,
                view,
            ));
        }
    }
}

/// Dragging moves the chip; a press without movement opens or closes the list.
pub fn drag(state: &mut State, login: &str, phase: Phase, cancelled: bool) {
    let Some(pointer) = host::cursor() else {
        return;
    };
    let Some(hud) = state.huds.get_mut(login) else {
        return;
    };
    let (Some(place), Some((chip, _))) = (hud.place, hud.areas) else {
        return;
    };
    if phase == Phase::Down {
        hud.drag = Some(Drag {
            pointer,
            chip,
            moved: false,
        });
        return;
    }
    let Some(drag) = &mut hud.drag else { return };
    let by = (pointer.0 - drag.pointer.0, pointer.1 - drag.pointer.1);
    if !drag.moved && geometry::is_drag(&place, by) {
        drag.moved = true;
        if hud.open {
            // Shrink the window to the chip before it moves.
            let start = hud.drag.take();
            hud.close_list();
            layout(state, login);
            let Some(hud) = state.huds.get_mut(login) else {
                return;
            };
            hud.drag = start;
        }
    }
    let Some(hud) = state.huds.get_mut(login) else {
        return;
    };
    let Some(drag) = &hud.drag else { return };
    let (moved, to) = (drag.moved, geometry::dragged(&place, drag.chip, by));
    if phase == Phase::Move {
        if moved && !cancelled {
            hud.areas = Some((to, None));
            if let Some(window) = &hud.window {
                window.set_position((to.x, to.y));
            }
        }
        return;
    }
    hud.drag = None;
    if cancelled {
        layout(state, login);
    } else if moved {
        let offset = geometry::offset_of(place.player, to);
        state.edit_settings(|settings| {
            settings.streaming.channel_points_hud_offset = Some(offset);
        });
    } else {
        toggle(state, login);
    }
}

pub fn toggle(state: &mut State, login: &str) {
    if let Some(hud) = state.huds.get_mut(login) {
        if hud.open {
            hud.close_list();
        } else {
            hud.open = true;
        }
        layout(state, login);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unavailable {
    Disabled,
    Paused,
    OutOfStock,
    Cooldown(u64),
    NotEnough,
}

pub fn unavailable(reward: &ChannelPointsReward, balance: u64) -> Option<Unavailable> {
    match reward {
        _ if !reward.is_enabled => Some(Unavailable::Disabled),
        _ if reward.is_paused => Some(Unavailable::Paused),
        _ if !reward.in_stock => Some(Unavailable::OutOfStock),
        _ if reward.cooldown_seconds > 0 => Some(Unavailable::Cooldown(reward.cooldown_seconds)),
        _ if reward.cost > balance => Some(Unavailable::NotEnough),
        _ => None,
    }
}

/// Redeemable ones first, each group by cost.
pub fn sorted(rewards: &[ChannelPointsReward], balance: u64) -> Vec<&ChannelPointsReward> {
    let mut sorted: Vec<_> = rewards.iter().collect();
    sorted.sort_by_key(|reward| (unavailable(reward, balance).is_some(), reward.cost));
    sorted
}

/// Whether Twitch explains the reward or asks for a message first.
pub fn asks(reward: &ChannelPointsReward) -> bool {
    let explained = reward
        .prompt
        .as_ref()
        .is_some_and(|prompt| !prompt.trim().is_empty());
    reward.is_user_input_required || explained
}

/// A click on a reward: redeem it, or first show what it asks.
pub fn pick(state: &mut State, login: &str, id: &str) {
    let rewards = state.points.known.get(login).map(|points| &points.rewards);
    let Some(reward) = rewards.and_then(|all| all.iter().find(|reward| reward.id == id)) else {
        return;
    };
    let asks = asks(reward);
    let Some(hud) = state.huds.get_mut(login) else {
        return;
    };
    hud.error = None;
    if !asks {
        redeem(state, login, id);
    } else if hud.picked.as_deref() == Some(id) {
        hud.picked = None;
    } else {
        hud.picked = Some(id.to_owned());
        hud.input = TextEdit::new("");
    }
}

pub fn redeem(state: &mut State, login: &str, id: &str) {
    let rewards = state.points.known.get(login).map(|points| &points.rewards);
    let wants_text = rewards
        .and_then(|all| all.iter().find(|reward| reward.id == id))
        .is_some_and(|reward| reward.is_user_input_required);
    let Some(hud) = state.huds.get_mut(login) else {
        return;
    };
    let text = hud.input.text.trim().to_owned();
    if hud.busy || (wants_text && text.is_empty()) {
        return;
    }
    hud.busy = true;
    points::redeem(state, login, id.to_owned(), wants_text.then_some(text));
}

pub fn redeemed(state: &mut State, login: &str, error: Option<String>) {
    if let Some(hud) = state.huds.get_mut(login) {
        hud.busy = false;
        if error.is_none() {
            hud.picked = None;
        }
        hud.error = error;
    }
    layout(state, login);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reward(id: &str, cost: u64) -> ChannelPointsReward {
        ChannelPointsReward {
            id: id.into(),
            title: id.into(),
            cost,
            image_url: None,
            is_paused: false,
            in_stock: true,
            is_enabled: true,
            is_user_input_required: false,
            prompt: None,
            cooldown_seconds: 0,
        }
    }

    #[test]
    fn redeemable_rewards_come_first_and_cheap_before_dear() {
        let paused = ChannelPointsReward {
            is_paused: true,
            ..reward("paused", 1)
        };
        let rewards = [
            reward("dear", 900),
            paused,
            reward("b", 200),
            reward("a", 100),
        ];
        let order: Vec<_> = sorted(&rewards, 500)
            .iter()
            .map(|r| r.id.as_str())
            .collect();
        assert_eq!(order, ["a", "b", "paused", "dear"]);
    }

    #[test]
    fn a_reward_with_a_prompt_asks_first() {
        assert!(!asks(&reward("a", 1)));
        assert!(!asks(&ChannelPointsReward {
            prompt: Some("  ".into()),
            ..reward("a", 1)
        }));
        assert!(asks(&ChannelPointsReward {
            prompt: Some("Be nice".into()),
            ..reward("a", 1)
        }));
    }

    #[test]
    fn a_message_reward_is_not_sent_empty() {
        let mut state = State::default();
        state.huds = Huds::sample("a", true, 120.0);
        let asks = ChannelPointsReward {
            is_user_input_required: true,
            ..reward("say", 1)
        };
        let snapshot = crate::ui::scenes::snapshot("a", 500, vec![asks]);
        state.points.receive("a", snapshot);
        pick(&mut state, "a", "say");
        assert_eq!(state.huds.get("a").unwrap().picked.as_deref(), Some("say"));
        redeem(&mut state, "a", "say");
        assert!(!state.huds.get("a").unwrap().busy);
    }
}
