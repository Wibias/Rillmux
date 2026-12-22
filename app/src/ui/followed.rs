//! The Followed page: live channels, fitted to the window without scrolling.

use rune::{col, row, spacer, Cx, El, PopupItem, PopupMenu, ScrollSpec, Tx};

use super::browse::{content_width, login_required, notice, placeholder};
use super::components::*;
use super::stream;
use crate::followed::{arrange, page_buttons, paginate, visible_count, Arranged, Paging};
use crate::i18n::{t as tr, tf};
use crate::icons;
use crate::settings::{FollowedSort, FollowedView};
use crate::state::State;
use crate::theme::Theme;
use crate::twitch::Stream;

const FILTERS: &str = "followed-filters";
const LIST: &str = "followed-list";
pub const SEARCH: &str = "followed-search";
/// Narrower windows need the subtitle's room for the search field.
const LEDE_MIN: f32 = 1150.0;
const PIN_MIN: f32 = 256.0;
const PIN_ROW: f32 = 72.0;
const PIN_GAP: f32 = 8.0;
const PIN_HEAD: f32 = 38.4;

fn sort_label(sort: FollowedSort) -> &'static str {
    tr(match sort {
        FollowedSort::ViewersDesc => "routes:followedSortViewersDesc",
        FollowedSort::ViewersAsc => "routes:followedSortViewersAsc",
        FollowedSort::Uptime => "routes:followedSortUptime",
        FollowedSort::Name => "routes:followedSortName",
    })
}

fn open_sort_menu(s: &mut State, tx: &mut Tx) {
    let current = s.settings.gui.followed_sort;
    let mut menu = PopupMenu::new();
    for sort in [
        FollowedSort::ViewersDesc,
        FollowedSort::ViewersAsc,
        FollowedSort::Uptime,
        FollowedSort::Name,
    ] {
        menu = menu.item(PopupItem::new(sort.as_str(), sort_label(sort)).checked(sort == current));
    }
    tx.popup_menu(
        menu,
        "followed-sort",
        |s: &mut State, picked: Option<&str>, _: &mut Tx| {
            if let Some(picked) = picked {
                s.edit_settings(|settings| {
                    settings.gui.followed_sort = FollowedSort::parse(picked)
                });
                s.followed_page = 1;
            }
        },
    );
}

fn view_button(s: &State, view: FollowedView, t: &Theme) -> El {
    let (key, glyph, label) = match view {
        FollowedView::Grid => ("view-grid", &icons::GRID_VIEW, "routes:followedViewGrid"),
        FollowedView::List => ("view-list", &icons::LIST_VIEW, "routes:followedViewList"),
    };
    let active = s.settings.gui.followed_view == view;
    icon_button(key, glyph, tr(label), 37.6, active, t).on_press(move |s: &mut State| {
        s.edit_settings(|settings| settings.gui.followed_view = view);
        s.followed_page = 1;
    })
}

fn toolbar(s: &State, t: &Theme) -> El {
    let hide_mature = s.settings.gui.hide_mature_followed;
    let filters_label = if hide_mature {
        tr("routes:followedFiltersActive")
    } else {
        tr("routes:followedFilters")
    };
    let search = field(
        SEARCH,
        &s.followed_search,
        tr("routes:followedSearch"),
        Some(&icons::SEARCH),
        crate::hotkeys::local_search(&s.settings.hotkeys),
        t,
        |s| &mut s.followed_search,
        |_, _| {},
    );
    row()
        .grow(1.0)
        .min_w(0.0)
        .gap(8.8)
        .center_y()
        .child(search.grow(1.0).min_w(0.0))
        .child(
            icon_button(FILTERS, &icons::FILTER, filters_label, 37.6, hide_mature, t)
                .on_press(|s: &mut State| toggle_panel(s, FILTERS)),
        )
        .child(
            button(
                "followed-sort",
                sort_label(s.settings.gui.followed_sort),
                Look::Secondary,
                t,
            )
            .child(
                rune::icon(&icons::CHEVRON_DOWN, 14.0)
                    .color(t.muted)
                    .ml(6.0),
            )
            .h(37.6)
            .max_w(228.0)
            .on_press(open_sort_menu),
        )
        .child(view_button(s, FollowedView::Grid, t))
        .child(view_button(s, FollowedView::List, t))
        .child(
            icon_button(
                "followed-refresh",
                &icons::REFRESH,
                tr("common:refresh"),
                37.6,
                false,
                t,
            )
            .off(s.followed.fetching)
            .on_press(|s: &mut State| s.reload()),
        )
}

fn filters_panel(s: &State, t: &Theme) -> El {
    let on = s.settings.gui.hide_mature_followed;
    let content = check_row("hide-mature", tr("routes:followedHideMature"), on, t).on_press(
        |s: &mut State| {
            s.edit_settings(|settings| {
                settings.gui.hide_mature_followed = !settings.gui.hide_mature_followed;
            });
            s.followed_page = 1;
        },
    );
    popover(FILTERS, 224.0, t, col().child(content))
}

