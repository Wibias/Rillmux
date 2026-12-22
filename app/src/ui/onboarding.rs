//! The setup wizard of the first start.

use rune::{col, el, row, spacer, Color, El, ScrollSpec};

use super::about::{install_help, Tool};
use super::components::*;
use super::{accounts, shell};
use crate::connections::{self, Install};
use crate::doctor::{Package, ToolStatus};
use crate::i18n::{t as tr, tf};
use crate::state::{Route, State};
use crate::theme::Theme;

const TITLES: [&str; 5] = [
    "onboarding:stepStreamlink",
    "onboarding:stepPlayer",
    "onboarding:stepChat",
    "onboarding:stepLogin",
    "onboarding:stepConnections",
];

const PLAYER: usize = 1;
/// The last step that looks for a tool.
const CHAT: usize = 2;

/// Full-window shade with a dialog in the middle.
pub fn dialog(key: &'static str, title: &str, width: f32, t: &Theme) -> (El, El) {
    let shade = el()
        .key(format!("{key}-shade"))
        .absolute(0.0, shell::TITLE_BAR)
        .w_full()
        .h_full()
        .pb(shell::TITLE_BAR)
        .center()
        .fill(Color::BLACK.alpha(0.6));
    let panel = col()
        .key(key)
        .role("dialog")
        .label(title)
        .w(width)
        .max_h(600.0)
        .radius(14.0)
        .fill(t.elevated)
        .border(1.0, t.border_strong);
    (shade, panel)
}

fn finish(s: &mut State) {
    s.onboarding_step = 0;
    s.edit_settings(|settings| {
        settings.gui.onboarding_done = true;
        settings.gui.last_seen_changelog_version = Some(env!("CARGO_PKG_VERSION").into());
    });
}

/// A found tool, how to install a missing one, or that it is being checked.
fn tool(
    s: &State,
    status: Option<&ToolStatus>,
    tool: Tool,
    found: String,
    path: &str,
    t: &Theme,
) -> El {
    match status {
        None => paragraph(tr("onboarding:checking"), 13.0, t.muted),
        Some(status) if status.found => {
            let at = status.path.as_deref().filter(|path| !path.is_empty());
            col()
                .w_full()
                .gap(4.0)
                .child(line(format!("✓ {found}"), 14.0, SEMIBOLD, t.success).role("status"))
                .children(at.map(|at| paragraph(tf(path, &[("path", at)]), 12.5, t.muted)))
        }
        Some(_) => install_help(s, tool, t),
    }
}

fn recheck(s: &State, t: &Theme) -> El {
    let busy = s.connections.doctor_busy;
    let label = if busy {
        "onboarding:checking"
    } else {
        "onboarding:recheck"
    };
    button("onboarding-recheck", tr(label), Look::Secondary, t)
        .off(busy)
        .on_press(connections::check_tools)
}

fn step(s: &State, t: &Theme) -> El {
    let report = s.connections.doctor.as_ref();
    match s.onboarding_step {
        0 => {
            let status = report.map(|report| &report.streamlink);
            let version = status
                .and_then(|status| status.version.as_deref())
                .unwrap_or("?");
            let found = tf("onboarding:streamlinkFound", &[("version", version)]);
            tool(
                s,
                status,
                Tool::Streamlink,
                found,
                "onboarding:streamlinkFoundPath",
                t,
            )
        }
        PLAYER => {
            let status = report.map(|report| &report.mpv);
            let found = tr("onboarding:playerFound").to_owned();
            tool(
                s,
                status,
                Tool::Player,
                found,
                "onboarding:playerFoundPath",
                t,
            )
        }
        CHAT => {
            let status = report.map(|report| &report.chatterino);
            let found = tr("onboarding:chatterinoFound").to_owned();
            tool(
                s,
                status,
                Tool::Chatterino,
                found,
                "onboarding:chatterinoFoundPath",
                t,
            )
        }
        3 => {
            let session = s.auth.session.as_ref().filter(|session| session.logged_in);
            let account = match session {
                Some(session) => {
                    let name = session.display_name.as_ref().or(session.login.as_ref());
                    let name = name.map_or("?", String::as_str);
                    line(
                        tf("onboarding:loginDone", &[("name", name)]),
                        14.0,
                        SEMIBOLD,
                        t.success,
                    )
                }
                None => shell::login(s, t).max_w(340.0),
            };
            col()
                .w_full()
                .gap(12.0)
                .child(paragraph(tr("onboarding:loginBody"), 13.0, t.muted))
                .child(account)
                .child(
                    check_row(
                        "sentry",
                        tr("onboarding:sentryOptIn"),
                        s.settings.sentry_enabled,
                        t,
                    )
                    .on_press(|s: &mut State| s.edit_settings(|s| s.sentry_enabled ^= true)),
                )
        }
        _ => col()
            .w_full()
            .gap(12.0)
            .child(paragraph(tr("onboarding:connectionsBody"), 13.0, t.muted))
            .children(s.auth.logged_in().then(|| accounts::manage(s, t))),
    }
}

