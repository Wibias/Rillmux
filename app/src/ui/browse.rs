//! Top streams, categories, and the streams of one category.

use rune::{col, el, icon, row, Cursor, Cx, El, GrowthSpec, ScrollSpec, SurfaceFit};

use super::components::*;
use super::stream;
use crate::feed::Feed;
use crate::followed::{columns, CARD_BODY, COLUMN_GAP, MIN_CARD, ROW_GAP};
use crate::i18n::{t as tr, tf};
use crate::state::{Route, State};
use crate::theme::Theme;
use crate::twitch::{box_art, Game, Item, Stream};
use crate::{format, icons, languages};

/// Start loading the next page this far before the end.
const LOAD_AHEAD: f32 = 600.0;
const GAME_MIN: f32 = 128.0;
const GAME_GAP: (f32, f32) = (14.0, 14.0);
const LANGUAGES: &str = "languages";

/// Width a page's content can fill.
pub fn content_width(cx: &Cx<State>) -> f32 {
    (cx.window_size().0 - NAV_WIDTH - 2.0 * PAGE_X - SCROLLBAR).max(MIN_CARD)
}

/// What to show instead of a list, if there is no list.
pub fn placeholder<T: Item>(
    feed: &Feed<T>,
    error: &str,
    empty_text: &str,
    width: f32,
    t: &Theme,
) -> Option<El> {
    if !feed.items.is_empty() {
        return None;
    }
    Some(match &feed.error {
        Some(detail) => error_panel(error, Some(detail), t).child(retry_button(t)),
        None if feed.loaded => empty(empty_text, "", t, None),
        None => stream::skeleton(width, t),
    })
}

/// Why the list on screen is old or incomplete, if it is.
pub fn notice<T: Item>(feed: &Feed<T>, error: &str, t: &Theme) -> Option<El> {
    let detail = feed.error.as_ref().filter(|_| !feed.items.is_empty())?;
    Some(error_panel(error, Some(detail), t).child(retry_button(t)))
}

/// [`notice`] above a list that scrolls by itself.
fn page_notice<T: Item>(feed: &Feed<T>, error: &str, t: &Theme) -> Option<El> {
    let notice = notice(feed, error, t)?;
    Some(col().w_full().px(PAGE_X).pt(15.2).child(notice))
}

pub fn login_required(message: &str, t: &Theme) -> El {
    let login = button("page-login", tr("common:login"), Look::Primary, t)
        .on_press(crate::auth_flow::login);
    scroll_body("login-required", empty(message, "", t, Some(login)), t)
}

/// Endless virtual list of card rows with its footer.
fn endless<T: Item>(
    key: &'static str,
    feed: &Feed<T>,
    columns: usize,
    row_height: f32,
    build: impl Fn(&State, usize) -> El + 'static,
    t: &Theme,
) -> El {
    let rows = feed.items.len().div_ceil(columns);
    let footer = if let Some(error) = &feed.more_error {
        let retry = button("more-retry", tr("common:retry"), Look::Secondary, t)
            .on_press(|s: &mut State| s.load_more());
        Some(error_panel(tr("routes:browseMoreError"), Some(error), t).child(retry))
    } else if feed.loading_more {
        Some(row().w_full().h(32.0).center().child(line(
            tr("common:loading"),
            13.0,
            REGULAR,
            t.muted,
        )))
    } else {
        None
    };
    let failed = feed.more_error.is_some();
    let ahead = (LOAD_AHEAD / row_height).ceil() as usize;
    let viewport = col()
        .key(key)
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .child(
            col()
                .w_full()
                .px(PAGE_X)
                .pt(15.2)
                .pb(21.6)
                .child(
                    col()
                        .key(format!("{key}-rows"))
                        .w_full()
                        .growth(GrowthSpec::default())
                        .virtual_rows(
                            rows,
                            row_height,
                            |_: &State, index| index.to_string().into(),
                            build,
                        )
                        // Also when the rows change, so a short page asks on.
                        .on_visible_rows(move |s: &mut State, shown| {
                            s.near_end = shown.end + ahead >= rows;
                            // Scrolling must not hammer Twitch after an error;
                            // Retry asks again.
                            let more = s.near_end && !failed;
                            if more {
                                s.load_more();
                            }
                            more
                        }),
                )
                .children(footer),
        );
    with_scroll_bar(viewport, t)
}

