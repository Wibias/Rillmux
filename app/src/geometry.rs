//! Where overlay windows go, in physical screen pixels. Port of
//! `src/lib/streaming/{pointsHud,pollOverlay}`, with sizes scaled per monitor.

use crate::settings::HudOffset;
use crate::streaming::{overlay_rects_overlap, OverlayRect};

pub const CHIP_HEIGHT: f64 = 36.0;
const CHIP_WIDTH: (f64, f64) = (120.0, 220.0);
const INSET: f64 = 16.0;
const PAD: f64 = 8.0;
const CATALOG: (f64, f64) = (280.0, 360.0);
/// Movement under this is a click.
const DRAG_THRESHOLD: f64 = 6.0;

const POLL: (f64, f64) = (360.0, 340.0);
const POLL_MIN: (f64, f64) = (200.0, 160.0);
const POLL_INSET: f64 = 12.0;

/// A player window and what the chip has to avoid there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub player: OverlayRect,
    /// The player's own minimize, maximize, and close buttons.
    pub caption: Option<OverlayRect>,
    /// Physical pixels per logical pixel on that monitor.
    pub scale: f64,
}

impl Place {
    fn px(&self, logical: f64) -> i32 {
        (logical * self.scale).round() as i32
    }
}

/// `rect`, moved as little as needed to stay `pad` inside `outer`.
fn keep_inside(outer: OverlayRect, rect: OverlayRect, pad: i32) -> OverlayRect {
    let along = |start: i32, length: i32, at: i32, size: i32| {
        let min = start + pad;
        at.clamp(min, (start + length - size - pad).max(min))
    };
    OverlayRect {
        x: along(outer.x, outer.width, rect.x, rect.width),
        y: along(outer.y, outer.height, rect.y, rect.height),
        ..rect
    }
}

/// The chip at its saved offset, or at the default spot: the top edge, left of
/// the caption buttons. It never covers those. `width` is what its text needs,
/// in logical pixels.
pub fn chip(place: &Place, offset: Option<HudOffset>, width: f64) -> OverlayRect {
    let Place { player, .. } = *place;
    let (pad, inset) = (place.px(PAD), place.px(INSET));
    let width = place.px(width.clamp(CHIP_WIDTH.0, CHIP_WIDTH.1));
    let width = width.min(player.width - pad * 2).max(1);
    let height = place.px(CHIP_HEIGHT).min(player.height - pad * 2).max(1);
    let at = |x, y| OverlayRect {
        x,
        y,
        width,
        height,
    };
    let caption = place
        .caption
        .filter(|caption| overlay_rects_overlap(*caption, player));
    let right = caption.map_or(player.x + player.width, |caption| caption.x);
    let last = player.x + player.width - width - inset;
    let beside = (right - width - inset).min(last).max(player.x + inset);
    let covers = |chip| caption.filter(|caption| overlay_rects_overlap(*caption, chip));
    // A narrow player has no room beside the buttons, only below them.
    let clear = |chip: OverlayRect| match covers(chip) {
        Some(caption) => {
            let y = caption.y + caption.height + pad;
            keep_inside(player, OverlayRect { y, ..chip }, pad)
        }
        None => chip,
    };
    let Some(offset) = offset else {
        return clear(keep_inside(player, at(beside, player.y + inset), pad));
    };
    let x = player.x + (offset.x * f64::from(player.width)).round() as i32;
    let y = player.y + (offset.y * f64::from(player.height)).round() as i32;
    let chip = keep_inside(player, at(x, y), pad);
    if covers(chip).is_some() {
        return clear(OverlayRect { x: beside, ..chip });
    }
    chip
}

/// The offset that puts the chip where it is now.
pub fn offset_of(player: OverlayRect, chip: OverlayRect) -> HudOffset {
    let share = |from: i32, at: i32, length: i32| {
        (f64::from(at - from) / f64::from(length.max(1))).clamp(0.0, 1.0)
    };
    HudOffset {
        x: share(player.x, chip.x, player.width),
        y: share(player.y, chip.y, player.height),
    }
}

/// The chip after the pointer moved by `(dx, dy)`.
pub fn dragged(place: &Place, chip: OverlayRect, (dx, dy): (i32, i32)) -> OverlayRect {
    let moved = OverlayRect {
        x: chip.x + dx,
        y: chip.y + dy,
        ..chip
    };
    keep_inside(place.player, moved, place.px(PAD))
}

pub fn is_drag(place: &Place, (dx, dy): (i32, i32)) -> bool {
    f64::from(dx).hypot(f64::from(dy)) > DRAG_THRESHOLD * place.scale
}

/// The rewards list: below the chip and right-aligned with it, if that fits.
pub fn catalog(place: &Place, chip: OverlayRect) -> OverlayRect {
    let Place { player, .. } = *place;
    let pad = place.px(PAD);
    let width = place.px(CATALOG.0).min(player.width - pad * 2).max(1);
    let height = place.px(CATALOG.1).min(player.height - pad * 2).max(1);
    let left = chip.x + chip.width - width;
    let below = chip.y + chip.height;
    let fits_below = below + height <= player.y + player.height - pad;
    let list = OverlayRect {
        x: if left >= player.x + pad { left } else { chip.x },
        y: if fits_below { below } else { chip.y - height },
        width,
        height,
    };
    keep_inside(player, list, pad)
}

