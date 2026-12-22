//! The prompt over a player whose channel raids another.

use rune::{col, el, row, Cx, El};

use super::components::*;
use crate::i18n::{t as tr, tf};
use crate::raids;
use crate::state::State;
use crate::theme::Theme;

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let theme = Theme::resolve(s.settings.theme, cx.system_dark());
    let t = &theme;
    let root = el().w_full().h_full();
    let Some((raid, seconds)) = s.raids.shown() else {
        return root;
    };
    let names = [
        ("from", raid.from_channel.as_str()),
        ("to", raid.to_channel.as_str()),
    ];
    let title = tf("common:raidBannerTitle", &names);
    let body = tf(
        "common:raidBannerBody",
        &[("seconds", &seconds.to_string())],
    );
    root.child(
        row()
            .key("raid")
            .role("alertdialog")
            .label(title.as_str())
            .w_full()
            .h_full()
            .px(14.0)
            .gap(12.0)
            .center_y()
            .radius(RADIUS)
            .fill(t.elevated)
            .border(1.0, t.accent)
            .child(
                col()
                    .grow(1.0)
                    .min_w(0.0)
                    .gap(3.0)
                    .child(
                        paragraph(title, 13.5, t.text)
                            .font(style(13.5, SEMIBOLD))
                            .max_lines(2),
                    )
                    .child(line(body, 12.5, REGULAR, t.muted)),
            )
            .child(
                button("raid-follow", tr("common:raidFollowNow"), Look::Primary, t)
                    .on_press(|s: &mut State| raids::answer(s, true)),
            )
            .child(
                button("raid-stay", tr("common:raidStay"), Look::Secondary, t)
                    .on_press(|s: &mut State| raids::answer(s, false)),
            ),
    )
}