fn stream_grid(
    key: &'static str,
    feed: &Feed<Stream>,
    items: fn(&State) -> &Feed<Stream>,
    width: f32,
    t: &Theme,
) -> El {
    let columns = columns(width, MIN_CARD, COLUMN_GAP);
    let card_width = stream::card_width(width, columns);
    let row_height = card_width * 9.0 / 16.0 + CARD_BODY + ROW_GAP;
    let theme = *t;
    let build = move |s: &State, index: usize| {
        let cards = items(s)
            .items
            .chunks(columns)
            .nth(index)
            .unwrap_or_default();
        row().gap(COLUMN_GAP).pb(ROW_GAP).children(
            cards
                .iter()
                .map(|item| stream::card(s, item, key, card_width, &theme)),
        )
    };
    endless(key, feed, columns, row_height, build, t)
}

fn language_button(s: &State, t: &Theme) -> El {
    let chosen = &s.settings.streaming.stream_languages;
    let label = languages::summary(chosen, tr("common:languagesAll"));
    button(LANGUAGES, &label, Look::Secondary, t)
        .child(icon(&icons::CHEVRON_DOWN, 14.0).color(t.muted).ml(6.0))
        .on_press(|s: &mut State| toggle_panel(s, LANGUAGES))
}

/// The open language list, drawn over the page.
fn language_panel(s: &State, t: &Theme) -> Option<El> {
    if s.open_panel != Some(LANGUAGES) {
        return None;
    }
    let chosen = &s.settings.streaming.stream_languages;
    let rows = languages::ALL.iter().map(|(code, label)| {
        let on = chosen.iter().any(|c| c == code);
        check_row(format!("language-{code}"), label, on, t).on_press(move |s: &mut State| {
            s.edit_settings(|settings| {
                let chosen = &mut settings.streaming.stream_languages;
                match chosen.iter().position(|c| c == code) {
                    Some(index) => drop(chosen.remove(index)),
                    None => chosen.push((*code).to_owned()),
                }
            });
        })
    });
    let head = row()
        .w_full()
        .center_y()
        .justify_between()
        .child(line(tr("common:languages"), 13.0, SEMIBOLD, t.text))
        .child(
            button(
                "languages-clear",
                tr("common:languagesClear"),
                Look::Secondary,
                t,
            )
            .off(chosen.is_empty())
            .on_press(|s: &mut State| {
                s.edit_settings(|settings| settings.streaming.stream_languages.clear());
            }),
        );
    let list = col()
        .key("languages-list")
        .w_full()
        .max_h(320.0)
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .child(col().w_full().pr(SCROLLBAR).children(rows));
    Some(popover(
        LANGUAGES,
        240.0,
        t,
        col().gap(8.0).child(head).child(with_scroll_bar(list, t)),
    ))
}

pub fn streams(s: &State, cx: &Cx<State>, t: &Theme, layer: &mut Vec<El>) -> El {
    let bar = subbar(
        tr("routes:streamsTitle"),
        tr("routes:streamsLede"),
        t,
        vec![language_button(s, t)],
    );
    layer.extend(language_panel(s, t));
    let page = col().w_full().h_full().child(bar);
    if !s.auth.logged_in() {
        return page.child(login_required(tr("routes:browseLoginRequired"), t));
    }
    let width = content_width(cx);
    let empty_text = if s.settings.streaming.stream_languages.is_empty() {
        tr("routes:streamsEmpty")
    } else {
        tr("routes:streamsLanguageEmpty")
    };
    let error = tr("routes:streamsError");
    match placeholder(&s.streams, error, empty_text, width, t) {
        Some(panel) => page.child(scroll_body("streams-placeholder", panel, t)),
        None => page
            .children(page_notice(&s.streams, error, t))
            .child(stream_grid("streams", &s.streams, |s| &s.streams, width, t)),
    }
}

pub fn game_streams(s: &State, name: &str, cx: &Cx<State>, t: &Theme, layer: &mut Vec<El>) -> El {
    let bar = subbar(
        name,
        tr("routes:gameStreamsTitle"),
        t,
        vec![language_button(s, t)],
    );
    layer.extend(language_panel(s, t));
    let page = col().w_full().h_full().child(bar);
    if !s.auth.logged_in() {
        return page.child(login_required(tr("routes:browseLoginRequired"), t));
    }
    let width = content_width(cx);
    let empty_text = if s.settings.streaming.stream_languages.is_empty() {
        tr("routes:gameStreamsEmpty")
    } else {
        tr("routes:streamsLanguageEmpty")
    };
    let error = tr("routes:streamsError");
    match placeholder(&s.game_streams, error, empty_text, width, t) {
        Some(panel) => page.child(scroll_body("game-placeholder", panel, t)),
        None => page
            .children(page_notice(&s.game_streams, error, t))
            .child(stream_grid(
                "game",
                &s.game_streams,
                |s| &s.game_streams,
                width,
                t,
            )),
    }
}

