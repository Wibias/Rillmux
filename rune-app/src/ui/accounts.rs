//! The website and bonus-claims sessions: their chips and panels.

use rune::{col, el, row, secret_input, El, Tx};

use super::components::*;
use crate::connections;
use crate::i18n::{t as tr, tf};
use crate::state::State;
use crate::theme::Theme;

/// Panels by the key of the button that opens them. The title bar and the
/// About page each have their own.
const WEBSITE: [&str; 2] = ["website-chip", "website-manage"];
const CLAIMS: [&str; 2] = ["claims-chip", "claims-manage"];

pub fn device_code(s: &State, code: &str, t: &Theme) -> El {
    let label = tf("common:copyCode", &[("code", code)]);
    let shown = if s.code_copied {
        tr("common:codeCopied")
    } else {
        code
    };
    let text = code.to_owned();
    button("device-code", shown, Look::Secondary, t)
        .label(label)
        .w_full()
        .on_press(move |s: &mut State, tx: &mut Tx| {
            tx.copy(text.clone());
            s.show_code_copied();
        })
}

/// Only ever toggles its panel. Connecting and removing are buttons inside.
fn chip(s: &State, key: &'static str, connected: bool, label: &str, t: &Theme) -> El {
    let dot = el().size(9.0, 9.0).radius(4.5);
    let dot = if connected {
        dot.fill(t.success)
    } else {
        dot.border(1.0, t.faint)
    };
    row()
        .key(key)
        .role("button")
        .label(label)
        .focusable(true)
        .press_on_return()
        .cursor(rune::Cursor::Pointer)
        .focus_ring(2.0, 1.0, t.accent_light)
        .h(27.0)
        .px(9.6)
        .gap(7.0)
        .center_y()
        .radius(4.0)
        .fill(if s.open_panel == Some(key) {
            t.hover
        } else {
            t.elevated
        })
        .hover_fill(t.hover)
        .border(1.0, t.border)
        .child(dot)
        .child(line(label, 12.5, SEMIBOLD, t.text).a11y_hidden())
        .on_press(move |s: &mut State| toggle_panel(s, key))
}

fn both(s: &State, place: usize, t: &Theme) -> El {
    let (web, claims) = (s.connections.web_ready(), s.connections.claims_ready());
    let web_label = if web {
        "common:playbackAuthConnected"
    } else {
        "common:playbackAuthSetup"
    };
    let claims_label = if claims {
        "common:bonusClaimsConnected"
    } else {
        "common:bonusClaimsSetup"
    };
    row()
        .gap(8.0)
        .center_y()
        .child(chip(s, WEBSITE[place], web, tr(web_label), t))
        .child(chip(s, CLAIMS[place], claims, tr(claims_label), t))
}

/// The pair in the title bar.
pub fn chips(s: &State, t: &Theme) -> El {
    both(s, 0, t).mr(10.0)
}

/// The pair on the About page and in the setup wizard.
pub fn manage(s: &State, t: &Theme) -> El {
    both(s, 1, t)
}

/// The open panel, if it is one of these.
pub fn panel(s: &State, t: &Theme) -> Option<El> {
    let open = s.open_panel?;
    let content = if WEBSITE.contains(&open) {
        website(s, t)
    } else if CLAIMS.contains(&open) {
        claims(s, t)
    } else {
        return None;
    };
    Some(popover(open, 384.0, t, content))
}

