//! The whole window driven by keys, clicks and the wheel.

use rune::{App, AppSpec, Env, Key, KeyEvent, Mods, Runtime};

use super::scenes;
use crate::feed::Feed;
use crate::settings::{DiskLimit, FollowedView, OpenMode, PlayerInput, RewindStore};
use crate::settings_form::Tab;
use crate::state::{Route, State};

type Rt = Runtime<State>;
type Edit = fn(&mut State);

fn open(edit: Edit) -> Rt {
    open_at(880.0, edit)
}
fn focus(rt: &Rt) -> Option<String> {
    rt.elements()
        .into_iter()
        .find(|e| e.focused)
        .and_then(|e| e.key)
}
fn open_at(height: f32, edit: Edit) -> Rt {
    open_sized((1280.0, height), edit)
}
fn open_sized(size: (f32, f32), edit: Edit) -> Rt {
    let mut spec = AppSpec::new("Rillmux", (1280.0, 880.0), State::default, super::view);
    spec.on_key = Some(crate::hotkeys::on_key);
    let mut rt = App::new(spec).headless_runtime(size, Env::new(true, 1.0));
    scenes::followed(&mut rt.state);
    edit(&mut rt.state);
    rt.stale();
    settle(&mut rt);
    rt
}
fn settle(rt: &mut Rt) {
    for _ in 0..40 {
        rt.frame(1.0 / 30.0);
    }
}
fn key(rt: &mut Rt, key: Key) {
    rt.key(KeyEvent {
        key,
        mods: Mods::default(),
    });
    settle(rt);
}
fn ctrl(rt: &mut Rt, c: char) {
    let mods = Mods {
        ctrl: true,
        cmd: true,
        ..Mods::default()
    };
    rt.key(KeyEvent {
        key: Key::Command(c),
        mods,
    });
    settle(rt);
}
fn click(rt: &mut Rt, k: &str) {
    let (x, y) = rt.find(k).unwrap_or_else(|| panic!("{k} is not shown"));
    press(rt, x, y);
}
fn press(rt: &mut Rt, x: f32, y: f32) {
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    settle(rt);
}
fn rect(rt: &Rt, k: &str) -> Option<[f32; 4]> {
    rt.elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some(k))
        .map(|e| e.rect)
}
fn shows(rt: &Rt, words: &str) -> bool {
    rt.elements()
        .iter()
        .any(|e| e.text.as_deref().is_some_and(|t| t.contains(words)))
}

fn bottom(rect: [f32; 4]) -> f32 {
    rect[1] + rect[3]
}
fn wheel_down(rt: &mut Rt, over: [f32; 4]) {
    for _ in 0..60 {
        rt.wheel(over[0] + 300.0, over[1] + 60.0, -120.0);
        rt.frame(1.0 / 30.0);
    }
    settle(rt);
}
fn pin_all(s: &mut State) {
    let pins = &mut s.settings.gui.pinned_followed;
    *pins = (0..23).map(|n| format!("streamer{n}")).collect();
}
fn list(s: &mut State) {
    s.settings.gui.followed_view = FollowedView::List;
}

#[test]
fn empty_watching_page_leads_to_streams() {
    let mut rt = open(|s| s.route = Route::Watching);
    click(&mut rt, "browse");
    assert_eq!(rt.state.route, Route::Streams);
}

#[test]
fn ctrl_f_searches_the_followed_page() {
    let mut rt = open(|_| {});
    assert!(shows(&rt, "Ctrl+F"));
    ctrl(&mut rt, 'f');
    assert_eq!(focus(&rt).as_deref(), Some("followed-search"));
    assert_eq!(rt.state.route, Route::Followed);
    key(&mut rt, Key::Text("zzz".into()));
    ctrl(&mut rt, 'f');
    key(&mut rt, Key::Text("y".into()));
    assert_eq!(rt.state.followed_search.text, "y", "it selects the text");
}

