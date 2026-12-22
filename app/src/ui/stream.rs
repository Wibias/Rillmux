//! A live stream as a card or a row, and its actions.

use rune::{
    col, el, icon, row, text, Color, Cursor, El, PointerPress, PopupItem, PopupMenu, SurfaceFit, Tx,
};

use super::components::*;
use crate::followed::{CARD_BODY, COLUMN_GAP, LIST_ROW, ROW_GAP};
use crate::i18n::{t as tr, tf};
use crate::state::{Route, State};
use crate::theme::Theme;
use crate::twitch::{thumbnail, Stream};
use crate::{format, icons, watching};

/// One size for every page, so that each shows what another has loaded.
const PREVIEW: (u32, u32) = (440, 248);
/// Height of the viewers and time on a preview.
const STATS: f32 = 19.0;

pub fn name(stream: &Stream) -> &str {
    if stream.user_name.is_empty() {
        &stream.user_login
    } else {
        &stream.user_name
    }
}

/// Where the actions menu opens.
pub enum MenuAt {
    /// Under the element with this key.
    Button(String),
    Pointer(PointerPress),
}

pub fn open_menu(s: &mut State, stream: &Stream, at: MenuAt, tx: &mut Tx) {
    let login = stream.login();
    let has_override = s
        .settings
        .channels
        .get(&login)
        .is_some_and(|channel| channel.chat_enabled.is_some());
    let chat = if s.settings.chat_enabled(&login) {
        tr("routes:streamChatOff")
    } else {
        tr("routes:streamChatOn")
    };
    let pin = if s.settings.gui.pinned_followed.contains(&login) {
        tr("routes:streamUnpin")
    } else {
        tr("routes:streamPin")
    };
    let mut menu = PopupMenu::new()
        .item(PopupItem::new("watch", tr("common:watch")))
        .item(PopupItem::new("chat", chat));
    if has_override {
        menu = menu.item(PopupItem::new("chat-reset", tr("routes:streamChatReset")));
    }
    let menu = menu
        .separator()
        .item(PopupItem::new("channel", tr("routes:streamOpenChannel")))
        .item(PopupItem::new("twitch", tr("routes:streamOpenTwitch")))
        .item(PopupItem::new("copy", tr("routes:streamCopyUrl")))
        .separator()
        .item(PopupItem::new("pin", pin));
    let stream = stream.clone();
    let picked = move |s: &mut State, picked: Option<&str>, tx: &mut Tx| {
        let login = stream.login();
        match picked {
            Some("watch") => watching::watch(s, stream.clone()),
            Some("chat") => s.edit_settings(|settings| {
                let on = !settings.chat_enabled(&login);
                settings.edit_channel(&login, |channel| channel.chat_enabled = Some(on));
            }),
            Some("chat-reset") => s.edit_settings(|settings| {
                settings.edit_channel(&login, |channel| channel.chat_enabled = None);
            }),
            Some("channel") => s.go(Route::Channel(login)),
            Some("twitch") => {
                let _ = tx.open_url(&format::channel_url(&login));
            }
            Some("copy") => tx.copy(format::channel_url(&login)),
            Some("pin") => s.edit_settings(|settings| settings.toggle_pin(&login)),
            _ => {}
        }
    };
    match at {
        MenuAt::Button(key) => tx.popup_menu(menu, key, picked),
        MenuAt::Pointer(press) => tx.popup_menu(menu, press, picked),
    };
}

fn more_button(stream: &Stream, scope: &str, t: &Theme) -> El {
    let key = format!("{scope}-more-{}", stream.id);
    let label = tf("routes:streamMoreFor", &[("channel", name(stream))]);
    let (stream, anchor) = (stream.clone(), key.clone());
    row()
        .key(key)
        .role("button")
        .label(label)
        .focusable(true)
        .press_on_return()
        .cursor(Cursor::Pointer)
        // Easy to hit, but takes only 28 points of room.
        .size(40.0, 40.0)
        .mx(-6.0)
        .my(-6.0)
        .center()
        .radius(RADIUS)
        .hover_fill(t.control_hover)
        .child(icon(&icons::MORE, 18.0).color(t.muted))
        .on_press(move |s: &mut State, tx: &mut Tx| {
            open_menu(s, &stream, MenuAt::Button(anchor.clone()), tx);
        })
}

