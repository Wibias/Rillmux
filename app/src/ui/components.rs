//! Buttons, fields, and panels used on more than one page.

use rune::{
    col, el, icon, row, spacer, text, text_input, Color, Cursor, El, Icon, Key, KeyEvent, TextEdit,
    TextStyle, Tx,
};
use rune_kit::{ScrollBar, ScrollBarStyle};

use crate::state::State;
use crate::theme::Theme;

pub const REGULAR: u16 = 400;
pub const MEDIUM: u16 = 500;
pub const SEMIBOLD: u16 = 600;
pub const BOLD: u16 = 700;

/// Corners of controls, rows, and pictures.
pub const RADIUS: f32 = 8.0;
/// Corners of boxes that hold those.
pub const CARD: f32 = 10.0;

pub const NAV_WIDTH: f32 = 232.0;
pub const PAGE_X: f32 = 18.4;
/// Room for the scrollbar beside a list.
pub const SCROLLBAR: f32 = 12.0;

pub trait Off {
    /// Dim and disable a finished control when `off`.
    fn off(self, off: bool) -> El;
}

impl Off for El {
    fn off(self, off: bool) -> El {
        if off {
            self.disabled(true).cursor(Cursor::Default).dim(0.45)
        } else {
            self
        }
    }
}

/// Rune draws no scroll bar by itself, so nothing would show that there is more.
pub fn with_scroll_bar(viewport: El, t: &Theme) -> El {
    viewport.scroll_bar_styled(scroll_bar_style(t).inside())
}

/// The same for a viewport whose content reaches its edge: the bar goes into the
/// margin beside it.
pub fn with_scroll_bar_beside(viewport: El, t: &Theme) -> El {
    viewport.scroll_bar_styled(scroll_bar_style(t))
}

/// The same for a row that scrolls sideways.
pub fn with_scroll_bar_x(viewport: El, t: &Theme) -> El {
    viewport.scroll_bar_styled(scroll_bar_style(t).horizontal())
}

fn scroll_bar_style(t: &Theme) -> ScrollBarStyle {
    ScrollBarStyle::native(t.faint.alpha(0.7), t.faint).always_visible()
}

pub fn style(size: f32, weight: u16) -> TextStyle {
    TextStyle::new(size, weight as _)
}

/// One line that ends in `…` when it does not fit.
pub fn line(content: impl Into<String>, size: f32, weight: u16, color: Color) -> El {
    text(content.into())
        .font(style(size, weight))
        .color(color)
        .min_w(0.0)
        .truncate()
}

