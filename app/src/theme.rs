//! Colours of the interface, for both schemes.

use rune::Color;

use crate::settings::ThemeMode;

#[derive(Clone, Copy)]
pub struct Theme {
    pub bg: Color,
    pub elevated: Color,
    pub hover: Color,
    pub sunken: Color,
    /// Buttons: stands out on the page and on a card.
    pub control: Color,
    pub control_hover: Color,
    pub nav_bg: Color,
    pub nav_hover: Color,
    pub nav_active: Color,
    pub border: Color,
    pub border_strong: Color,
    pub topbar: Color,
    pub text: Color,
    pub muted: Color,
    pub faint: Color,
    pub accent: Color,
    pub accent_hover: Color,
    pub accent_light: Color,
    pub accent_soft: Color,
    pub accent_line: Color,
    /// Behind white text. As text, use `danger_text`.
    pub danger: Color,
    pub danger_text: Color,
    /// Fill and border of a warning.
    pub danger_soft: Color,
    pub danger_line: Color,
    pub success: Color,
}

impl Theme {
    pub fn resolve(mode: ThemeMode, system_dark: bool) -> Self {
        match mode {
            ThemeMode::Dark => Self::dark(),
            ThemeMode::Light => Self::light(),
            ThemeMode::System if system_dark => Self::dark(),
            ThemeMode::System => Self::light(),
        }
    }

    fn dark() -> Self {
        let accent = Color::srgb(0x7a3cf0);
        let border = Color::srgb(0x2b2738);
        Self {
            bg: Color::srgb(0x16141d),
            elevated: Color::srgb(0x1e1b28),
            hover: Color::srgb(0x292537),
            sunken: Color::srgb(0x100e15),
            control: Color::srgb(0x282436),
            control_hover: Color::srgb(0x343047),
            nav_bg: Color::srgb(0x110f17),
            nav_hover: Color::WHITE.alpha(0.05),
            nav_active: accent.alpha(0.28),
            border,
            border_strong: Color::srgb(0x423c55),
            topbar: Color::srgb(0x110f17),
            text: Color::srgb(0xf1eff6),
            muted: Color::srgb(0xa8a3b8),
            faint: Color::srgb(0x928ca2),
            accent,
            accent_hover: Color::srgb(0x8a52f5),
            accent_light: Color::srgb(0xb79bff),
            accent_soft: accent.alpha(0.24),
            accent_line: border.mix(accent, 0.7),
            danger: Color::srgb(0xe02f3c),
            danger_text: Color::srgb(0xff8a8f),
            danger_soft: Color::srgb(0x371c29),
            danger_line: Color::srgb(0x74303f),
            success: Color::srgb(0x3dd68c),
        }
    }

    fn light() -> Self {
        let accent = Color::srgb(0x7a3cf0);
        let border = Color::srgb(0xdcd8e6);
        Self {
            bg: Color::srgb(0xf6f4fa),
            elevated: Color::WHITE,
            hover: Color::srgb(0xeeebf5),
            sunken: Color::srgb(0xf0ecf6),
            control: Color::WHITE,
            control_hover: Color::srgb(0xeeebf5),
            nav_bg: Color::srgb(0xefecf6),
            nav_hover: Color::srgb(0x16121f).alpha(0.05),
            nav_active: accent.alpha(0.13),
            border,
            border_strong: Color::srgb(0xbdb6cc),
            topbar: Color::srgb(0xefecf6),
            text: Color::srgb(0x16121f),
            muted: Color::srgb(0x575066),
            faint: Color::srgb(0x655e75),
            accent,
            accent_hover: Color::srgb(0x672bd8),
            accent_light: Color::srgb(0x5b21c9),
            accent_soft: accent.alpha(0.13),
            accent_line: border.mix(accent, 0.58),
            danger: Color::srgb(0xd42836),
            danger_text: Color::srgb(0xb51d2a),
            danger_soft: Color::srgb(0xfdecee),
            danger_line: Color::srgb(0xeba9b0),
            success: Color::srgb(0x187443),
        }
    }
}
