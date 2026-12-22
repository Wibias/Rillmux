//! The update and changelog dialogs.

use rune::{col, el, row, spacer, text, El, Link, ScrollSpec, Span, Tx};

use super::components::*;
use super::onboarding::dialog;
use crate::i18n::{t as tr, tf};
use crate::state::State;
use crate::theme::Theme;
use crate::updates::{self, Block, Phase};

/// Text with bold words and links that open in the browser.
fn rich(source: &str, size: f32, weight: u16, t: &Theme) -> El {
    let rich = updates::rich(source);
    let mut spans: Vec<_> = rich
        .bold
        .iter()
        .map(|range| Span::new(range.start, range.end).weight(700.0))
        .collect();
    let links = rich.links.iter();
    spans.extend(links.map(|(range, _)| Span::new(range.start, range.end).color(t.accent_light)));
    let mut out = text(rich.text)
        .font(style(size, weight))
        .color(t.text)
        .w_full()
        .wrap()
        .spans(spans);
    let linked = !rich.links.is_empty();
    for (range, url) in rich.links {
        out = out.link(Link::new(range, url));
    }
    if linked {
        out = out.on_link(|_: &mut State, url: &str, tx: &mut Tx| {
            let _ = tx.open_url(url);
        });
    }
    out
}

fn notes(source: &str, t: &Theme) -> El {
    let blocks = updates::blocks(source)
        .into_iter()
        .map(|block| match block {
            Block::Heading(text) => rich(text, 16.0, SEMIBOLD, t).pt(8.0),
            Block::Subheading(text) => rich(text, 13.5, SEMIBOLD, t).pt(4.0),
            Block::Paragraph(text) => rich(text, 13.0, REGULAR, t),
            Block::Bullet(text) => row()
                .w_full()
                .gap(8.0)
                .items_start()
                .child(el().size(4.0, 4.0).mt(7.5).radius(2.0).fill(t.muted))
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .child(rich(text, 13.0, REGULAR, t)),
                ),
        });
    col().w_full().gap(6.0).children(blocks)
}

fn scrolled(content: El, t: &Theme) -> El {
    let viewport = col()
        .key("notes")
        .w_full()
        .shrink()
        .min_h(80.0)
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .child(col().w_full().px(20.0).py(4.0).pb(14.0).child(content));
    with_scroll_bar(viewport, t)
}

fn footer(t: &Theme) -> El {
    row()
        .w_full()
        .px(20.0)
        .py(14.0)
        .gap(8.0)
        .center_y()
        .border_sides([1.0, 0.0, 0.0, 0.0], t.border)
}

fn head(title: &str, t: &Theme) -> El {
    col()
        .w_full()
        .px(20.0)
        .pt(18.0)
        .pb(8.0)
        .gap(4.0)
        .child(line(title, 18.0, SEMIBOLD, t.text).role("heading"))
}

fn update(s: &State, t: &Theme) -> Option<El> {
    let updates = &s.updates;
    let release = updates.release.as_ref().filter(|_| updates.dialog)?;
    let subtitle = tf(
        "common:updateDialogSubtitle",
        &[("version", &release.version)],
    );
    let body = if release.notes.trim().is_empty() {
        paragraph(tr("common:updateDialogNoNotes"), 13.0, t.muted)
    } else {
        notes(&release.notes, t)
    };
    let progress = match updates.phase {
        Phase::Downloading(percent) => Some((
            tf(
                "common:updateDownloading",
                &[("progress", &percent.to_string())],
            ),
            Some(percent),
            t.muted,
        )),
        Phase::Installing => Some((tr("common:updateInstalling").into(), Some(100), t.muted)),
        Phase::Failed => Some((tr("common:updateFailed").into(), None, t.danger_text)),
        _ => None,
    };
    let progress = progress.map(|(label, percent, color)| {
        let bar = percent.map(|percent| {
            row().w_full().h(4.0).radius(2.0).fill(t.sunken).child(
                el().h(4.0)
                    .w(460.0 * f32::from(percent) / 100.0)
                    .radius(2.0)
                    .fill(t.accent),
            )
        });
        col()
            .w_full()
            .px(20.0)
            .pb(12.0)
            .gap(7.0)
            .child(paragraph(label, 12.5, color).role("status"))
            .children(bar)
    });
    let failed = updates.phase == Phase::Failed;
    let label = if failed {
        "common:retry"
    } else {
        "common:updateNow"
    };
    let (shade, panel) = dialog("update", tr("common:updateDialogTitle"), 500.0, t);
    let panel = if updates.closable() {
        panel.modal(true, updates::dismiss)
    } else {
        panel.modal_trap()
    };
    Some(
        shade.child(
            panel
                .child(
                    head(tr("common:updateDialogTitle"), t)
                        .child(paragraph(subtitle, 13.0, t.muted)),
                )
                .child(scrolled(body, t))
                .children(progress)
                .child(
                    footer(t)
                        .child(spacer())
                        .child(
                            button("update-cancel", tr("common:cancel"), Look::Secondary, t)
                                .off(!updates.closable())
                                .on_press(updates::dismiss),
                        )
                        .child(
                            button("update-now", tr(label), Look::Primary, t)
                                .off(updates.busy())
                                .on_press(updates::install),
                        ),
                ),
        ),
    )
}

fn changelog(s: &State, t: &Theme) -> Option<El> {
    let count = s.updates.changelog?;
    let title = tr("routes:changelogTitle");
    let (shade, panel) = dialog("changelog", title, 560.0, t);
    Some(
        shade.child(
            panel
                .modal(true, updates::close_changelog)
                .child(head(title, t))
                .child(scrolled(
                    notes(updates::recent(updates::CHANGELOG, count), t),
                    t,
                ))
                .child(
                    footer(t).child(spacer()).child(
                        button("changelog-close", tr("common:close"), Look::Primary, t)
                            .on_press(updates::close_changelog),
                    ),
                ),
        ),
    )
}

/// The dialog that is open. An update goes before the notes of the last one.
pub fn view(s: &State, t: &Theme) -> Option<El> {
    update(s, t).or_else(|| changelog(s, t))
}
