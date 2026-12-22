//! The Settings page.

use std::path::PathBuf;

use rune::{
    col, el, icon, row, spacer, text_input, Cursor, Cx, El, FileDialogOptions, Key, PopupItem,
    PopupMenu, TextEdit, Tx,
};
use rune_kit::{Kit, PaletteSeed, Slider};

use super::about::{command, link_button};
use super::components::*;
use super::multistream::{is_uneven, layout_select, side_select};
use crate::i18n::{t as tr, tf};
use crate::settings::{
    ChatProvider, DiskLimit, Hotkeys, OpenMode, Player, PlayerId, PlayerInput, Rewind, RewindStore,
    Settings, ThemeMode, VolumeMode,
};
use crate::settings_form::{login_of, DiskUse, Draft, Tab};
use crate::state::{Route, State};
use crate::theme::Theme;
use crate::{hotkeys, icons, streaming};

const CONTROL: f32 = 288.0;
const QUALITIES: [&str; 14] = [
    "best",
    "2160p60",
    "2160p",
    "1440p60",
    "1440p",
    "1080p60",
    "1080p",
    "720p60",
    "720p",
    "480p",
    "360p",
    "160p",
    "audio_only",
    "worst",
];
const BOOSTS: [&str; 5] = ["100", "130", "150", "200", "300"];
const HELP: &str = "player-help";
const DISK_HELP: &str = "disk-help";