pub fn preview_url(stream: &Stream, now_ms: i64) -> String {
    thumbnail(&stream.thumbnail_url, PREVIEW.0, PREVIEW.1, now_ms)
}

/// For `on_hover_change` of what shows `stream`: a click then starts it faster.
pub fn look_up(stream: &Stream) -> impl Fn(&mut State, bool, &mut Tx) + 'static {
    let stream = stream.clone();
    move |s, over, _| watching::hover(s, &stream, over)
}

/// Preview image that starts the stream.
pub fn preview(s: &State, stream: &Stream, scope: &str, width: f32, play: f32, t: &Theme) -> El {
    let url = preview_url(stream, s.now);
    let starting = s.watching.starting.contains(&stream.login());
    let mut frame = el()
        .key(format!("{scope}-watch-{}", stream.id))
        .role("button")
        .label(tf("routes:streamWatch", &[("channel", name(stream))]))
        .focusable(true)
        .press_on_return()
        .cursor(Cursor::Pointer)
        .focus_ring(2.0, 1.0, t.accent_light)
        .size(width, width * 9.0 / 16.0)
        .radius(RADIUS)
        .fill(t.sunken)
        .center();
    if let Some(image) = s.images.get(&url) {
        frame = frame.pixels_fit(image.pixels(), SurfaceFit::Fill);
    }
    let circle = el()
        .size(play, play)
        .radius(play / 2.0)
        .center()
        .fill(Color::BLACK.alpha(0.72))
        .child(icon(&icons::PLAY, play * 0.5).color(Color::WHITE));
    let circle = if starting {
        circle
    } else {
        circle.group_opacity(0.0, 1.0)
    };
    let stream = stream.clone();
    frame
        .child(circle)
        .on_press(move |s: &mut State| watching::watch(s, stream.clone()))
}

pub fn live_badge(t: &Theme) -> El {
    row()
        .absolute(6.4, 6.4)
        .h(16.0)
        .px(5.6)
        .center()
        .radius(5.0)
        .fill(t.danger)
        .child(line(
            tr("routes:liveBadge").to_uppercase(),
            9.9,
            800,
            Color::WHITE,
        ))
}

/// Viewers and time live, along the lower edge of a preview.
fn stats(viewers: &str, uptime: String, width: f32) -> El {
    let chip = |content: String| {
        row()
            .h(STATS)
            .px(6.0)
            .center()
            .radius(5.0)
            .fill(Color::BLACK.alpha(0.74))
            .child(line(content, 11.2, SEMIBOLD, Color::WHITE))
    };
    row()
        .absolute(6.4, width * 9.0 / 16.0 - STATS - 6.4)
        .w(width - 12.8)
        .justify_between()
        .child(chip(tf("routes:gamesViewers", &[("viewers", viewers)])))
        .child(chip(uptime))
}

fn name_link(s: &State, stream: &Stream, scope: &str, size: f32, t: &Theme) -> El {
    let login = stream.login();
    let partner = s.users.get(&login).is_some_and(|user| user.is_partner());
    row()
        .key(format!("{scope}-name-{}", stream.id))
        .role("link")
        .label(name(stream))
        .focusable(true)
        .press_on_return()
        .cursor(Cursor::Pointer)
        .min_w(0.0)
        .shrink()
        .gap(4.8)
        .center_y()
        .child(line(name(stream), size, BOLD, t.text).group_color(t.accent_light))
        .hover_group()
        .children(partner.then(|| icon(&icons::VERIFIED, 14.0).color(t.accent_light)))
        .on_press(move |s: &mut State| s.go(Route::Channel(login.clone())))
}