/// Text that wraps.
pub fn paragraph(content: impl Into<String>, size: f32, color: Color) -> El {
    text(content.into())
        .font(style(size, REGULAR))
        .color(color)
        .w_full()
        .wrap()
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Look {
    Primary,
    Secondary,
    /// Ends something that runs.
    Stop,
}

/// Focusable box that behaves as a button. Callers add `.on_press(…)`.
fn button_box(key: impl Into<String>, label: impl Into<String>, t: &Theme) -> El {
    row()
        .key(key.into())
        .role("button")
        .label(label)
        .focusable(true)
        .press_on_return()
        .cursor(Cursor::Pointer)
        .focus_ring(2.0, 1.0, t.accent_light)
        .center()
        .shrink()
        .radius(RADIUS)
}

pub fn button(key: impl Into<String>, label: &str, look: Look, t: &Theme) -> El {
    let base = button_box(key, label, t).h(32.0).px(12.0);
    let (base, color) = match look {
        Look::Primary => (base.fill(t.accent).hover_fill(t.accent_hover), Color::WHITE),
        Look::Secondary => (
            base.fill(t.control)
                .hover_fill(t.control_hover)
                .border(1.0, t.border),
            t.text,
        ),
        Look::Stop => (
            base.fill(t.control.mix(t.danger, 0.05))
                .hover_fill(t.control.mix(t.danger, 0.16))
                .border(1.0, t.border.mix(t.danger, 0.16)),
            t.danger_text,
        ),
    };
    base.child(line(label, 13.0, SEMIBOLD, color).a11y_hidden())
}

/// Square button with only an icon; `label` is its tooltip and accessible name.
pub fn icon_button(
    key: impl Into<String>,
    glyph: &'static Icon,
    label: &str,
    size: f32,
    active: bool,
    t: &Theme,
) -> El {
    let (fill, border, color) = if active {
        (t.accent_soft, t.accent_line, t.accent_light)
    } else {
        (t.control, t.border, t.muted)
    };
    button_box(key, label, t)
        .size(size, size)
        .fill(fill)
        .hover_fill(if active {
            t.accent_soft
        } else {
            t.control_hover
        })
        .border(1.0, border)
        .help(label.to_owned())
        .child(icon(glyph, 18.0).color(color))
}

// Each part of the field differs between its callers.
#[allow(clippy::too_many_arguments)]
/// Text field with an optional icon and a trailing hint such as `Ctrl K`.
///
/// Escape empties a search field, which is one with an icon.
pub fn field(
    key: &'static str,
    edit: &TextEdit,
    placeholder: &str,
    glyph: Option<&'static Icon>,
    hint: Option<&str>,
    t: &Theme,
    access: fn(&mut State) -> &mut TextEdit,
    submit: fn(&mut State, &mut Tx),
) -> El {
    let clears = glyph.is_some() && !edit.text.is_empty();
    let mut frame = row()
        .h(37.6)
        .px(12.0)
        .gap(8.0)
        .center_y()
        .radius(RADIUS)
        .fill(t.elevated)
        .border(1.0, t.border)
        .hover_border(t.border_strong);
    if let Some(glyph) = glyph {
        frame = frame.child(icon(glyph, 17.0).color(t.muted));
    }
    frame = frame.child(
        text_input(edit, style(13.6, REGULAR))
            .key(key)
            .label(placeholder)
            .placeholder(placeholder, t.faint)
            .color(t.text)
            .grow(1.0)
            .min_w(0.0)
            .no_focus_ring()
            .on_edit(access)
            .on_submit(submit)
            .on_input_change(move |s: &mut State, _: &mut Tx| s.search_changed(key))
            .on_key_preview(move |s: &mut State, event: &KeyEvent, _: &mut Tx| {
                let clears = clears && event.key == Key::Escape;
                if clears {
                    access(s).clear();
                    s.search_changed(key);
                }
                clears
            }),
    );
    if let Some(hint) = hint.filter(|_| edit.text.is_empty()) {
        frame = frame.child(line(hint, 10.9, MEDIUM, t.faint));
    }
    frame
}

pub fn page_title(title: &str, t: &Theme) -> El {
    line(title, 21.0, BOLD, t.text).role("heading")
}

/// 60px strip at the top of a page: title, what it is, and its actions.
pub fn subbar(title: &str, lede: &str, t: &Theme, actions: Vec<El>) -> El {
    let title = row()
        .grow(1.0)
        .min_w(0.0)
        .gap(12.0)
        .items_baseline()
        .child(page_title(title, t))
        .child(line(lede, 13.1, REGULAR, t.muted).shrink());
    head(title, t).children(actions)
}

/// The bar at the top of a page.
pub fn head(title: El, t: &Theme) -> El {
    row()
        .key("subbar")
        .w_full()
        .min_h(60.0)
        .px(PAGE_X)
        .gap(16.0)
        .center_y()
        .border_sides([0.0, 0.0, 1.0, 0.0], t.border)
        .child(title)
}

/// Scrolling page body for content that is not a virtual list.
pub fn scroll_body(key: &'static str, content: El, t: &Theme) -> El {
    let viewport = col()
        .key(key)
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(rune::ScrollSpec {
            stick_bottom: false,
        })
        // Its own box: `content` may be a card with padding of its own.
        .child(
            col()
                .w_full()
                .px(PAGE_X)
                .pt(15.2)
                .pb(21.6)
                .child(content.w_full()),
        );
    with_scroll_bar(viewport, t)
}

pub fn empty(title: &str, body: &str, t: &Theme, action: Option<El>) -> El {
    col()
        .w_full()
        .padding(24.0)
        .gap(8.0)
        .items_start()
        .radius(CARD)
        .fill(t.elevated)
        .border(1.0, t.border)
        .child(line(title, 15.0, SEMIBOLD, t.text))
        .children((!body.is_empty()).then(|| paragraph(body, 13.0, t.muted)))
        .children(action.map(|action| action.mt(6.0)))
}

pub fn error_panel(message: &str, detail: Option<&str>, t: &Theme) -> El {
    let detail = detail.map(|detail| match detail {
        crate::http::NETWORK_UNAVAILABLE => crate::i18n::t("common:networkUnavailable"),
        other => other,
    });
    row()
        .key("page-error")
        .role("alert")
        .w_full()
        .px(12.0)
        .py(9.6)
        .gap(12.0)
        .center_y()
        .radius(RADIUS)
        .fill(t.danger_soft)
        .border(1.0, t.danger_line)
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(2.0)
                .child(line(message, 13.0, SEMIBOLD, t.text))
                .children(detail.map(|detail| paragraph(detail, 12.0, t.muted))),
        )
}