fn pin_card(s: &State, item: &Stream, width: f32, t: &Theme) -> El {
    let viewers = crate::format::viewers(item.viewer_count);
    let uptime = crate::format::uptime(&item.started_at, s.now);
    let meta = tf(
        "routes:streamViewersUptime",
        &[("viewers", &viewers), ("uptime", &uptime)],
    );
    let menu_stream = item.clone();
    row()
        .key(format!("pin-card-{}", item.id))
        .on_hover_change(stream::look_up(item))
        .size(width, PIN_ROW)
        .padding(6.4)
        .gap(8.8)
        .center_y()
        .radius(CARD)
        .fill(t.elevated)
        .border(1.0, t.border)
        .hover_group()
        .on_secondary_press(move |s: &mut State, press, tx| {
            stream::open_menu(s, &menu_stream, stream::MenuAt::Pointer(press), tx);
        })
        .child(stream::preview(s, item, "pin", 88.0, 26.0, t))
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(2.0)
                .child(line(stream::name(item), 13.6, BOLD, t.text))
                .child(line(item.title.as_str(), 12.0, REGULAR, t.text))
                .child(line(meta, 11.5, REGULAR, t.muted)),
        )
}

/// Pinned channels, at most 40% of the page and scrolling past that.
fn pins(s: &State, pinned: &[&Stream], width: f32, page_height: f32, t: &Theme) -> El {
    let collapsed = s.pins_collapsed;
    let label = tr(if collapsed {
        "routes:pinnedShow"
    } else {
        "routes:pinnedHide"
    });
    let glyph = if collapsed {
        &icons::CHEVRON_DOWN
    } else {
        &icons::CHEVRON_UP
    };
    let head = row()
        .w_full()
        .h(PIN_HEAD)
        .gap(8.0)
        .center_y()
        .child(rune::icon(&icons::PIN, 16.0).color(t.accent_light))
        .child(line(tr("routes:pinnedFavourites"), 13.6, SEMIBOLD, t.text))
        .child(line(pinned.len().to_string(), 12.0, REGULAR, t.muted))
        .child(spacer())
        .child(
            icon_button("pins-toggle", glyph, label, 28.0, false, t)
                .on_press(|s: &mut State| s.pins_collapsed = !s.pins_collapsed),
        );
    let body = if s.settings.gui.followed_view == FollowedView::List {
        col().w_full().children(
            pinned
                .iter()
                .map(|item| stream::list_row(s, item, "pin", t)),
        )
    } else {
        let columns = crate::followed::columns(width, PIN_MIN, PIN_GAP);
        let card = (width - PIN_GAP * (columns - 1) as f32) / columns as f32;
        col()
            .w_full()
            .gap(PIN_GAP)
            .children(pinned.chunks(columns).map(|chunk| {
                row()
                    .gap(PIN_GAP)
                    .children(chunk.iter().map(|item| pin_card(s, item, card, t)))
            }))
    };
    let list = col()
        .key("pins")
        .w_full()
        .max_h((page_height * 0.4 - PIN_HEAD).max(PIN_ROW))
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .child(body);
    col()
        .w_full()
        .mb(17.6)
        .child(head)
        .children((!collapsed).then(|| with_scroll_bar_beside(list, t)))
}

fn page_button(key: String, label: &str, help: &str, to: usize, enabled: bool, t: &Theme) -> El {
    button(key, label, Look::Secondary, t)
        .label(help)
        .h(28.0)
        .px(9.0)
        .off(!enabled)
        .on_press(move |s: &mut State| s.followed_page = to)
}

fn footer(s: &State, paging: &Paging, total: usize, has_pins: bool, t: &Theme) -> El {
    let key = match (s.followed.partial, has_pins) {
        (true, true) => "routes:followedLoadedUnpinned",
        (true, false) => "routes:followedLoaded",
        (false, true) => "routes:followedShowingUnpinned",
        (false, false) => "routes:followedShowing",
    };
    let (start, end) = ((paging.start + 1).to_string(), paging.end.to_string());
    let showing = tf(
        key,
        &[
            ("start", &start),
            ("end", &end),
            ("total", &total.to_string()),
        ],
    );
    let mut pager = row().gap(4.8).center_y();
    if paging.count > 1 {
        let (page, count) = (paging.page, paging.count);
        let step = |name: &str, glyph: &str, help: &str, to: usize| {
            page_button(format!("page-{name}"), glyph, tr(help), to, to != page, t)
        };
        pager = pager
            .child(step("first", "«", "routes:followedPageFirst", 1))
            .child(step(
                "prev",
                "‹",
                "routes:followedPagePrev",
                page.max(2) - 1,
            ))
            .children(page_buttons(paging).map(|number| {
                let label = number.to_string();
                let button = page_button(format!("page-{number}"), &label, &label, number, true, t);
                if number == page {
                    button.fill(t.accent_soft).border(1.0, t.accent_line)
                } else {
                    button
                }
            }))
            .child(step(
                "next",
                "›",
                "routes:followedPageNext",
                (page + 1).min(count),
            ))
            .child(step("last", "»", "routes:followedPageLast", count));
    }
    row()
        .w_full()
        .min_h(32.0)
        .pt(8.0)
        .center_y()
        .justify_between()
        .child(line(showing, 12.5, REGULAR, t.muted))
        .child(pager)
}