/// The poll window: the lower left corner of the chat at `host`.
pub fn poll(host: OverlayRect, scale: f64) -> OverlayRect {
    let px = |logical: f64| (logical * scale).round() as i32;
    let inset = px(POLL_INSET);
    let width = (host.width - inset * 2).min(px(POLL.0)).max(px(POLL_MIN.0));
    let height = (host.height - inset * 2)
        .min(px(POLL.1))
        .max(px(POLL_MIN.1));
    OverlayRect {
        x: host.x + inset,
        y: host.y + host.height - height - inset,
        width,
        height,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn rect(x: i32, y: i32, width: i32, height: i32) -> OverlayRect {
        OverlayRect {
            x,
            y,
            width,
            height,
        }
    }

    fn place(caption: Option<OverlayRect>) -> Place {
        Place {
            player: rect(100, 50, 1280, 720),
            caption,
            scale: 1.0,
        }
    }

    #[test]
    fn the_default_spot_is_left_of_the_caption_buttons() {
        let caption = rect(1240, 50, 140, 32);
        assert_eq!(
            chip(&place(Some(caption)), None, 150.0),
            rect(1074, 66, 150, 36)
        );
        // Buttons on another monitor do not matter.
        let elsewhere = rect(-500, 0, 140, 32);
        assert_eq!(
            chip(&place(Some(elsewhere)), None, 150.0),
            rect(1214, 66, 150, 36)
        );
    }

    #[test]
    fn an_offset_survives_the_round_trip_and_follows_the_player() {
        let here = place(None);
        let offset = HudOffset { x: 0.5, y: 0.25 };
        let first = chip(&here, Some(offset), 120.0);
        assert_eq!(first, rect(740, 230, 120, 36));
        assert_eq!(offset_of(here.player, first), offset);
        let moved = Place {
            player: rect(-1280, 0, 640, 360),
            ..here
        };
        assert_eq!(chip(&moved, Some(offset), 120.0), rect(-960, 90, 120, 36));
    }

    #[test]
    fn a_chip_dropped_on_the_caption_buttons_moves_beside_them() {
        let here = place(Some(rect(1240, 50, 140, 32)));
        let dropped = |x, y| {
            let offset = offset_of(here.player, rect(x, y, 120, 36));
            chip(&here, Some(offset), 120.0)
        };
        assert_eq!(dropped(1250, 58), rect(1104, 58, 120, 36));
        // Below them it stays where it was put.
        assert_eq!(dropped(1250, 90), rect(1250, 90, 120, 36));
    }

    #[test]
    fn a_narrow_player_puts_the_chip_below_the_caption_buttons() {
        let here = Place {
            player: rect(0, 0, 300, 200),
            ..place(Some(rect(162, 0, 138, 38)))
        };
        let below = rect(16, 46, 220, 36);
        assert_eq!(chip(&here, None, 220.0), below);
        let dropped = offset_of(here.player, rect(60, 8, 220, 36));
        assert_eq!(chip(&here, Some(dropped), 220.0), below);
    }

    #[test]
    fn dragging_stops_at_the_edge_of_the_video() {
        let here = place(None);
        let start = chip(&here, None, 120.0);
        assert_eq!(
            dragged(&here, start, (5000, -5000)),
            rect(1252, 58, 120, 36)
        );
        assert!(!is_drag(&here, (4, 4)));
        assert!(is_drag(&here, (0, 7)));
    }

    #[test]
    fn the_rewards_open_upwards_near_the_bottom() {
        let here = place(None);
        let top = chip(&here, None, 120.0);
        assert_eq!(catalog(&here, top).y, top.y + top.height);
        let bottom = chip(&here, Some(HudOffset { x: 0.0, y: 1.0 }), 120.0);
        let list = catalog(&here, bottom);
        assert_eq!((list.x, list.y + list.height), (bottom.x, bottom.y));
    }

    #[test]
    fn sizes_follow_the_monitor_scale() {
        let here = Place {
            scale: 1.5,
            ..place(None)
        };
        let chip = chip(&here, None, 120.0);
        assert_eq!((chip.width, chip.height), (180, 54));
    }

    #[test]
    fn a_tiny_player_never_gets_a_negative_size() {
        let here = Place {
            player: rect(0, 0, 10, 10),
            ..place(None)
        };
        let chip = chip(&here, None, 200.0);
        assert_eq!((chip.width, chip.height), (1, 1));
    }

    #[test]
    fn a_poll_sits_in_the_lower_left_of_the_chat() {
        assert_eq!(
            poll(rect(1000, 0, 400, 1000), 1.0),
            rect(1012, 648, 360, 340)
        );
        assert_eq!(poll(rect(0, 0, 300, 300), 1.0), rect(12, 12, 276, 276));
    }
}
