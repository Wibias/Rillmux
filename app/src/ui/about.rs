//! Version, connections, and the check for installed tools.

use rune::{col, el, row, Color, Cursor, El, Family, Tx};

use super::components::*;
use super::{accounts, search::section};
use crate::connections::{self, Install};
use crate::doctor::{Package, ToolStatus};
use crate::eventsub::EventSubConnectionState as Raids;
use crate::i18n::{t as tr, tf};
use crate::points;
use crate::state::State;
use crate::theme::Theme;
use crate::updates::{self, Phase};

fn card(t: &Theme) -> El {
    col()
        .w_full()
        .max_w(760.0)
        .padding(16.0)
        .gap(12.0)
        .radius(CARD)
        .fill(t.elevated)
        .border(1.0, t.border)
}

enum Tone {
    Ok,
    Pending,
    Warning,
    Off,
    Error,
}

fn connection(label: &str, tone: Tone, text: String, t: &Theme) -> El {
    let color = match tone {
        Tone::Ok => t.success,
        Tone::Pending => t.accent_light,
        Tone::Warning => Color::srgb(0xf5a623),
        Tone::Off => t.faint,
        Tone::Error => t.danger_text,
    };
    row()
        .w_full()
        .py(9.6)
        .gap(12.0)
        .items_start()
        .border_sides([1.0, 0.0, 0.0, 0.0], t.border)
        .child(el().size(9.0, 9.0).mt(4.5).radius(4.5).fill(color))
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(2.0)
                .child(line(label, 13.6, SEMIBOLD, t.text))
                .child(paragraph(text, 12.8, t.muted)),
        )
}

fn account(s: &State) -> (Tone, String) {
    match &s.auth.session {
        _ if s.auth.loading => (Tone::Pending, tr("routes:connectionsChecking").into()),
        Some(session) if session.logged_in => {
            let name = session.display_name.as_ref().or(session.login.as_ref());
            let name = name.map_or("?", String::as_str);
            (
                Tone::Ok,
                tf("routes:connectionsAccountConnected", &[("name", name)]),
            )
        }
        _ if s.auth.error.is_some() => (Tone::Error, tr("routes:connectionsAccountError").into()),
        _ => (Tone::Off, tr("routes:connectionsNotConnected").into()),
    }
}

/// Status of a session that is `None` while it is being read.
fn session<T>(
    status: &Option<Result<T, String>>,
    read: impl FnOnce(&T) -> (Tone, String),
) -> (Tone, String) {
    match status {
        None => (Tone::Pending, tr("routes:connectionsChecking").into()),
        Some(Err(error)) => (Tone::Error, error.clone()),
        Some(Ok(status)) => read(status),
    }
}

fn connected(key: &str, login: Option<&str>) -> (Tone, String) {
    let account = login.unwrap_or(tr("routes:connectionsCurrentAccount"));
    (Tone::Ok, tf(key, &[("account", account)]))
}