fn website(s: &State, t: &Theme) -> El {
    let connections = &s.connections;
    let ready = connections.web_ready();
    let state = match &connections.web {
        None => tr("common:playbackAuthChecking"),
        Some(Err(error)) => error,
        Some(Ok(_)) if ready => tr("common:playbackAuthConnected"),
        Some(Ok(status)) if status.configured => tr("routes:connectionsNeedsRepair"),
        Some(Ok(_)) => tr("routes:connectionsNotConnected"),
    };
    let busy = connections.web_busy;
    let body = col()
        .gap(10.4)
        .child(line(tr("common:playbackAuthTitle"), 14.0, BOLD, t.text).role("heading"))
        .child(paragraph(state, 13.0, t.muted));
    let body = if ready {
        let status = connections.web.as_ref().and_then(|web| web.as_ref().ok());
        let login = status.and_then(|status| status.login.as_deref());
        let login = login.unwrap_or(tr("common:playbackAuthCurrentAccount"));
        let label = if busy {
            "common:playbackAuthRemoving"
        } else {
            "common:playbackAuthRemove"
        };
        body.child(paragraph(
            tf("common:playbackAuthConnectedHint", &[("login", login)]),
            13.0,
            t.muted,
        ))
        .child(
            button("website-remove", tr(label), Look::Secondary, t)
                .off(busy)
                .on_press(connections::clear_token),
        )
    } else {
        let label = if busy {
            "common:playbackAuthSaving"
        } else {
            "common:playbackAuthSave"
        };
        let input = secret_input(&connections.token, style(13.6, REGULAR))
            .key("website-token")
            .label(tr("common:playbackAuthToken"))
            .color(t.text)
            .grow(1.0)
            .min_w(0.0)
            .no_focus_ring()
            .on_secret_edit(|s: &mut State| &mut s.connections.token)
            .on_submit(|s: &mut State, _: &mut Tx| connections::save_token(s));
        body.child(paragraph(
            tr("common:playbackAuthExplanation"),
            13.0,
            t.muted,
        ))
        .child(
            el().w_full()
                .padding(9.6)
                .radius(4.0)
                .fill(t.elevated.mix(t.danger, 0.09))
                .border(1.0, t.border.mix(t.danger, 0.45))
                .child(paragraph(tr("common:playbackAuthWarning"), 12.0, t.text)),
        )
        .child(line(tr("common:playbackAuthToken"), 12.5, SEMIBOLD, t.text).a11y_hidden())
        .child(
            row()
                .w_full()
                .h(36.0)
                .px(11.0)
                .center_y()
                .radius(4.0)
                .fill(t.sunken)
                .border(1.0, t.border)
                .child(input),
        )
        .child(
            button("website-save", tr(label), Look::Primary, t)
                .off(busy || connections.token.is_empty())
                .on_press(connections::save_token),
        )
    };
    body.children(
        connections
            .web_error
            .as_deref()
            .map(|error| paragraph(error, 12.5, t.danger)),
    )
}

fn claims(s: &State, t: &Theme) -> El {
    let connections = &s.connections;
    let busy = connections.claims_busy;
    let body = col()
        .gap(10.4)
        .child(line(tr("common:bonusClaimsTitle"), 14.0, BOLD, t.text).role("heading"));
    let body = if let Some(device) = &connections.device {
        body.child(paragraph(
            tr("common:bonusClaimsDevicePrompt"),
            13.0,
            t.muted,
        ))
        .child(device_code(s, &device.user_code, t))
        .child(
            button("claims-cancel", tr("common:cancel"), Look::Secondary, t)
                .on_press(connections::cancel_claims),
        )
    } else if connections.claims_ready() {
        let status = connections
            .claims
            .as_ref()
            .and_then(|claims| claims.as_ref().ok());
        let login = status.and_then(|status| status.login.as_deref());
        let login = login.unwrap_or(tr("common:playbackAuthCurrentAccount"));
        let label = if busy {
            "common:bonusClaimsRemoving"
        } else {
            "common:bonusClaimsRemove"
        };
        body.child(paragraph(
            tf("common:bonusClaimsConnectedHint", &[("login", login)]),
            13.0,
            t.muted,
        ))
        .child(
            button("claims-remove", tr(label), Look::Secondary, t)
                .off(busy)
                .on_press(connections::clear_claims),
        )
    } else {
        let label = if busy {
            "common:bonusClaimsConnecting"
        } else {
            "common:bonusClaimsConnect"
        };
        body.child(paragraph(
            tr("common:bonusClaimsExplanation"),
            13.0,
            t.muted,
        ))
        .child(
            button("claims-connect", tr(label), Look::Primary, t)
                .off(busy)
                .on_press(connections::connect_claims),
        )
    };
    body.children(
        connections
            .claims_error
            .as_deref()
            .map(|error| paragraph(error, 12.5, t.danger)),
    )
}