#[test]
fn ctrl_f_keeps_the_job_the_user_gave_it() {
    let mut rt = open(|s| s.settings.hotkeys.open_settings = "Ctrl+F".into());
    assert!(!shows(&rt, "Ctrl+F"));
    ctrl(&mut rt, 'f');
    assert_eq!(rt.state.route, Route::Settings);
}

#[test]
fn escape_empties_the_search_and_leaves_the_filter() {
    let mut rt = open(|s| s.settings.gui.hide_mature_followed = true);
    ctrl(&mut rt, 'f');
    key(&mut rt, Key::Text("zzz".into()));
    assert!(rect(&rt, "clear-search").is_some());
    assert!(rect(&rt, "edit-filters").is_some());
    key(&mut rt, Key::Escape);
    assert_eq!(rt.state.followed_search.text, "");
    assert_eq!(focus(&rt).as_deref(), Some("followed-search"));

    key(&mut rt, Key::Text("zzz".into()));
    click(&mut rt, "clear-search");
    assert_eq!(rt.state.followed_search.text, "");
    assert_eq!(focus(&rt).as_deref(), Some("followed-search"));
    assert!(rt.state.settings.gui.hide_mature_followed);

    click(&mut rt, "followed-filters");
    key(&mut rt, Key::Escape);
    assert_eq!(rt.state.open_panel, None);
    assert_eq!(focus(&rt).as_deref(), Some("followed-filters"));
}

#[test]
fn list_rows_are_never_cut() {
    for height in [700.0, 731.0, 760.0, 803.0, 880.0, 1000.0] {
        let rt = open_at(height, list);
        let area = bottom(rect(&rt, "followed-list").unwrap());
        let rows = rt.elements().into_iter().filter(|e| {
            let key = e.key.as_deref().unwrap_or_default();
            key.starts_with("followed-row-")
        });
        let last = rows.map(|e| bottom(e.rect)).fold(0.0, f32::max);
        assert!(last > 0.0 && last <= area, "{height}: {last} > {area}");
    }
}

#[test]
fn a_row_opens_one_detail_at_a_time() {
    let mut rt = open(list);
    click(&mut rt, "followed-title-s0");
    assert!(rect(&rt, "followed-detail-s0").is_some());
    // The keyboard reaches the title, which now has the focus.
    key(&mut rt, Key::Enter);
    assert!(rect(&rt, "followed-detail-s0").is_none());
    key(&mut rt, Key::Enter);
    assert!(rect(&rt, "followed-detail-s0").is_some());

    // Beside the title, the row does the same.
    let row = rect(&rt, "followed-row-s1").unwrap();
    press(&mut rt, row[0] + row[2] * 0.62, row[1] + row[3] / 2.0);
    assert!(rect(&rt, "followed-detail-s0").is_none());
    assert!(rect(&rt, "followed-detail-s1").is_some());
    assert_eq!(rt.state.route, Route::Followed);
}

#[test]
fn details_of_the_last_row_scroll_into_view() {
    let mut rt = open(list);
    let rows = rt.elements().into_iter().filter_map(|e| e.key);
    let last = rows
        .filter_map(|key| key.strip_prefix("followed-title-").map(str::to_owned))
        .next_back()
        .unwrap();
    let area = rect(&rt, "followed-list").unwrap();
    click(&mut rt, &format!("followed-title-{last}"));
    let detail = rect(&rt, &format!("followed-detail-{last}")).unwrap();
    assert!(detail[1] >= area[1] && bottom(detail) <= bottom(area) + 0.5);
}

#[test]
fn every_pinned_channel_can_be_reached() {
    let grid = open(pin_all);
    let rows = open(|s| {
        list(s);
        pin_all(s);
    });
    for (mut rt, last) in [(grid, "pin-card-s22"), (rows, "pin-row-s22")] {
        let pins = rect(&rt, "pins").unwrap();
        wheel_down(&mut rt, pins);
        let shown = rect(&rt, last).unwrap_or_else(|| panic!("{last} is out of reach"));
        assert!(shown[1] >= pins[1] - 1.0 && bottom(shown) <= bottom(pins) + 1.0);
        assert_eq!(rect(&rt, "pins"), Some(pins), "the page stays put");
    }
}