fn connection_card(s: &State, t: &Theme) -> El {
    let off = || (Tone::Off, tr("routes:connectionsNotConnected").to_owned());
    let playback = session(&s.connections.web, |web| {
        if !web.configured {
            off()
        } else if !web.playback_ready {
            (Tone::Warning, tr("routes:connectionsNeedsRepair").into())
        } else {
            connected("routes:connectionsPlaybackReady", web.login.as_deref())
        }
    });
    let claims = session(&s.connections.claims, |claims| {
        if claims.configured {
            connected("routes:connectionsClaimConnected", claims.login.as_deref())
        } else {
            off()
        }
    });
    let raids = session(&s.connections.raids, |raids| match raids.state {
        _ if !raids.enabled => (Tone::Off, tr("routes:connectionsRaidsDisabled").into()),
        Raids::Connected => {
            let count = raids.watched_channels.to_string();
            (
                Tone::Ok,
                tf("routes:connectionsRaidsConnected", &[("count", &count)]),
            )
        }
        Raids::Retrying => {
            let reason = raids.last_error.unwrap_or("other");
            (
                Tone::Warning,
                tf("routes:connectionsRaidsRetrying", &[("reason", reason)]),
            )
        }
        Raids::Connecting => (
            Tone::Pending,
            tr("routes:connectionsRaidsConnecting").into(),
        ),
        Raids::Idle => (Tone::Off, tr("routes:connectionsRaidsIdle").into()),
    });
    let checking = s.connections.unknown();
    let label = if checking {
        "routes:connectionsChecking"
    } else {
        "routes:connectionsRefresh"
    };
    let rows = [
        ("routes:connectionsTwitch", account(s)),
        ("routes:connectionsPlayback", playback),
        ("routes:connectionsClaims", claims),
        ("routes:connectionsRaids", raids),
    ];
    card(t)
        .child(
            row()
                .w_full()
                .gap(16.0)
                .center_y()
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(3.0)
                        .child(section(tr("routes:connectionsTitle"), t))
                        .child(paragraph(tr("routes:connectionsLede"), 13.0, t.muted)),
                )
                .child(
                    button("connections-refresh", tr(label), Look::Secondary, t)
                        .off(checking)
                        .on_press(connections::refresh_shown),
                ),
        )
        .child(
            col().w_full().children(
                rows.into_iter()
                    .map(|(label, (tone, text))| connection(tr(label), tone, text, t)),
            ),
        )
        .children(points::describe(s).map(|(text, failed)| {
            let color = if failed { t.danger_text } else { t.muted };
            paragraph(format!("Channel Points: {text}"), 12.5, color).key("points-status")
        }))
        .children(s.auth.logged_in().then(|| {
            col()
                .w_full()
                .gap(8.0)
                .items_start()
                .child(line(tr("routes:connectionsManage"), 14.0, SEMIBOLD, t.text))
                .child(paragraph(tr("routes:connectionsManageHint"), 13.0, t.muted))
                .child(accounts::manage(s, t))
        }))
}

/// A command to paste into a terminal; a click copies it.
pub fn command(label: &str, text: &'static str, t: &Theme) -> El {
    col()
        .w_full()
        .gap(3.0)
        .child(paragraph(label, 12.5, t.muted))
        .child(
            row()
                .key(format!("command-{text}"))
                .role("button")
                .label(tf("common:copyCode", &[("code", text)]))
                .help(tf("common:copyCode", &[("code", text)]))
                .focusable(true)
                .press_on_return()
                .cursor(Cursor::Pointer)
                .focus_ring(2.0, 1.0, t.accent_light)
                .w_full()
                .px(9.6)
                .py(7.0)
                .radius(RADIUS)
                .fill(t.sunken)
                .hover_fill(t.hover)
                .border(1.0, t.border)
                .child(
                    line(text, 12.8, REGULAR, t.text)
                        .font(style(12.8, REGULAR).family(Family::SystemMono)),
                )
                .on_press(move |_: &mut State, tx: &mut Tx| tx.copy(text)),
        )
}

pub fn link_button(key: &'static str, label: &str, url: &'static str, t: &Theme) -> El {
    button(key, label, Look::Secondary, t).on_press(move |_: &mut State, tx: &mut Tx| {
        let _ = tx.open_url(url);
    })
}

#[derive(Clone, Copy)]
pub enum Tool {
    Streamlink,
    Player,
    Chatterino,
}

fn install_action(package: Package, state: Option<Install>, t: &Theme) -> El {
    let (label, look) = match package {
        Package::Mpv => ("onboarding:installPlayer", Look::Primary),
        Package::Chatterino7 => ("onboarding:installChatterino", Look::Secondary),
    };
    let running = state == Some(Install::Running);
    let (label, look) = match state {
        Some(Install::Running) => ("onboarding:installing", look),
        Some(Install::Slow) => ("onboarding:installRetry", Look::Secondary),
        _ => (label, look),
    };
    let (note, color) = match state {
        None => ("onboarding:installNote", t.muted),
        Some(Install::Running) => ("onboarding:installWait", t.muted),
        Some(Install::Slow) => ("onboarding:installSlow", t.text),
        Some(Install::Failed) => ("onboarding:installFailed", t.danger_text),
    };
    col()
        .w_full()
        .gap(6.0)
        .items_start()
        .child(
            button(format!("install-{}", package.id()), tr(label), look, t)
                // Not `off`: that would take the keyboard focus away.
                .aria_disabled(running)
                .dim(if running { 0.45 } else { 1.0 })
                .cursor(if running {
                    Cursor::Default
                } else {
                    Cursor::Pointer
                })
                .on_press(move |s: &mut State| connections::install(s, package)),
        )
        .child(paragraph(tr(note), 12.5, color).role("status"))
}