/// Nothing matches: say why, and offer the way out.
fn no_match(s: &State, t: &Theme) -> El {
    let edit = button(
        "edit-filters",
        tr("routes:followedEditFilters"),
        Look::Secondary,
        t,
    )
    .on_press(|s: &mut State| s.open_panel = Some(FILTERS));
    if !s.followed_search.text.trim().is_empty() {
        let clear = button(
            "clear-search",
            tr("routes:followedClearSearch"),
            Look::Secondary,
            t,
        )
        .on_press(|s: &mut State, tx: &mut Tx| {
            s.followed_search.clear();
            tx.focus(SEARCH, false);
        });
        let hides = s.settings.gui.hide_mature_followed;
        let actions = row().gap(8.0).child(clear).children(hides.then_some(edit));
        let hint = if hides {
            tr("routes:followedMatureHidden")
        } else {
            ""
        };
        return empty(tr("routes:followedNoMatch"), hint, t, Some(actions));
    }
    empty(tr("routes:followedFiltered"), "", t, Some(edit))
}

pub fn page(s: &State, cx: &Cx<State>, t: &Theme, layer: &mut Vec<El>) -> El {
    // The toolbar shares the title's row, which leaves the list a row more.
    let lede = tr("routes:followedLede");
    let title = row()
        .gap(12.0)
        .items_baseline()
        .child(page_title(tr("routes:followedTitle"), t))
        .children((cx.window_size().0 >= LEDE_MIN).then(|| line(lede, 13.1, REGULAR, t.muted)));
    let bar = head(title, t).children(s.auth.logged_in().then(|| toolbar(s, t)));
    let page = col().w_full().h_full().child(bar);
    if !s.auth.logged_in() {
        if s.auth.loading {
            let skeleton = stream::skeleton(content_width(cx), t);
            return page.child(scroll_body("followed-loading", skeleton, t));
        }
        return page.child(login_required(tr("routes:followedLoginRequired"), t));
    }
    if s.open_panel == Some(FILTERS) {
        layer.push(filters_panel(s, t));
    }
    // This page itself never scrolls, so the scrollbar's room is free too.
    let width = content_width(cx) + SCROLLBAR;
    let feed = &s.followed;
    let error = tr("routes:followedError");
    let body = col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .px(PAGE_X)
        .pt(15.2)
        .pb(12.0);
    if let Some(panel) = placeholder(feed, error, tr("routes:followedEmpty"), width, t) {
        return page.child(body.child(panel));
    }
    let message = if feed.partial {
        tr("routes:followedPartial")
    } else {
        error
    };
    let body = body.children(notice(feed, message, t).map(|notice| notice.mb(12.0)));

    let gui = &s.settings.gui;
    let Arranged { pinned, rest } = arrange(
        &feed.items,
        &s.followed_search.text,
        gui.hide_mature_followed,
        gui.followed_sort,
        &gui.pinned_followed,
    );
    if pinned.is_empty() && rest.is_empty() {
        return page.child(body.child(no_match(s, t)));
    }
    let page_height = cx.window_size().1 - 38.0 - 60.0;
    let has_pins = !pinned.is_empty();
    let body = body.children(has_pins.then(|| pins(s, &pinned, width, page_height, t)));
    if rest.is_empty() {
        return page.child(body);
    }
    // Before the first layout, assume everything but the toolbar is free.
    let height = cx
        .layout_size(LIST)
        .map_or(page_height - 68.0, |size| size[1]);
    let paging = paginate(
        rest.len(),
        s.followed_page,
        visible_count(gui.followed_view, width, height),
    );
    let shown = &rest[paging.start..paging.end];
    let list = match gui.followed_view {
        FollowedView::Grid => stream::grid(s, shown, "followed", width, t),
        FollowedView::List => col().w_full().child(stream::list_head(t)).children(
            shown
                .iter()
                .map(|item| stream::list_row(s, item, "followed", t)),
        ),
    };
    // The rows fit; only an open one can need more room.
    let list = col()
        .key(LIST)
        .w_full()
        .grow(1.0)
        .flex_basis(0.0)
        .min_h(0.0)
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .child(list);
    page.child(body.child(with_scroll_bar_beside(list, t)).child(footer(
        s,
        &paging,
        rest.len(),
        has_pins,
        t,
    )))
}