pub fn card(s: &State, stream: &Stream, scope: &str, width: f32, t: &Theme) -> El {
    let menu_stream = stream.clone();
    let viewers = format::viewers(stream.viewer_count);
    let uptime = format::uptime(&stream.started_at, s.now);
    let spoken = tf(
        "routes:streamViewersUptime",
        &[("viewers", &viewers), ("uptime", &uptime)],
    );
    col()
        .key(format!("{scope}-card-{}", stream.id))
        .on_hover_change(look_up(stream))
        .w(width)
        .h(width * 9.0 / 16.0 + CARD_BODY)
        .hover_group()
        .on_secondary_press(move |s: &mut State, press, tx| {
            open_menu(s, &menu_stream, MenuAt::Pointer(press), tx);
        })
        .child(
            // Inside the preview, so a click on them also starts the stream. A
            // screen reader skips text inside a named button, hence `spoken`.
            preview(s, stream, scope, width, 44.0, t)
                .description(spoken)
                .child(live_badge(t))
                .child(stats(&viewers, uptime, width)),
        )
        .child(
            row()
                .w_full()
                .pt(8.8)
                .gap(8.8)
                .items_start()
                .child(avatar(s, &stream.login(), name(stream), 28.0, t))
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(3.0)
                        .items_start()
                        .child(name_link(s, stream, scope, 14.7, t))
                        .child(line(stream.title.as_str(), 12.8, REGULAR, t.text).w_full())
                        .child(line(stream.game_name.as_str(), 12.5, REGULAR, t.muted).w_full()),
                )
                .child(more_button(stream, scope, t)),
        )
}

/// Column widths shared by the list's head and rows.
const VIEWERS_W: f32 = 73.6;
const UPTIME_W: f32 = 76.8;
const ACTIONS_W: f32 = 86.4;

fn list_cells(cells: [El; 6]) -> El {
    let [streamer, title, game, viewers, uptime, actions] = cells;
    row()
        .w_full()
        .px(12.0)
        .gap(10.4)
        .center_y()
        .child(streamer.w(0.0).grow(1.05).min_w(200.0))
        .child(title.w(0.0).grow(1.45).min_w(0.0))
        .child(game.w(0.0).grow(0.75).min_w(112.0))
        .child(viewers.w(VIEWERS_W))
        .child(uptime.w(UPTIME_W))
        .child(actions.w(ACTIONS_W))
}

pub fn list_head(t: &Theme) -> El {
    let head = |key: &str| line(tr(key), 12.0, SEMIBOLD, t.muted);
    list_cells([
        head("routes:streamColStreamer"),
        head("routes:streamColTitle"),
        head("routes:streamColGame"),
        head("routes:streamColViewers"),
        head("routes:streamColRuntime"),
        el(),
    ])
    .h(crate::followed::LIST_HEAD)
    .border_sides([0.0, 0.0, 1.0, 0.0], t.border)
}