/// A button that opens the choices as a native menu.
pub fn select(
    key: &'static str,
    label: &str,
    current: &str,
    options: Vec<(&'static str, String)>,
    t: &Theme,
    pick: fn(&mut State, &str),
) -> El {
    let shown = options.iter().find(|(id, _)| *id == current);
    let shown = shown.map_or(current, |(_, text)| text).to_owned();
    let current = current.to_owned();
    row()
        .key(key)
        .role("combobox")
        .label(format!("{label}: {shown}"))
        .focusable(true)
        .press_on_return()
        .cursor(Cursor::Pointer)
        .focus_ring(2.0, 1.0, t.accent_light)
        .w_full()
        .h(36.0)
        .px(11.0)
        .gap(8.0)
        .center_y()
        .radius(RADIUS)
        .fill(t.sunken)
        .hover_fill(t.hover)
        .border(1.0, t.border)
        .child(line(shown, 13.6, REGULAR, t.text).grow(1.0).a11y_hidden())
        .child(icon(&icons::CHEVRON_DOWN, 15.0).color(t.muted))
        .on_press(move |_: &mut State, tx: &mut Tx| {
            let menu = options.iter().fold(PopupMenu::new(), |menu, (id, text)| {
                menu.item(PopupItem::new(*id, text.as_str()).checked(*id == current))
            });
            tx.popup_menu(
                menu,
                key,
                move |s: &mut State, picked: Option<&str>, _: &mut Tx| {
                    if let Some(picked) = picked {
                        pick(s, picked);
                    }
                },
            );
        })
}

/// Labels for the choices of a setting.
fn choices<const N: usize>(all: [(&'static str, &str); N]) -> Vec<(&'static str, String)> {
    all.into_iter()
        .map(|(id, key)| (id, tr(key).to_owned()))
        .collect()
}

fn setting_row(label: &str, hint: &str, control: El, t: &Theme) -> El {
    row()
        .w_full()
        .py(13.6)
        .gap(20.0)
        .center_y()
        .border_sides([0.0, 0.0, 1.0, 0.0], t.border)
        .child(
            col()
                .grow(1.0)
                .flex_basis(0.0)
                .min_w(0.0)
                .gap(3.0)
                .child(paragraph(label, 13.6, t.text))
                .children((!hint.is_empty()).then(|| paragraph(hint, 12.0, t.muted))),
        )
        .child(control.w(CONTROL))
}

fn check(
    key: &'static str,
    label: &str,
    hint: &str,
    on: bool,
    enabled: bool,
    t: &Theme,
    toggle: fn(&mut Settings),
) -> El {
    let mut mark = el().size(18.4, 18.4).radius(5.0).center();
    mark = if on {
        mark.fill(t.accent)
            .child(icon(&icons::CHECK, 13.0).color(rune::Color::WHITE))
    } else {
        mark.fill(t.sunken).border(1.0, t.faint)
    };
    let entry = row()
        .key(key)
        .role("checkbox")
        .label(label)
        .checked(on)
        .focusable(true)
        .press_on_return()
        .cursor(Cursor::Pointer)
        .focus_ring(2.0, 1.0, t.accent_light)
        .w_full()
        .py(13.6)
        .gap(12.0)
        .items_start()
        .border_sides([0.0, 0.0, 1.0, 0.0], t.border)
        .child(mark)
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(3.0)
                .child(paragraph(label, 13.6, t.text).a11y_hidden())
                .children((!hint.is_empty()).then(|| paragraph(hint, 12.0, t.muted))),
        );
    if enabled {
        entry.on_press(move |s: &mut State| s.edit_settings(toggle))
    } else {
        entry.off(true)
    }
}

fn boxed(input: El, t: &Theme) -> El {
    row()
        .w_full()
        .h(36.0)
        .px(11.0)
        .center_y()
        .radius(RADIUS)
        .fill(t.sunken)
        .border(1.0, t.border)
        .child(input)
}

fn plain_input(edit: &TextEdit, key: String, label: &str, placeholder: &str, t: &Theme) -> El {
    text_input(edit, style(13.6, REGULAR))
        .key(key)
        .label(label)
        .placeholder(placeholder, t.faint)
        .color(t.text)
        .grow(1.0)
        .min_w(0.0)
        .no_focus_ring()
}

/// A text field that writes its setting as it is typed into.
fn draft_field(s: &State, draft: Draft, label: &str, placeholder: &str, t: &Theme) -> El {
    // Missing only until the first round of input on this page.
    let Some(edit) = s.form.draft(&draft) else {
        return boxed(el(), t);
    };
    let input = plain_input(edit, draft.key(), label, placeholder, t);
    boxed(
        input.on_edit_opt(move |s: &mut State| s.form.draft_mut(&draft)),
        t,
    )
}

fn small(key: impl Into<String>, label: &str, t: &Theme) -> El {
    button(key, label, Look::Secondary, t)
}

fn interface(s: &State, t: &Theme) -> Vec<El> {
    let gui = &s.settings.gui;
    let themes = choices([
        ("system", "settings:themeSystem"),
        ("dark", "settings:themeDark"),
        ("light", "settings:themeLight"),
    ]);
    let theme = tr("settings:theme");
    let wizard = small("open-wizard", tr("settings:openSetupWizard"), t)
        .on_press(|s: &mut State| s.edit_settings(|settings| settings.gui.onboarding_done = false));
    vec![
        setting_row(
            theme,
            "",
            select(
                "theme",
                theme,
                s.settings.theme.as_str(),
                themes,
                t,
                |s, picked| {
                    s.edit_settings(|settings| settings.theme = ThemeMode::parse(picked));
                },
            ),
            t,
        ),
        check(
            "close-to-tray",
            tr("settings:closeToTray"),
            "",
            gui.close_to_tray,
            true,
            t,
            |s| {
                s.gui.close_to_tray ^= true;
            },
        ),
        check(
            "minimize-on-watch",
            tr("settings:minimizeOnWatch"),
            "",
            gui.minimize_on_watch,
            true,
            t,
            |s| s.gui.minimize_on_watch ^= true,
        ),
        check(
            "deep-link-watch",
            tr("settings:deepLinkAutoWatch"),
            "",
            gui.deep_link_auto_watch,
            true,
            t,
            |s| s.gui.deep_link_auto_watch ^= true,
        ),
        setting_row(
            tr("settings:showSetupAgain"),
            tr("settings:showSetupAgainHint"),
            wizard,
            t,
        ),
    ]
}

fn quality_control(s: &State, t: &Theme) -> El {
    let quality = s.settings.streaming.quality.as_str();
    let custom = s.form.custom_quality || !QUALITIES.contains(&quality);
    let mut options: Vec<_> = QUALITIES.map(|name| (name, name.to_owned())).into();
    options.push(("custom", tr("settings:qualityCustom").into()));
    let label = tr("settings:quality");
    let current = if custom { "custom" } else { quality };
    let menu = select("quality", label, current, options, t, |s, picked| {
        s.form.custom_quality = picked == "custom";
        if picked != "custom" {
            let picked = picked.to_owned();
            s.edit_settings(|settings| settings.streaming.quality = picked);
        }
    });
    let input = custom.then(|| {
        draft_field(
            s,
            Draft::Quality,
            tr("settings:qualityCustom"),
            "720p,720p60",
            t,
        )
    });
    col().gap(8.0).child(menu).children(input)
}

fn chat_width(s: &State, t: &Theme) -> El {
    let kit = Kit::from_palette(PaletteSeed {
        bg: t.elevated,
        fg: t.text,
        accent: t.accent,
    });
    let percent = (s.settings.streaming.chat_width_fraction * 100.0).round();
    let slider = Slider::new("chat-width", percent as f32)
        .range(12.0..=45.0)
        .step(1.0)
        .width(CONTROL - 56.0)
        .label(tr("settings:chatWidthFraction"))
        .hide_label()
        .on_change(|s: &mut State, percent, _| {
            let fraction = f64::from(percent) / 100.0;
            if (s.settings.streaming.chat_width_fraction - fraction).abs() < 0.001 {
                return;
            }
            s.edit_settings(|settings| settings.streaming.chat_width_fraction = fraction);
            crate::host::runtime()
                .spawn_blocking(move || streaming::dock_set_chat_fraction(fraction));
        })
        .build(&kit);
    row().gap(12.0).center_y().child(slider).child(line(
        format!("{percent}%"),
        13.0,
        MEDIUM,
        t.text,
    ))
}

/// The dock follows both the mode and its own switch.
fn sync_dock(s: &State) {
    let linked = s.multistream() && s.settings.streaming.linked_dock;
    if s.app.is_some() {
        crate::host::runtime().spawn_blocking(move || streaming::dock_set_linked(linked));
    }
}

fn streaming_tab(s: &State, t: &Theme) -> Vec<El> {
    let on = &s.settings.streaming;
    let points = on.channel_points;
    let hud = points && on.channel_points_hud;
    let modes = choices([
        ("independent", "settings:streamOpenIndependent"),
        ("seamless", "settings:streamOpenSeamless"),
        ("multistream", "settings:streamOpenMultistream"),
    ]);
    let reset = small("hud-reset", tr("settings:channelPointsHudResetBtn"), t)
        .off(!hud)
        .on_press(|s: &mut State| {
            s.edit_settings(|settings| settings.streaming.channel_points_hud_offset = None);
        });
    let mode_label = tr("settings:streamOpenMode");
    let mut rows = vec![
        setting_row(tr("settings:quality"), "", quality_control(s, t), t),
        check(
            "low-latency",
            tr("settings:lowLatency"),
            tr("settings:lowLatencyHint"),
            on.low_latency,
            true,
            t,
            |s| s.streaming.low_latency ^= true,
        ),
        check(
            "prepare-streams",
            tr("settings:prepareStreams"),
            tr("settings:prepareStreamsHint"),
            on.prepare_streams,
            true,
            t,
            |s| s.streaming.prepare_streams ^= true,
        ),
        check(
            "disable-ads",
            tr("settings:disableAds"),
            tr("settings:disableAdsHint"),
            on.disable_ads,
            true,
            t,
            |s| s.streaming.disable_ads ^= true,
        ),
        check(
            "points",
            tr("settings:channelPoints"),
            tr("settings:channelPointsHint"),
            points,
            true,
            t,
            |s| s.streaming.channel_points ^= true,
        ),
        check(
            "points-polls",
            tr("settings:channelPointsPolls"),
            tr("settings:channelPointsPollsHint"),
            on.channel_points_polls,
            points,
            t,
            |s| s.streaming.channel_points_polls ^= true,
        ),
        check(
            "points-hud",
            tr("settings:channelPointsHud"),
            tr("settings:channelPointsHudHint"),
            on.channel_points_hud,
            points,
            t,
            |s| s.streaming.channel_points_hud ^= true,
        ),
        setting_row(
            tr("settings:channelPointsHudReset"),
            tr("settings:channelPointsHudResetHint"),
            reset,
            t,
        ),
        setting_row(
            mode_label,
            tr("settings:streamOpenModeHint"),
            select(
                "open-mode",
                mode_label,
                on.stream_open_mode.as_str(),
                modes,
                t,
                |s, picked| {
                    let mode = OpenMode::parse(picked);
                    s.edit_settings(|settings| settings.streaming.stream_open_mode = mode);
                    sync_dock(s);
                },
            ),
            t,
        ),
    ];
    if s.multistream() {
        rows.push(setting_row(
            tr("settings:multistreamLayout"),
            tr("settings:multistreamLayoutHint"),
            layout_select(s, t),
            t,
        ));
        if is_uneven(on.multistream_layout) {
            rows.push(setting_row(
                tr("settings:unevenMainSide"),
                tr("settings:unevenMainSideHint"),
                side_select(s, t),
                t,
            ));
        }
        rows.push(
            check(
                "linked-dock",
                tr("settings:linkedDock"),
                tr("settings:linkedDockHint"),
                on.linked_dock,
                true,
                t,
                |_| {},
            )
            .on_press(|s: &mut State| {
                s.edit_settings(|settings| settings.streaming.linked_dock ^= true);
                sync_dock(s);
            }),
        );
        if on.linked_dock {
            rows.push(setting_row(
                tr("settings:chatWidthFraction"),
                tr("settings:chatWidthFractionHint"),
                chat_width(s, t),
                t,
            ));
        }
    }
    rows.extend([
        check(
            "follow-raids",
            tr("settings:followRaids"),
            tr("settings:followRaidsHint"),
            on.follow_raids,
            true,
            t,
            |s| s.streaming.follow_raids ^= true,
        ),
        check(
            "webbrowser",
            tr("settings:webbrowser"),
            tr("settings:webbrowserHint"),
            on.webbrowser,
            true,
            t,
            |s| s.streaming.webbrowser ^= true,
        ),
        check(
            "webbrowser-headless",
            tr("settings:webbrowserHeadless"),
            "",
            on.webbrowser_headless,
            true,
            t,
            |s| s.streaming.webbrowser_headless ^= true,
        ),
    ]);
    rows
}

/// Where to get a player: name, winget and scoop packages, page, portable note.
type Guide = (
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
);

fn guide(player: PlayerId) -> Option<Guide> {
    Some(match player {
        PlayerId::Mpv => (
            "mpv",
            "winget install -e --id shinchiro.mpv",
            "scoop install mpv",
            "https://mpv.io/installation/",
            "settings:playerInstallPortable",
        ),
        PlayerId::Vlc => (
            "VLC",
            "winget install -e --id VideoLAN.VLC",
            "scoop install vlc",
            "https://www.videolan.org/vlc/",
            "settings:playerInstallPortableVlc",
        ),
        PlayerId::Mpc => (
            "MPC-HC",
            "winget install -e --id clsid2.mpc-hc",
            "scoop install mpc-hc",
            "https://github.com/clsid2/mpc-hc/releases",
            "settings:playerInstallPortableMpc",
        ),
        PlayerId::PotPlayer => (
            "PotPlayer",
            "winget install -e --id Daum.PotPlayer",
            "scoop install potplayer",
            "https://potplayer.tv/",
            "settings:playerInstallPortablePot",
        ),
        PlayerId::Custom => return None,
    })
}

fn install_panel(s: &State, t: &Theme) -> Option<El> {
    let (name, winget, scoop, url, portable) = guide(s.settings.player.id)?;
    let title = tf("settings:playerInstallTitle", &[("player", name)]);
    let content = col()
        .gap(9.0)
        .child(line(title, 14.0, BOLD, t.text).role("heading"))
        .child(paragraph(
            tr("settings:playerInstallOpenShell"),
            12.5,
            t.muted,
        ))
        .child(command(tr("settings:playerInstallWinget"), winget, t))
        .child(command(tr("settings:playerInstallScoop"), scoop, t))
        .child(paragraph(tr(portable), 12.5, t.muted))
        .child(link_button(
            "player-download",
            tr("settings:playerInstallDownloadLink"),
            url,
            t,
        ));
    Some(popover(HELP, 400.0, t, content))
}

fn player_control(s: &State, t: &Theme) -> El {
    let players = vec![
        ("mpv", "mpv".to_owned()),
        ("vlc", "VLC".to_owned()),
        ("mpc", "MPC-HC".to_owned()),
        ("potplayer", "PotPlayer".to_owned()),
        ("custom", tr("settings:chatCustom").to_owned()),
    ];
    let current = s.settings.player.id;
    let menu = select(
        "player",
        tr("settings:playerId"),
        current.as_str(),
        players,
        t,
        |s, picked| {
            s.edit_settings(|settings| settings.player.id = PlayerId::parse(picked));
        },
    );
    let help = guide(current).map(|(name, ..)| {
        let label = tf("settings:playerInstallTitle", &[("player", name)]);
        icon_button(
            HELP,
            &icons::INFO,
            &label,
            36.0,
            s.open_panel == Some(HELP),
            t,
        )
        .on_press(|s: &mut State| toggle_panel(s, HELP))
    });
    row()
        .gap(8.0)
        .center_y()
        .child(menu.grow(1.0).flex_basis(0.0).min_w(0.0))
        .children(help)
}

fn browse_player(_: &mut State, tx: &mut Tx) {
    let options = FileDialogOptions {
        title: tr("settings:playerCustomPath").into(),
        ..FileDialogOptions::default()
    };
    tx.open_file(
        options.filter("Programs", &["exe"]),
        |s: &mut State, reply, _: &mut Tx| {
            if let Ok(Some(path)) = reply {
                let path = path.display().to_string();
                s.edit_settings(|settings| settings.player.custom_path = path);
            }
        },
    );
}

fn rewind_choice(rewind: Rewind) -> (&'static str, String) {
    let mb = rewind.memory_mb();
    let size = if mb < 1000 {
        format!("{mb} MB")
    } else {
        format!("{:.1} GB", f64::from(mb) / 1000.0)
    };
    let minutes = rewind.minutes();
    let key = if minutes == 1 {
        "settings:playerMpvRewindMinute"
    } else {
        "settings:playerMpvRewindMinutes"
    };
    let text = tf(key, &[("minutes", &minutes.to_string()), ("size", &size)]);
    (rewind.as_str(), text)
}

fn disk_choice(limit: DiskLimit) -> (&'static str, String) {
    let size = limit.gigabytes();
    // 8 Mbit/s are 3.6 GB an hour.
    let hours = f64::from(size) * DiskLimit::FILLED / 3.6;
    let hours = if hours < 10.0 {
        format!("{hours:.1}")
    } else {
        format!("{hours:.0}")
    };
    let size = format!("{size} GB");
    let text = tf(
        "settings:playerMpvRewindHours",
        &[("hours", &hours), ("size", &size)],
    );
    (limit.as_str(), text)
}

fn disk_question(
    name: &'static str,
    label: &str,
    answers: &[u32],
    current: u32,
    t: &Theme,
    pick: fn(&mut DiskUse, u32),
) -> El {
    let buttons = answers.iter().map(|&answer| {
        let look = if answer == current {
            Look::Primary
        } else {
            Look::Secondary
        };
        button(
            format!("disk-{name}-{answer}"),
            &answer.to_string(),
            look,
            t,
        )
        .role("radio")
        .label(format!("{label}: {answer}"))
        .checked(answer == current)
        .w(50.0)
        .on_press(move |s: &mut State| pick(&mut s.form.disk_use, answer))
    });
    row()
        .w_full()
        .gap(6.0)
        .center_y()
        .child(line(label, 13.0, MEDIUM, t.text).grow(1.0))
        .child(
            row()
                .role("radiogroup")
                .label(label)
                .gap(6.0)
                .children(buttons),
        )
}

fn disk_panel(s: &State, t: &Theme) -> El {
    let disk = s.form.disk_use;
    let size = format!("{:.1} GB", disk.on_disk());
    let written = format!("{:.1} GB", disk.written());
    let yearly = format!("{:.1} TB", disk.written() * 365.0 / 1000.0);
    let back = format!("{:.1}", disk.rewind_hours());
    let memory = format!("{:.0} MB", disk.memory_mb());
    let hours = disk.hours.to_string();
    let result = col()
        .w_full()
        .padding(10.0)
        .gap(3.0)
        .radius(RADIUS)
        .fill(t.sunken)
        .child(line(
            tf("settings:diskUseResult", &[("size", &size)]),
            14.0,
            BOLD,
            t.text,
        ))
        .child(paragraph(
            tf(
                "settings:diskUseBack",
                &[("hours", &back), ("memory", &memory)],
            ),
            12.0,
            t.muted,
        ))
        .child(paragraph(
            tf(
                "settings:diskUseWear",
                &[("hours", &hours), ("size", &written), ("yearly", &yearly)],
            ),
            12.0,
            t.muted,
        ));
    let content = col()
        .gap(9.0)
        .child(line(tr("settings:diskUseTitle"), 14.0, BOLD, t.text).role("heading"))
        .child(paragraph(tr("settings:diskUseBody"), 12.5, t.muted))
        .child(disk_question(
            "limit",
            tr("settings:diskUseLimit"),
            &DiskLimit::SORTED.map(DiskLimit::gigabytes),
            disk.limit,
            t,
            |disk, limit| disk.limit = limit,
        ))
        .child(disk_question(
            "hours",
            tr("settings:diskUseHours"),
            &[1, 2, 4, 8],
            disk.hours,
            t,
            |disk, hours| disk.hours = hours,
        ))
        .child(disk_question(
            "streams",
            tr("settings:diskUseStreams"),
            &[1, 2, 4, 8],
            disk.streams,
            t,
            |disk, streams| disk.streams = streams,
        ))
        .child(disk_question(
            "mbit",
            tr("settings:diskUseBitrate"),
            &[3, 6, 8, 12],
            disk.mbit,
            t,
            |disk, mbit| disk.mbit = mbit,
        ))
        .child(paragraph(tr("settings:diskUseBitrateHint"), 12.0, t.muted))
        .child(result);
    popover(DISK_HELP, 420.0, t, content)
}

fn rewind_store_row(player: &Player, open: bool, t: &Theme) -> El {
    let label = tr("settings:playerMpvRewindStore");
    let menu = select(
        "mpv-rewind-store",
        label,
        player.rewind_store().as_str(),
        choices([
            ("memory", "settings:playerMpvRewindMemory"),
            ("disk", "settings:playerMpvRewindDisk"),
        ]),
        t,
        |s, picked| {
            let store = RewindStore::parse(picked);
            s.edit_settings(|settings| settings.player.mpv.rewind_store = store);
        },
    )
    .off(!(player.mpv.cache_rewind && player.disk_works()));
    let help = icon_button(
        DISK_HELP,
        &icons::INFO,
        tr("settings:diskUseTitle"),
        36.0,
        open,
        t,
    )
    .on_press(|s: &mut State| {
        s.form.disk_use.limit = s.settings.player.mpv.rewind_disk.gigabytes();
        toggle_panel(s, DISK_HELP);
    });
    let control = row()
        .gap(8.0)
        .center_y()
        .child(menu.grow(1.0).flex_basis(0.0).min_w(0.0))
        .child(help);
    let hint = if player.disk_works() {
        "settings:playerMpvRewindStoreHint"
    } else {
        "settings:playerMpvRewindStoreInput"
    };
    setting_row(label, tr(hint), control, t)
}

/// The same row for both places, so that no choice moves the rows below.
fn rewind_row(player: &Player, t: &Theme) -> El {
    let mpv = &player.mpv;
    let label = tr("settings:playerMpvRewind");
    let menu = match player.rewind_store() {
        RewindStore::Memory => select(
            "mpv-rewind",
            label,
            mpv.rewind.as_str(),
            Rewind::ALL.iter().copied().map(rewind_choice).collect(),
            t,
            |s, picked| {
                let rewind = Rewind::parse(picked);
                s.edit_settings(|settings| settings.player.mpv.rewind = rewind);
            },
        ),
        RewindStore::Disk => select(
            "mpv-rewind",
            label,
            mpv.rewind_disk.as_str(),
            DiskLimit::SORTED.map(disk_choice).into(),
            t,
            |s, picked| {
                let limit = DiskLimit::parse(picked);
                s.edit_settings(|settings| settings.player.mpv.rewind_disk = limit);
            },
        ),
    };
    let menu = menu.off(!mpv.cache_rewind);
    setting_row(label, tr("settings:playerMpvRewindHint"), menu, t)
}

fn mpv_rows(s: &State, t: &Theme) -> Vec<El> {
    let mpv = &s.settings.player.mpv;
    let preset = |key, label: &str, on, toggle| check(key, tr(label), "", on, true, t, toggle);
    let reset = small("mpv-reset", tr("settings:playerMpvReset"), t).on_press(|s: &mut State| {
        s.edit_settings(|settings| {
            settings.player.mpv = Settings::default().player.mpv;
            settings.player.custom_args.clear();
        });
    });
    let boosts = BOOSTS
        .map(|level| match level {
            "100" => (level, tr("settings:playerMpvVolumeBoostOff").to_owned()),
            _ => (
                level,
                tf("settings:playerMpvVolumeBoostLevel", &[("level", level)]),
            ),
        })
        .into();
    let modes = choices([
        ("last", "settings:playerMpvVolumeModeLast"),
        ("max", "settings:playerMpvVolumeModeMax"),
        ("custom", "settings:playerMpvVolumeModeCustom"),
    ]);
    let boost_label = tr("settings:playerMpvVolumeBoost");
    let mode_label = tr("settings:playerMpvVolumeMode");
    let boost = mpv.volume_boost.to_string();
    let mut rows = vec![
        row()
            .w_full()
            .py(13.6)
            .gap(20.0)
            .center_y()
            .border_sides([0.0, 0.0, 1.0, 0.0], t.border)
            .child(
                col()
                    .grow(1.0)
                    .flex_basis(0.0)
                    .min_w(0.0)
                    .gap(3.0)
                    .child(line(
                        tr("settings:playerMpvPresets"),
                        13.6,
                        SEMIBOLD,
                        t.text,
                    ))
                    .child(paragraph(
                        tr("settings:playerMpvPresetsLede"),
                        12.0,
                        t.muted,
                    )),
            )
            .child(reset),
        preset(
            "mpv-border",
            "settings:playerMpvNoBorder",
            mpv.no_border,
            |s| {
                s.player.mpv.no_border ^= true;
            },
        ),
        preset(
            "mpv-aspect",
            "settings:playerMpvNoKeepaspect",
            mpv.no_keepaspect_window,
            |s| {
                s.player.mpv.no_keepaspect_window ^= true;
            },
        ),
        preset(
            "mpv-maximized",
            "settings:playerMpvMaximized",
            mpv.window_maximized,
            |s| {
                s.player.mpv.window_maximized ^= true;
            },
        ),
        preset(
            "mpv-reload",
            "settings:playerMpvLoopReload",
            mpv.loop_reload,
            |s| {
                s.player.mpv.loop_reload ^= true;
            },
        ),
        preset(
            "mpv-catch-up",
            "settings:playerMpvAutoCatchUp",
            mpv.auto_catch_up,
            |s| {
                s.player.mpv.auto_catch_up ^= true;
            },
        ),
        preset(
            "mpv-cache",
            "settings:playerMpvCacheRewind",
            mpv.cache_rewind,
            |s| {
                s.player.mpv.cache_rewind ^= true;
            },
        ),
        rewind_store_row(&s.settings.player, s.open_panel == Some(DISK_HELP), t),
        rewind_row(&s.settings.player, t),
        setting_row(
            mode_label,
            tr("settings:playerMpvVolumeModeHint"),
            select(
                "volume-mode",
                mode_label,
                mpv.volume_mode.as_str(),
                modes,
                t,
                |s, picked| {
                    let mode = VolumeMode::parse(picked);
                    s.edit_settings(|settings| settings.player.mpv.volume_mode = mode);
                },
            ),
            t,
        ),
        setting_row(
            boost_label,
            tr("settings:playerMpvVolumeBoostHint"),
            select(
                "volume-boost",
                boost_label,
                &boost,
                boosts,
                t,
                |s, picked| {
                    let level = picked.parse().unwrap_or(100.0);
                    s.edit_settings(|settings| settings.player.mpv.volume_boost = level);
                },
            ),
            t,
        ),
    ];
    if mpv.volume_mode == VolumeMode::Custom {
        let label = tr("settings:playerMpvVolumeCustom");
        let hint = tf("settings:playerMpvVolumeCustomHint", &[("maximum", &boost)]);
        rows.push(setting_row(
            label,
            &hint,
            draft_field(s, Draft::Volume, label, "100", t),
            t,
        ));
    }
    rows
}

fn player_tab(s: &State, t: &Theme) -> Vec<El> {
    let player = &s.settings.player;
    let path_label = tr("settings:playerCustomPath");
    let args_label = tr("settings:playerCustomArgs");
    let input_label = tr("settings:playerInput");
    let inputs = choices([
        ("default", "settings:playerInputDefault"),
        ("fifo", "settings:playerInputFifo"),
        ("http", "settings:playerInputHttp"),
    ]);
    let mut rows = vec![setting_row(
        tr("settings:playerId"),
        "",
        player_control(s, t),
        t,
    )];
    if player.id == PlayerId::Custom {
        let path = row()
            .gap(8.0)
            .center_y()
            .child(
                draft_field(s, Draft::PlayerPath, path_label, "", t)
                    .grow(1.0)
                    .flex_basis(0.0)
                    .min_w(0.0),
            )
            .child(small("browse-player", tr("settings:browseFile"), t).on_press(browse_player));
        rows.push(setting_row(
            path_label,
            tr("settings:playerCustomPathHint"),
            path,
            t,
        ));
    }
    if player.id == PlayerId::Mpv {
        rows.extend(mpv_rows(s, t));
    }
    rows.extend([
        setting_row(
            args_label,
            tr("settings:playerCustomArgsHint"),
            draft_field(s, Draft::PlayerArgs, args_label, "", t),
            t,
        ),
        setting_row(
            input_label,
            tr("settings:playerInputHint"),
            select(
                "player-input",
                input_label,
                player.input.as_str(),
                inputs,
                t,
                |s, picked| {
                    let input = PlayerInput::parse(picked);
                    s.edit_settings(|settings| settings.player.input = input);
                },
            ),
            t,
        ),
        check(
            "player-no-close",
            tr("settings:playerNoClose"),
            "",
            s.settings.streaming.player_no_close,
            true,
            t,
            |s| s.streaming.player_no_close ^= true,
        ),
    ]);
    rows
}

fn chat_tab(s: &State, t: &Theme) -> Vec<El> {
    let label = tr("settings:chatProvider");
    let providers = choices([
        ("embedded", "settings:chatEmbedded"),
        ("chatterino", "settings:chatChatterino"),
    ]);
    let current = s.settings.chat.provider.as_str();
    vec![
        check(
            "chat-enabled",
            tr("settings:chatEnabled"),
            tr("settings:chatEnabledHint"),
            s.settings.chat.enabled,
            true,
            t,
            |s| s.chat.enabled ^= true,
        ),
        setting_row(
            label,
            tr("settings:chatProviderHint"),
            select(
                "chat-provider",
                label,
                current,
                providers,
                t,
                |s, picked| {
                    let provider = ChatProvider::parse(picked);
                    s.edit_settings(|settings| settings.chat.provider = provider);
                },
            ),
            t,
        ),
    ]
}

/// Login on the left, its controls on the right.
fn login_row(login: &str, controls: Vec<El>, t: &Theme) -> El {
    let channel = login.to_owned();
    let link = line(login, 13.6, SEMIBOLD, t.accent_light)
        .key(format!("open-{login}"))
        .role("link")
        .focusable(true)
        .press_on_return()
        .cursor(Cursor::Pointer)
        .focus_ring(2.0, 1.0, t.accent_light)
        .on_press(move |s: &mut State| s.go(Route::Channel(channel.clone())));
    row()
        .key(format!("login-{login}"))
        .w_full()
        .py(9.6)
        .gap(10.0)
        .center_y()
        .border_sides([0.0, 0.0, 1.0, 0.0], t.border)
        .child(link)
        .child(spacer())
        .children(controls)
}

fn add_mute(s: &mut State) {
    let Some(login) = login_of(&s.form.mute_login) else {
        return;
    };
    s.form.mute_login.clear();
    s.edit_settings(|settings| {
        let muted = &mut settings.notifications.muted_followed;
        if !muted.contains(&login) {
            muted.push(login);
        }
    });
}

fn notifications_tab(s: &State, t: &Theme) -> Vec<El> {
    let on = &s.settings.notifications;
    let label = tr("settings:channelLogin");
    let input = plain_input(&s.form.mute_login, "mute-login".into(), label, label, t)
        .on_edit(|s: &mut State| &mut s.form.mute_login)
        .on_submit(|s: &mut State, _: &mut Tx| add_mute(s));
    let add = row()
        .gap(8.0)
        .center_y()
        .child(boxed(input, t).grow(1.0).flex_basis(0.0).min_w(0.0))
        .child(
            small("mute-add", tr("settings:mutedFollowedAdd"), t)
                .off(login_of(&s.form.mute_login).is_none())
                .on_press(add_mute),
        );
    let mut rows = vec![
        check(
            "followed-online",
            tr("settings:followedOnline"),
            tr("settings:followedOnlineHint"),
            on.followed_online,
            true,
            t,
            |s| s.notifications.followed_online ^= true,
        ),
        setting_row(
            tr("settings:mutedFollowed"),
            tr("settings:mutedFollowedHint"),
            add,
            t,
        ),
    ];
    if on.muted_followed.is_empty() {
        rows.push(paragraph(tr("settings:mutedFollowedEmpty"), 13.0, t.muted).py(12.0));
    }
    rows.extend(on.muted_followed.iter().map(|login| {
        let muted = login.clone();
        let unmute = small(
            format!("unmute-{login}"),
            tr("settings:mutedFollowedUnmute"),
            t,
        )
        .on_press(move |s: &mut State| {
            s.edit_settings(|settings| {
                settings
                    .notifications
                    .muted_followed
                    .retain(|login| *login != muted);
            });
        });
        login_row(login, vec![unmute], t)
    }));
    rows
}

type Shortcut = (&'static str, &'static str, fn(&mut Hotkeys) -> &mut String);

const SHORTCUTS: [Shortcut; 6] = [
    ("key-refresh", "settings:hotkeyRefresh", |keys| {
        &mut keys.refresh
    }),
    ("key-search", "settings:hotkeyFocusSearch", |keys| {
        &mut keys.focus_search
    }),
    ("key-stop", "settings:hotkeyStopAll", |keys| {
        &mut keys.stop_all
    }),
    ("key-settings", "settings:hotkeyOpenSettings", |keys| {
        &mut keys.open_settings
    }),
    ("key-monitor", "settings:hotkeyCycleDockMonitor", |keys| {
        &mut keys.cycle_dock_monitor
    }),
    ("key-quit", "settings:hotkeyQuit", |keys| &mut keys.quit),
];

/// Shows a shortcut, and takes the next key press as the new one while focused.
fn shortcut_field(keys: &Hotkeys, (key, label, access): Shortcut, t: &Theme) -> El {
    let label = tr(label);
    let mut keys = keys.clone();
    let shown = std::mem::take(access(&mut keys));
    let color = if shown.is_empty() { t.faint } else { t.text };
    let text = if shown.is_empty() {
        "—"
    } else {
        shown.as_str()
    };
    let input = row()
        .key(key)
        .role("button")
        .label(format!("{label}: {text}"))
        .focusable(true)
        .cursor(Cursor::Pointer)
        .focus_ring(2.0, 0.0, t.accent)
        .h(36.0)
        .px(11.0)
        .center_y()
        .radius(RADIUS)
        .fill(t.sunken)
        .border(1.0, t.border)
        .child(line(text, 13.6, REGULAR, color).a11y_hidden())
        .on_press(move |_: &mut State, tx: &mut Tx| tx.focus(key, true))
        .on_key(move |s: &mut State, event, _| {
            let combo = match event.key {
                Key::Tab => return false,
                Key::Escape => String::new(),
                _ => match hotkeys::combo(event) {
                    Some(combo) => combo,
                    // Keep other keys from acting on the page meanwhile.
                    None => return true,
                },
            };
            s.edit_settings(|settings| *access(&mut settings.hotkeys) = combo);
            true
        });
    setting_row(label, "", input, t)
}

fn hotkeys_tab(s: &State, t: &Theme) -> Vec<El> {
    let hint = paragraph(tr("settings:hotkeysHint"), 13.0, t.muted).py(12.0);
    let fields = SHORTCUTS.map(|shortcut| shortcut_field(&s.settings.hotkeys, shortcut, t));
    std::iter::once(hint).chain(fields).collect()
}

fn add_override(s: &mut State) {
    let quality = s.form.channel_quality.text.trim().to_owned();
    let Some(login) = login_of(&s.form.channel_login).filter(|_| !quality.is_empty()) else {
        return;
    };
    s.form.channel_login.clear();
    s.form.channel_quality.clear();
    s.edit_settings(|settings| {
        settings.edit_channel(&login, |channel| channel.quality = Some(quality));
    });
}

fn channels_tab(s: &State, t: &Theme) -> Vec<El> {
    let (login, quality) = (tr("settings:channelLogin"), tr("settings:channelQuality"));
    let submit = |s: &mut State, _: &mut Tx| add_override(s);
    let login_input = plain_input(
        &s.form.channel_login,
        "channel-login".into(),
        login,
        login,
        t,
    )
    .on_edit(|s: &mut State| &mut s.form.channel_login)
    .on_submit(submit);
    let quality_input = plain_input(
        &s.form.channel_quality,
        "channel-quality".into(),
        quality,
        "720p,720p60",
        t,
    )
    .on_edit(|s: &mut State| &mut s.form.channel_quality)
    .on_submit(submit);
    let ready =
        login_of(&s.form.channel_login).is_some() && !s.form.channel_quality.text.trim().is_empty();
    let half = |input: El| boxed(input, t).grow(1.0).flex_basis(0.0).min_w(0.0);
    let add = row()
        .w_full()
        .py(12.0)
        .gap(8.0)
        .center_y()
        .border_sides([0.0, 0.0, 1.0, 0.0], t.border)
        .child(half(login_input))
        .child(half(quality_input))
        .child(
            small("override-add", tr("settings:channelAdd"), t)
                .off(!ready)
                .on_press(add_override),
        );
    let mut rows = vec![
        paragraph(tr("settings:channelsHint"), 13.0, t.muted).py(12.0),
        add,
    ];
    let overrides: Vec<_> = s
        .settings
        .channels
        .iter()
        .filter(|(_, channel)| channel.quality.is_some())
        .collect();
    if overrides.is_empty() {
        rows.push(paragraph(tr("settings:channelEmpty"), 13.0, t.muted).py(12.0));
    }
    rows.extend(overrides.into_iter().map(|(login, _)| {
        let field = draft_field(s, Draft::Channel(login.clone()), quality, "best", t).w(180.0);
        let channel = login.clone();
        let remove = small(
            format!("override-remove-{login}"),
            tr("settings:channelRemove"),
            t,
        )
        .on_press(move |s: &mut State| {
            s.edit_settings(|settings| {
                settings.edit_channel(&channel, |channel| channel.quality = None);
            });
        });
        login_row(login, vec![field, remove], t)
    }));
    rows
}

/// Open one of the diagnostics folders in Explorer.
fn open_folder(folder: fn() -> PathBuf) {
    crate::host::runtime().spawn_blocking(move || {
        crate::diagnostics::ensure_dirs();
        let _ = std::process::Command::new("explorer").arg(folder()).spawn();
    });
}

fn json_dialog(title: &str) -> FileDialogOptions {
    FileDialogOptions {
        title: tr(title).into(),
        ..FileDialogOptions::default()
    }
    .filter("JSON", &["json"])
}

fn export(_: &mut State, tx: &mut Tx) {
    let options = FileDialogOptions {
        file_name: Some("rillmux-settings.json".into()),
        ..json_dialog("settings:exportSettings")
    };
    tx.save_file(options, |s: &mut State, reply, _: &mut Tx| {
        let Ok(Some(path)) = reply else { return };
        let text = serde_json::to_string_pretty(&s.settings).map_err(|e| e.to_string());
        let saved = text.and_then(|text| std::fs::write(path, text).map_err(|e| e.to_string()));
        s.form.error = saved.err();
    });
}

fn import(_: &mut State, tx: &mut Tx) {
    let options = json_dialog("settings:importSettings");
    tx.open_file(options, |s: &mut State, reply, _: &mut Tx| {
        let Ok(Some(path)) = reply else { return };
        let text = std::fs::read_to_string(path).map_err(|e| e.to_string());
        let parsed = text.and_then(|text| {
            let raw: serde_json::Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
            // Anything else would quietly reset every setting.
            raw.is_object()
                .then_some(raw)
                .ok_or_else(|| "Not a settings file".to_owned())
        });
        match parsed {
            Ok(raw) => {
                s.form.error = None;
                s.edit_settings(|settings| *settings = Settings::migrate(&raw));
                sync_dock(s);
            }
            Err(error) => s.form.error = Some(error),
        }
    });
}

fn general_tab(s: &State, t: &Theme) -> Vec<El> {
    let gui = &s.settings.gui;
    let folders = row()
        .gap(8.0)
        .justify_end()
        .child(
            small("open-logs", tr("settings:openLogs"), t)
                .on_press(|_: &mut State| open_folder(crate::diagnostics::logs_dir)),
        )
        .child(
            small("open-crashes", tr("settings:openCrashes"), t)
                .on_press(|_: &mut State| open_folder(crate::diagnostics::crashes_dir)),
        );
    let files = row()
        .gap(8.0)
        .justify_end()
        .child(small("export", tr("settings:exportSettings"), t).on_press(export))
        .child(small("import", tr("settings:importSettings"), t).on_press(import));
    let mut rows = vec![
        check(
            "sentry",
            tr("settings:sentryEnabled"),
            tr("settings:sentryHint"),
            s.settings.sentry_enabled,
            true,
            t,
            |s| s.sentry_enabled ^= true,
        ),
        check(
            "debug-mode",
            tr("settings:debugMode"),
            tr("settings:debugModeHint"),
            gui.debug_mode,
            true,
            t,
            |s| s.gui.debug_mode ^= true,
        ),
    ];
    if gui.debug_mode {
        let on = &gui.debug_categories;
        let category =
            |key, label: &str, on, toggle| check(key, tr(label), "", on, true, t, toggle);
        rows.extend([
            col()
                .w_full()
                .py(13.6)
                .gap(3.0)
                .border_sides([0.0, 0.0, 1.0, 0.0], t.border)
                .child(line(tr("settings:debugOutput"), 13.6, SEMIBOLD, t.text))
                .child(paragraph(tr("settings:debugOutputHint"), 12.0, t.muted)),
            category("debug-windows", "settings:debugWindows", on.windows, |s| {
                s.gui.debug_categories.windows ^= true;
            }),
            category(
                "debug-credit",
                "settings:debugPointsCredit",
                on.points_credit,
                |s| {
                    s.gui.debug_categories.points_credit ^= true;
                },
            ),
            category(
                "debug-claim",
                "settings:debugPointsClaim",
                on.points_claim,
                |s| {
                    s.gui.debug_categories.points_claim ^= true;
                },
            ),
            category("debug-rewards", "settings:debugRewards", on.rewards, |s| {
                s.gui.debug_categories.rewards ^= true;
            }),
            category("debug-polls", "settings:debugPolls", on.polls, |s| {
                s.gui.debug_categories.polls ^= true;
            }),
            category("debug-raids", "settings:debugRaids", on.raids, |s| {
                s.gui.debug_categories.raids ^= true;
            }),
        ]);
    }
    rows.push(setting_row("", "", folders, t));
    rows.push(setting_row("", "", files, t));
    rows.extend(
        s.form
            .error
            .as_deref()
            .map(|error| paragraph(error, 13.0, t.danger_text).py(12.0)),
    );
    rows
}

fn tab_button(tab: Tab, label: &str, active: bool, t: &Theme) -> El {
    let (weight, color) = if active {
        (SEMIBOLD, t.text)
    } else {
        (REGULAR, t.muted)
    };
    let entry = row()
        .key(format!("tab-{tab:?}"))
        .role("tab")
        .label(tr(label))
        .checked(active)
        .focusable(true)
        .press_on_return()
        .cursor(Cursor::Pointer)
        .focus_ring(2.0, 0.0, t.accent_light)
        .w_full()
        .min_h(40.0)
        .px(12.0)
        .center_y()
        .radius(RADIUS)
        .child(line(tr(label), 14.7, weight, color).a11y_hidden())
        .on_press(move |s: &mut State| s.form.tab = tab);
    if active {
        entry.fill(t.nav_active)
    } else {
        entry.hover_fill(t.nav_hover)
    }
}

pub fn page(s: &State, _: &Cx<State>, t: &Theme, layer: &mut Vec<El>) -> El {
    let tab = s.form.tab;
    let (key, mut rows) = match tab {
        Tab::Interface => ("settings-interface", interface(s, t)),
        Tab::Streaming => ("settings-streaming", streaming_tab(s, t)),
        Tab::Player => ("settings-player", player_tab(s, t)),
        Tab::Chat => ("settings-chat", chat_tab(s, t)),
        Tab::Notifications => ("settings-notifications", notifications_tab(s, t)),
        Tab::Hotkeys => ("settings-hotkeys", hotkeys_tab(s, t)),
        Tab::Channels => ("settings-channels", channels_tab(s, t)),
        Tab::General => ("settings-general", general_tab(s, t)),
    };
    // The card's own edge closes the last row.
    if let Some(last) = rows.pop() {
        rows.push(last.border_sides([0.0; 4], t.border));
    }
    if tab == Tab::Player && s.open_panel == Some(HELP) {
        layer.extend(install_panel(s, t));
    }
    if tab == Tab::Player && s.open_panel == Some(DISK_HELP) {
        layer.push(disk_panel(s, t));
    }
    let title = Tab::ALL
        .iter()
        .find(|(id, _)| *id == tab)
        .map_or("", |(_, label)| tr(label));
    let tabs = col()
        .w(196.0)
        .pl(PAGE_X)
        .pt(15.2)
        .gap(3.0)
        .children(Tab::ALL.map(|(id, label)| tab_button(id, label, id == tab, t)));
    let group = col()
        .w_full()
        .px(16.0)
        .py(3.2)
        .radius(CARD)
        .fill(t.elevated)
        .border(1.0, t.border)
        .children(rows);
    let content = col()
        .gap(12.0)
        .child(line(title, 16.3, SEMIBOLD, t.text).role("heading"))
        .child(group);
    col()
        .w_full()
        .h_full()
        .child(subbar(
            tr("routes:settingsTitle"),
            tr("routes:settingsLede"),
            t,
            vec![],
        ))
        .child(
            row()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .gap(18.0)
                .child(tabs)
                // Keyed by tab, so each one starts at its top.
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .h_full()
                        .child(scroll_body(key, content, t)),
                ),
        )
}