pub fn view(s: &State, t: &Theme) -> Option<El> {
    if s.settings.gui.onboarding_done {
        return None;
    }
    let index = s.onboarding_step.min(TITLES.len() - 1);
    let last = index + 1 == TITLES.len();
    let (current, total) = ((index + 1).to_string(), TITLES.len().to_string());
    let count = tf(
        "onboarding:stepOf",
        &[("current", &current), ("total", &total)],
    );
    let back = (index > 0).then(|| {
        button("onboarding-back", tr("onboarding:back"), Look::Secondary, t)
            .on_press(|s: &mut State| s.onboarding_step -= 1)
    });
    let connections = last.then(|| {
        button(
            "onboarding-connections",
            tr("onboarding:openConnections"),
            Look::Secondary,
            t,
        )
        .on_press(|s: &mut State| {
            finish(s);
            s.go(Route::About);
        })
    });
    let next = if last {
        button(
            "onboarding-finish",
            tr("onboarding:finish"),
            Look::Primary,
            t,
        )
        .on_press(finish)
    } else {
        // While mpv is missing, installing it is the step's main action.
        let tools = &s.connections;
        let running = matches!(
            tools.installs.get(&Package::Mpv),
            Some(Install::Running | Install::Slow)
        );
        let install = index == PLAYER
            && !running
            && (tools.doctor.as_ref()).is_some_and(|report| report.winget && !report.mpv.found);
        let look = if install {
            Look::Secondary
        } else {
            Look::Primary
        };
        button("onboarding-next", tr("onboarding:next"), look, t)
            .on_press(|s: &mut State| s.onboarding_step += 1)
    };
    let (shade, panel) = dialog("onboarding", tr("onboarding:title"), 600.0, t);
    let panel = panel
        .modal_trap()
        .child(
            col()
                .w_full()
                .px(22.0)
                .pt(20.0)
                .gap(4.0)
                .child(line(count, 12.0, REGULAR, t.faint))
                .child(page_title(tr("onboarding:title"), t))
                .child(paragraph(tr("onboarding:lede"), 13.0, t.muted))
                .child(
                    row()
                        .w_full()
                        .min_h(32.0)
                        .mt(6.0)
                        .center_y()
                        .child(line(tr(TITLES[index]), 15.0, SEMIBOLD, t.text))
                        .child(spacer())
                        .children((index <= CHAT).then(|| recheck(s, t))),
                ),
        )
        .child(with_scroll_bar(
            col()
                .key("onboarding-step")
                .w_full()
                .shrink()
                .min_h(150.0)
                .scroll(ScrollSpec {
                    stick_bottom: false,
                })
                .child(col().w_full().px(22.0).py(12.0).child(step(s, t))),
            t,
        ))
        .child(
            row()
                .w_full()
                .px(22.0)
                .py(14.0)
                .gap(8.0)
                .center_y()
                .border_sides([1.0, 0.0, 0.0, 0.0], t.border)
                .child(
                    button("onboarding-skip", tr("onboarding:skip"), Look::Secondary, t)
                        .on_press(finish),
                )
                .child(spacer())
                .children(back)
                .children(connections)
                .child(next),
        );
    Some(shade.child(panel))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::{scenes, view};

    fn open(scene: &str) -> rune::Runtime<State> {
        let mut state = State::default();
        let (_, set) = scenes::ALL.iter().find(|(name, _)| *name == scene).unwrap();
        set(&mut state);
        let mut rt = rune::Runtime::new(state, view, (1280.0, 880.0), rune::Env::new(true, 1.0));
        rt.frame(0.0);
        rt
    }

    #[test]
    fn a_missing_tool_can_be_installed_where_winget_is() {
        assert!(open("onboarding-player")
            .find("install-shinchiro.mpv")
            .is_some());
        assert!(open("onboarding-chat")
            .find("install-SevenTV.Chatterino7")
            .is_some());
        let without = open("onboarding-player-no-winget");
        assert!(without.find("install-shinchiro.mpv").is_none());
        for rt in [open("onboarding-player"), without] {
            let command = "command-winget install -e --id shinchiro.mpv";
            assert!(rt.find(command).is_some());
        }
    }

    #[test]
    fn the_install_button_keeps_the_keyboard_focus_while_it_runs() {
        let mut rt = open("onboarding-player");
        let button = "install-shinchiro.mpv";
        rt.click(button);
        rt.frame(1.0);
        let focused = |rt: &rune::Runtime<State>| {
            let focus = rt.elements().into_iter().find(|e| e.focused);
            focus.and_then(|e| e.key)
        };
        assert_eq!(focused(&rt).as_deref(), Some(button));
        let installs = &mut rt.state.connections.installs;
        installs.insert(Package::Mpv, Install::Running);
        rt.stale();
        rt.frame(2.0);
        assert_eq!(focused(&rt).as_deref(), Some(button));
    }

    #[test]
    fn the_wizard_runs_through_and_is_not_shown_again() {
        let mut state = State::default();
        scenes::followed(&mut state);
        state.settings.gui.onboarding_done = false;
        let mut rt = rune::Runtime::new(state, view, (1280.0, 880.0), rune::Env::new(true, 1.0));
        rt.frame(0.0);
        for step in 1..5 {
            rt.click("onboarding-next");
            rt.frame(step as f64);
        }
        rt.click("onboarding-back");
        rt.frame(5.0);
        assert_eq!(rt.state.onboarding_step, 3);
        rt.click("onboarding-next");
        rt.frame(6.0);
        rt.click("onboarding-finish");
        rt.frame(7.0);
        let gui = &rt.state.settings.gui;
        assert!(gui.onboarding_done);
        // The notes of the version that was just set up are no news.
        assert!(!crate::updates::changelog_due(&rt.state));
        assert!(rt.find("onboarding").is_none());
    }
}