pub fn list_row(s: &State, stream: &Stream, scope: &str, t: &Theme) -> El {
    let streamer = row()
        .gap(8.8)
        .center_y()
        .child(preview(s, stream, scope, 72.0, 24.0, t))
        .child(avatar(s, &stream.login(), name(stream), 28.0, t))
        .child(name_link(s, stream, scope, 13.6, t));
    let watch = stream.clone();
    let actions = row()
        .gap(6.4)
        .justify_end()
        .center_y()
        .child(
            icon_button(
                format!("{scope}-play-{}", stream.id),
                &icons::PLAY,
                &tf("routes:streamWatch", &[("channel", name(stream))]),
                30.0,
                false,
                t,
            )
            .on_press(move |s: &mut State| watching::watch(s, watch.clone())),
        )
        .child(more_button(stream, scope, t));
    let menu_stream = stream.clone();
    let open = s.open_row.as_deref() == Some(stream.id.as_str());
    let toggle = {
        let (stream, key) = (stream.clone(), detail_key(scope, stream));
        move |s: &mut State, tx: &mut Tx| {
            s.toggle_row(&stream);
            if s.open_row.is_some() {
                tx.scroll_into_view(key.clone());
            }
        }
    };
    let (label, chevron) = if open {
        ("routes:streamHideDetail", &icons::CHEVRON_UP)
    } else {
        ("routes:streamShowDetail", &icons::CHEVRON_DOWN)
    };
    // The whole row takes the click; the title is its stop for the keyboard.
    let title = row()
        .key(format!("{scope}-title-{}", stream.id))
        .role("button")
        .label(tf(label, &[("channel", name(stream))]))
        .description(stream.title.as_str())
        .focusable(true)
        .press_on_return()
        .cursor(Cursor::Pointer)
        .focus_ring(2.0, 1.0, t.accent_light)
        .h(32.0)
        .center_y()
        .radius(RADIUS)
        .gap(6.0)
        .child(line(stream.title.as_str(), 12.8, REGULAR, t.text).grow(1.0))
        .child(icon(chevron, 13.0).color(t.faint).shrink())
        .on_press(toggle.clone());
    let cells = list_cells([
        streamer,
        title,
        line(stream.game_name.as_str(), 12.8, REGULAR, t.muted),
        line(format::viewers(stream.viewer_count), 12.8, REGULAR, t.text),
        line(
            format::uptime(&stream.started_at, s.now),
            12.8,
            REGULAR,
            t.muted,
        ),
        actions,
    ])
    .key(format!("{scope}-row-{}", stream.id))
    .h(LIST_ROW)
    .hover_group()
    .hover_fill(t.hover)
    .cursor(Cursor::Pointer)
    .on_press(toggle)
    .on_secondary_press(move |s: &mut State, press, tx| {
        open_menu(s, &menu_stream, MenuAt::Pointer(press), tx);
    });
    let cells = if open { cells.fill(t.sunken) } else { cells };
    col()
        .w_full()
        .on_hover_change(look_up(stream))
        .border_sides([0.0, 0.0, 1.0, 0.0], t.border)
        .child(cells)
        .children(open.then(|| detail(s, stream, scope, t)))
}

fn detail_key(scope: &str, stream: &Stream) -> String {
    format!("{scope}-detail-{}", stream.id)
}

/// Language, Twitch tags, and the age limit: at most six, none twice.
fn tags(stream: &Stream) -> Vec<String> {
    let language = crate::languages::label(&stream.language);
    let mature = stream.is_mature.then_some("18+");
    let mut found: Vec<String> = Vec::new();
    let all = std::iter::once(&*language)
        .chain(stream.tags.iter().flatten().map(String::as_str))
        .chain(mature);
    for tag in all.map(str::trim).filter(|tag| !tag.is_empty()) {
        if !found.iter().any(|t| t.to_lowercase() == tag.to_lowercase()) {
            found.push(tag.to_owned());
        }
    }
    found.truncate(6);
    found
}