/// How to get a tool that is missing.
pub fn install_help(s: &State, tool: Tool, t: &Theme) -> El {
    let package = match tool {
        Tool::Streamlink => None,
        Tool::Player => Some(Package::Mpv),
        Tool::Chatterino => Some(Package::Chatterino7),
    };
    let winget = (s.connections.doctor.as_ref()).is_some_and(|report| report.winget);
    let package = package.filter(|_| winget);
    let action = package.map(|package| {
        let state = s.connections.installs.get(&package).copied();
        install_action(package, state, t)
    });
    let by_hand =
        package.map(|_| line(tr("onboarding:installByHand"), 12.8, SEMIBOLD, t.text).pt(6.0));
    let (title, body, before, commands, after, links): (
        &str,
        &str,
        Option<&str>,
        _,
        Option<&str>,
        &[_],
    ) = match tool {
        Tool::Streamlink => (
            "onboarding:streamlinkMissingTitle",
            "onboarding:streamlinkMissingBody",
            None,
            [
                (
                    "onboarding:streamlinkWinget",
                    "winget install Streamlink.Streamlink",
                ),
                ("onboarding:streamlinkScoop", "scoop install streamlink"),
            ],
            None,
            &[(
                "onboarding:streamlinkDocs",
                "https://streamlink.github.io/install.html",
            )],
        ),
        Tool::Player => (
            "onboarding:playerMissingTitle",
            "onboarding:playerMissingBody",
            Some("onboarding:playerOpenShell"),
            [
                (
                    "onboarding:playerWinget",
                    "winget install -e --id shinchiro.mpv",
                ),
                ("onboarding:playerScoop", "scoop install mpv"),
            ],
            Some("onboarding:playerPortableBody"),
            &[
                ("onboarding:playerDocs", "https://mpv.io/installation/"),
                (
                    "onboarding:playerPortable",
                    "https://github.com/shinchiro/mpv-winbuild-cmake/releases",
                ),
            ],
        ),
        Tool::Chatterino => (
            "onboarding:chatterinoMissingTitle",
            "onboarding:chatterinoMissingBody",
            None,
            [
                (
                    "onboarding:chatterinoWinget",
                    "winget install -e --id SevenTV.Chatterino7",
                ),
                ("onboarding:chatterinoChoco", "choco install chatterino7"),
            ],
            None,
            &[(
                "onboarding:chatterinoDocs",
                "https://github.com/SevenTV/chatterino7/releases/latest",
            )],
        ),
    };
    col()
        .w_full()
        .gap(8.0)
        .child(line(tr(title), 13.6, SEMIBOLD, t.text))
        .child(paragraph(tr(body), 12.8, t.muted))
        .children(action)
        .children(by_hand)
        .children(before.map(|key| paragraph(tr(key), 12.8, t.muted)))
        .children(commands.map(|(label, text)| command(tr(label), text, t)))
        .children(after.map(|key| paragraph(tr(key), 12.8, t.muted)))
        .child(
            row().w_full().flex_wrap().gaps(8.0, 8.0).children(
                links
                    .iter()
                    .map(|(label, url)| link_button(label, tr(label), url, t)),
            ),
        )
}