pub fn game_card(s: &State, game: &Game, width: f32, t: &Theme) -> El {
    let mut art = el()
        .size(width, width * 4.0 / 3.0)
        .radius(RADIUS)
        .fill(t.sunken);
    if let Some(image) = s.images.get(&box_art(&game.box_art_url)) {
        art = art.pixels_fit(image.pixels(), SurfaceFit::Fill);
    }
    let viewers = s.game_viewers.get(&game.id).map(|viewers| {
        let count = format::viewers(viewers.count);
        let key = if viewers.partial {
            "routes:gamesPartialViewers"
        } else {
            "routes:gamesViewers"
        };
        let label = line(tf(key, &[("viewers", &count)]), 11.2, REGULAR, t.muted);
        if viewers.partial {
            label.help(tr("routes:gamesPartialHint").to_owned())
        } else {
            label
        }
    });
    let route = Route::Game {
        id: game.id.clone(),
        name: game.name.clone(),
    };
    col()
        .key(format!("game-{}", game.id))
        .role("button")
        .label(game.name.as_str())
        .focusable(true)
        .press_on_return()
        .cursor(Cursor::Pointer)
        .focus_ring(2.0, 2.0, t.accent_light)
        .w(width)
        .gap(3.0)
        .hover_group()
        .child(art.border(1.0, t.border).group_border(t.accent_line))
        .child(stream::two_lines(&game.name, 12.8, SEMIBOLD, t.text).mt(3.0))
        .children(viewers)
        .on_press(move |s: &mut State| s.go(route.clone()))
}

/// Columns, card width, and row height of a category grid.
pub fn game_layout(width: f32) -> (usize, f32, f32) {
    let columns = columns(width, GAME_MIN, GAME_GAP.0);
    let card = (width - GAME_GAP.0 * (columns - 1) as f32) / columns as f32;
    // Art, two lines of name, and the viewer count.
    (columns, card, card * 4.0 / 3.0 + 57.0 + GAME_GAP.1)
}

pub fn game_row(s: &State, games: &[Game], card: f32, height: f32, t: &Theme) -> El {
    row()
        .gap(GAME_GAP.0)
        .h(height)
        .items_start()
        .children(games.iter().map(|game| game_card(s, game, card, t)))
}

pub fn games(s: &State, cx: &Cx<State>, t: &Theme) -> El {
    let bar = subbar(tr("routes:gamesTitle"), tr("routes:gamesLede"), t, vec![]);
    let page = col().w_full().h_full().child(bar);
    if !s.auth.logged_in() {
        return page.child(login_required(tr("routes:browseLoginRequired"), t));
    }
    let width = content_width(cx);
    let error = tr("routes:gamesError");
    if let Some(panel) = placeholder(&s.games, error, tr("routes:gamesEmpty"), width, t) {
        return page.child(scroll_body("games-placeholder", panel, t));
    }
    let (columns, card, height) = game_layout(width);
    let theme = *t;
    let build = move |s: &State, index: usize| {
        let games = s.games.items.chunks(columns).nth(index).unwrap_or_default();
        game_row(s, games, card, height, &theme)
    };
    page.children(page_notice(&s.games, error, t))
        .child(endless("games", &s.games, columns, height, build, t))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::scenes;

    #[test]
    fn a_list_reports_its_end_again_when_its_rows_change() {
        fn view(s: &State, _: &mut Cx<State>) -> El {
            let t = Theme::resolve(crate::settings::ThemeMode::Dark, true);
            col().size(1000.0, 700.0).child(stream_grid(
                "streams",
                &s.streams,
                |s| &s.streams,
                900.0,
                &t,
            ))
        }
        let mut state = State::default();
        state.streams = Feed::loaded(scenes::streams(3));
        let mut rt = rune::Runtime::new(state, view, (1000.0, 700.0), rune::Env::new(true, 1.0));
        let settle = |rt: &mut rune::Runtime<State>| {
            (0..3).for_each(|_| {
                rt.frame(1.0 / 60.0);
            })
        };
        settle(&mut rt);
        assert!(rt.state.near_end);
        // Still short after a page: nothing scrolled, but it has to ask on.
        rt.state.near_end = false;
        rt.update(|s, _| s.streams.items = scenes::streams(8));
        settle(&mut rt);
        assert!(rt.state.near_end);
        rt.update(|s, _| s.streams.items = scenes::streams(200));
        settle(&mut rt);
        assert!(!rt.state.near_end);
    }
}