pub fn retry_button(t: &Theme) -> El {
    button("retry", crate::i18n::t("common:retry"), Look::Secondary, t)
        .on_press(|s: &mut State| s.reload())
}

pub fn avatar(s: &State, login: &str, name: &str, size: f32, t: &Theme) -> El {
    let user = s.users.get(login);
    let image = user.and_then(|user| s.images.small(&user.profile_image_url, size));
    let base = el()
        .size(size, size)
        .radius(size / 2.0)
        .center()
        .fill(t.border);
    match image {
        Some(image) => base.pixels_fit(image.pixels(), rune::SurfaceFit::Fill),
        None => base.child(initial(name, size, t)),
    }
}

/// First letter of a name, until its picture of `size` points is there.
pub fn initial(name: &str, size: f32, t: &Theme) -> El {
    let letter: String = name.chars().take(1).flat_map(char::to_uppercase).collect();
    line(letter, size * 0.42, BOLD, t.muted)
}

/// Anchored panel under the button `anchor`, closed by a click outside or Escape.
pub fn popover(anchor: &'static str, width: f32, t: &Theme, content: El) -> El {
    content
        .key(format!("{anchor}-panel"))
        .w(width)
        .padding(12.0)
        .radius(CARD)
        .fill(t.elevated)
        .border(1.0, t.border_strong)
        .anchored_fit(anchor, rune::Side::Bottom, rune::Align::End, 6.0)
        .modal(true, |s: &mut State| s.open_panel = None)
}

pub fn toggle_panel(s: &mut State, panel: &'static str) {
    s.open_panel = (s.open_panel != Some(panel)).then_some(panel);
}

/// Label and explanation on the left, a switch on the right.
pub fn check_row(key: impl Into<String>, label: &str, on: bool, t: &Theme) -> El {
    let knob = el().size(14.0, 14.0).radius(7.0).fill(Color::WHITE);
    let track = row()
        .size(34.0, 20.0)
        .px(3.0)
        .center_y()
        .radius(10.0)
        .fill(if on { t.accent } else { t.faint })
        .children(on.then(spacer))
        .child(knob);
    row()
        .key(key.into())
        .role("switch")
        .label(label)
        .checked(on)
        .focusable(true)
        .press_on_return()
        .cursor(Cursor::Pointer)
        .focus_ring(2.0, 1.0, t.accent_light)
        .w_full()
        .min_h(32.0)
        .gap(12.0)
        .center_y()
        .radius(RADIUS)
        .child(line(label, 13.0, MEDIUM, t.text).grow(1.0).a11y_hidden())
        .child(track)
}