fn tool(s: &State, status: &ToolStatus, tool: Tool, found: String, t: &Theme) -> El {
    let entry = col()
        .w_full()
        .gap(4.0)
        .pt(10.0)
        .border_sides([1.0, 0.0, 0.0, 0.0], t.border);
    if !status.found {
        return entry.child(install_help(s, tool, t));
    }
    let path = status.path.as_deref().filter(|path| !path.is_empty());
    entry
        .child(line(found, 13.6, SEMIBOLD, t.text).role("status"))
        .children(path.map(|path| {
            paragraph(
                tf("routes:doctorToolPath", &[("path", path)]),
                12.5,
                t.muted,
            )
        }))
}

fn doctor_card(s: &State, t: &Theme) -> El {
    let busy = s.connections.doctor_busy;
    let label = if busy {
        "routes:doctorChecking"
    } else {
        "routes:doctorRecheck"
    };
    let head = row()
        .w_full()
        .center_y()
        .justify_between()
        .child(section(tr("routes:doctorTitle"), t))
        .child(
            button("doctor-recheck", tr(label), Look::Secondary, t)
                .off(busy)
                .on_press(connections::check_tools),
        );
    let card = card(t).child(head);
    let Some(report) = &s.connections.doctor else {
        return card;
    };
    let version = |key: &str, status: &ToolStatus| {
        tf(
            key,
            &[("version", status.version.as_deref().unwrap_or("?"))],
        )
    };
    card.child(tool(
        s,
        &report.streamlink,
        Tool::Streamlink,
        version("routes:doctorStreamlinkOk", &report.streamlink),
        t,
    ))
    .child(tool(
        s,
        &report.mpv,
        Tool::Player,
        version("routes:doctorPlayerOk", &report.mpv),
        t,
    ))
    .child(tool(
        s,
        &report.chatterino,
        Tool::Chatterino,
        tr("routes:doctorChatOk").into(),
        t,
    ))
}

fn updates_row(s: &State, t: &Theme) -> El {
    let phase = &s.updates.phase;
    let checking = *phase == Phase::Checking;
    let label = if checking {
        "routes:updateChecking"
    } else {
        "routes:checkUpdates"
    };
    let release = s.updates.release.as_ref().filter(|_| !checking);
    let install = release.map(|release| {
        let label = format!("{} ({})", tr("routes:updateInstall"), release.version);
        button("update-install", &label, Look::Primary, t)
            .off(s.updates.busy())
            .on_press(updates::install)
    });
    row()
        .w_full()
        .flex_wrap()
        .gaps(8.0, 8.0)
        .child(
            button(
                "changelog-open",
                tr("routes:viewChangelog"),
                Look::Secondary,
                t,
            )
            .on_press(|s: &mut State| s.updates.changelog = Some(5)),
        )
        .child(
            button("update-check", tr(label), Look::Secondary, t)
                .off(s.updates.busy())
                .on_press(|s: &mut State| updates::check(s, true)),
        )
        .children(install)
}

fn update_status(s: &State, t: &Theme) -> Option<El> {
    let (text, color) = match (&s.updates.phase, &s.updates.release) {
        (Phase::Available, Some(release)) => (
            tf("routes:updateAvailable", &[("version", &release.version)]),
            t.text,
        ),
        (Phase::Current, _) => (tr("routes:updateNone").to_owned(), t.muted),
        (Phase::CheckFailed, _) => (tr("routes:updateError").to_owned(), t.danger_text),
        _ => return None,
    };
    Some(paragraph(text, 13.0, color).role("status"))
}

pub fn page(s: &State, t: &Theme) -> El {
    let version = tf(
        "routes:aboutVersion",
        &[("version", env!("CARGO_PKG_VERSION"))],
    );
    let body = col()
        .gap(16.0)
        .child(
            card(t)
                .child(paragraph(tr("routes:aboutBlurb"), 14.0, t.text))
                .child(line(version, 13.0, REGULAR, t.muted))
                .child(updates_row(s, t))
                .children(update_status(s, t)),
        )
        .child(connection_card(s, t))
        .child(doctor_card(s, t));
    col()
        .w_full()
        .h_full()
        .child(subbar(tr("routes:aboutTitle"), "", t, vec![]))
        .child(scroll_body("about", body, t))
}