#[test]
fn a_closed_menu_gives_the_focus_back() {
    let mut rt = open(|_| {});
    click(&mut rt, "followed-more-s0");
    assert!(rt.popup_menu().is_some());
    rt.resolve_popup(None).unwrap();
    settle(&mut rt);
    assert_eq!(focus(&rt).as_deref(), Some("followed-more-s0"));
}

#[test]
fn failed_empty_and_waiting_lists_differ() {
    let rt = open(|s| {
        s.followed = Feed::default();
        s.followed.error = Some(crate::http::NETWORK_UNAVAILABLE.into());
    });
    assert!(shows(&rt, "Couldn\u{2019}t load your followed channels."));
    assert!(shows(&rt, "Check your internet connection"));
    assert!(!shows(&rt, crate::http::NETWORK_UNAVAILABLE));
    assert!(rect(&rt, "retry").is_some());

    let rt = open(|s| s.followed = Feed::loaded(Vec::new()));
    assert!(shows(&rt, "No followed channels are live right now."));
    assert!(rect(&rt, "retry").is_none());

    let rt = open(|s| {
        s.auth.session = None;
        s.auth.loading = true;
    });
    assert!(rect(&rt, "followed-loading").is_some());
    assert!(!shows(&rt, "Log in to see"));
}

#[test]
fn part_of_the_list_is_counted_as_such() {
    let rt = open(|_| {});
    let whole = rt.state.followed.items.len().to_string();
    assert!(rt
        .elements()
        .iter()
        .any(|e| e.text.as_ref() == Some(&whole)));
    let rt = open(|s| s.followed.partial = true);
    assert!(shows(&rt, &format!("{whole}+")));
}

#[test]
fn scroll_bars_are_drawn_inside_the_window() {
    let pages: [(&str, Edit); 4] = [
        ("streams", |s| {
            s.route = Route::Streams;
            s.streams = Feed::loaded(s.followed.items.clone());
        }),
        ("settings", |s| {
            s.route = Route::Settings;
            s.form.tab = crate::settings_form::Tab::Streaming;
        }),
        ("pins", pin_all),
        ("detail", |s| {
            list(s);
            s.open_row = Some("s0".into());
        }),
    ];
    for (page, edit) in pages {
        let rt = open_at(700.0, edit);
        // A bar has no height while everything fits.
        let bars = rt.elements().into_iter().filter(|e| {
            e.key.as_deref() == Some("scroll-bar") && e.rect[0] > 300.0 && e.rect[3] > 0.0
        });
        let bars: Vec<_> = bars.map(|e| e.rect).collect();
        assert!(!bars.is_empty(), "{page} has none");
        for [x, _, width, _] in bars {
            assert!(x + width <= 1280.0, "{page}: {x}");
        }
    }
}

#[test]
fn open_streams_stay_readable_beside_the_chat() {
    let place = |width: f32| {
        let rt = open_sized((width, 700.0), |s| {
            s.route = Route::Watching;
            s.settings.streaming.stream_open_mode = OpenMode::Multistream;
            s.watching.sessions = vec![scenes::session("fourteen_chars", "ready")];
            s.watching.slots = vec!["fourteen_chars".into()];
        });
        let about = rect(&rt, "about-fourteen_chars").unwrap();
        (about, rect(&rt, "stop-fourteen_chars").unwrap())
    };
    let (about, stop) = place(1024.0);
    assert!(about[2] >= 228.0 && stop[1] >= bottom(about), "below");
    let (about, stop) = place(1280.0);
    assert!(stop[1] < bottom(about), "beside");
}