/// What a row has no room for: the full title, tags, and the channel's bio.
fn detail(s: &State, stream: &Stream, scope: &str, t: &Theme) -> El {
    let key = detail_key(scope, stream);
    let scope = format!("{scope}-open");
    let url = format::channel_url(&stream.login());
    let (copied, watched) = (url.clone(), stream.clone());
    let action = |name: &str, label: &str, look| {
        button(format!("{scope}-{name}-{}", stream.id), tr(label), look, t).w_full()
    };
    let actions = col()
        .w(150.0)
        .gap(6.4)
        .child(
            action("play", "common:watch", Look::Primary)
                .on_press(move |s: &mut State| watching::watch(s, watched.clone())),
        )
        .child(
            action("twitch", "routes:streamOpenTwitch", Look::Secondary).on_press(
                move |_: &mut State, tx: &mut Tx| {
                    let _ = tx.open_url(&url);
                },
            ),
        )
        .child(
            action("copy", "routes:streamCopyUrl", Look::Secondary)
                .on_press(move |_: &mut State, tx: &mut Tx| tx.copy(copied.clone())),
        );
    let chips = tags(stream).into_iter().map(|tag| {
        row()
            .h(20.0)
            .px(7.0)
            .center()
            .radius(10.0)
            .fill(t.elevated)
            .border(1.0, t.border)
            .child(line(tag, 11.5, REGULAR, t.muted))
    });
    let bio = s.users.get(&stream.login()).map(|user| &user.description);
    let bio = bio.filter(|bio| !bio.is_empty());
    let followers = s.followers.get(&stream.user_id).map(|count| {
        let count = format::viewers(*count);
        line(
            tf("routes:streamFollowers", &[("count", &count)]),
            12.5,
            SEMIBOLD,
            t.text,
        )
    });
    row()
        .key(key)
        .w_full()
        .padding(12.0)
        .gap(16.0)
        .items_start()
        .fill(t.sunken)
        .child(preview(s, stream, &scope, 216.0, 36.0, t))
        .child(
            col()
                .grow(1.0)
                .w(0.0)
                .min_w(0.0)
                .gap(8.0)
                .child(two_lines(&stream.title, 13.6, SEMIBOLD, t.text))
                .child(row().w_full().flex_wrap().gaps(5.0, 5.0).children(chips))
                .children(bio.map(|bio| paragraph(bio.as_str(), 12.5, t.muted).max_lines(3)))
                .children(followers),
        )
        .child(actions)
}

/// Rows of cards. `width` is what they may fill.
pub fn grid(s: &State, streams: &[&Stream], scope: &str, width: f32, t: &Theme) -> El {
    let columns = crate::followed::columns(width, crate::followed::MIN_CARD, COLUMN_GAP);
    let card_width = card_width(width, columns);
    col()
        .w_full()
        .gap(ROW_GAP)
        .children(streams.chunks(columns).map(|chunk| {
            row().gap(COLUMN_GAP).children(
                chunk
                    .iter()
                    .map(|stream| card(s, stream, scope, card_width, t)),
            )
        }))
}

pub fn card_width(width: f32, columns: usize) -> f32 {
    (width - COLUMN_GAP * (columns - 1) as f32) / columns as f32
}

/// Grey cards shown until the first page arrives.
pub fn skeleton(width: f32, t: &Theme) -> El {
    let columns = crate::followed::columns(width, 230.0, COLUMN_GAP);
    let card_width = card_width(width, columns);
    let cards: Vec<_> = (0..6).collect();
    col()
        .w_full()
        .gap(ROW_GAP)
        .label(tr("common:loading"))
        .children(cards.chunks(columns).map(|chunk| {
            row().gap(COLUMN_GAP).children(
                chunk
                    .iter()
                    .map(|_| el().size(card_width, 168.0).radius(RADIUS).fill(t.elevated)),
            )
        }))
}

/// Up to two lines, for titles that matter more than their row height.
pub fn two_lines(content: &str, size: f32, weight: u16, color: Color) -> El {
    text(content.to_owned())
        .font(style(size, weight))
        .color(color)
        .w_full()
        .wrap()
        .max_lines(2)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::scenes;

    #[test]
    fn a_card_reads_out_the_numbers_on_its_preview() {
        fn view(s: &State, _: &mut rune::Cx<State>) -> El {
            let t = Theme::resolve(crate::settings::ThemeMode::Dark, true);
            card(s, &s.streams.items[0], "streams", 300.0, &t)
        }
        let mut state = State::default();
        state.streams.items = scenes::streams(1);
        let mut rt = rune::Runtime::new(state, view, (400.0, 400.0), rune::Env::new(true, 1.0));
        rt.frame(1.0 / 60.0);
        let tree = rt.accessibility_tree();
        let preview = tree
            .nodes
            .iter()
            .find(|(_, node)| node.label() == Some("Watch Streamer0"))
            .expect("the preview is a named button");
        assert_eq!(preview.1.description(), Some("90K viewers • —"));
    }
}