#[test]
fn escape_in_an_empty_search_keeps_the_page() {
    let mut rt = open(|s| s.followed_page = 2);
    ctrl(&mut rt, 'f');
    key(&mut rt, Key::Escape);
    assert_eq!(rt.state.followed_page, 2);

    ctrl(&mut rt, 'f');
    key(&mut rt, Key::Text("streamer".into()));
    assert_eq!(rt.state.followed_page, 1);
    rt.state.followed_page = 2;
    key(&mut rt, Key::Escape);
    assert_eq!(rt.state.followed_page, 1);
}

#[test]
fn a_stream_is_looked_up_only_while_the_pointer_rests_on_it() {
    let mut rt = open(|_| {});
    let card = rt
        .elements()
        .into_iter()
        .find(|e| e.key.as_deref().is_some_and(|k| k.contains("-card-")))
        .expect("a stream card");
    let [x, y, w, h] = card.rect;
    assert_eq!(rt.state.watching.hovered, None);
    rt.pointer_move(x + w / 2.0, y + h / 2.0);
    settle(&mut rt);
    assert!(rt.state.watching.hovered.is_some());
    rt.pointer_move(2.0, 2.0);
    settle(&mut rt);
    assert_eq!(rt.state.watching.hovered, None);
}

#[test]
fn choosing_the_rewind_buffer_moves_nothing() {
    let mut rt = open(|s| {
        s.route = Route::Settings;
        s.form.tab = Tab::Player;
    });
    let below = rect(&rt, "volume-mode");
    assert!(below.is_some());
    click(&mut rt, "mpv-rewind-store");
    rt.resolve_popup(Some("disk")).unwrap();
    settle(&mut rt);
    assert_eq!(rect(&rt, "volume-mode"), below);
    click(&mut rt, "mpv-rewind");
    rt.resolve_popup(Some("25")).unwrap();
    settle(&mut rt);
    assert_eq!(
        rt.state.settings.player.mpv.rewind_disk,
        DiskLimit::TwentyFive
    );
    assert_eq!(rect(&rt, "volume-mode"), below);
    click(&mut rt, "mpv-cache");
    assert!(!rt.state.settings.player.mpv.cache_rewind);
    assert_eq!(rect(&rt, "volume-mode"), below);
}

#[test]
fn an_input_the_disk_cannot_use_is_explained() {
    let rt = open(|s| {
        s.route = Route::Settings;
        s.form.tab = Tab::Player;
        s.settings.player.mpv.rewind_store = RewindStore::Disk;
    });
    assert!(shows(&rt, "10 GB on disk"));
    let below = rect(&rt, "volume-mode");
    let mut rt = open(|s| {
        s.route = Route::Settings;
        s.form.tab = Tab::Player;
        s.settings.player.mpv.rewind_store = RewindStore::Disk;
        s.settings.player.input = PlayerInput::Http;
    });
    assert!(shows(&rt, "Disk only works while Player input"));
    assert!(shows(&rt, "60 MB memory"), "what really happens");
    assert_eq!(rect(&rt, "volume-mode"), below);
    click(&mut rt, "mpv-rewind-store");
    assert!(rt.popup_menu().is_none());
}

#[test]
fn the_disk_calculator_follows_its_answers() {
    let mut rt = open(|s| {
        s.route = Route::Settings;
        s.form.tab = Tab::Player;
    });
    click(&mut rt, "disk-help");
    assert!(shows(&rt, "At most 10.0 GB"), "the limit");
    assert!(shows(&rt, "up to 2.7 hours. Takes about 162 MB"));
    assert!(shows(&rt, "14.4 GB"), "4 hours of one stream at 8 Mbit/s");
    click(&mut rt, "disk-streams-2");
    click(&mut rt, "disk-hours-1");
    click(&mut rt, "disk-mbit-6");
    assert!(shows(&rt, "At most 5.4 GB"), "still below the limit");
}
