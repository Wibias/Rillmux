//! Colours of `src/styles/global.css`, for both schemes.

use rune::Color;

use crate::settings::ThemeMode;

#[derive(Clone, Copy)]
pub struct Theme {
    pub bg: Color,
    pub elevated: Color,
    pub hover: Color,
    pub sunken: Color,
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
    pub danger: Color,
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
        let accent = Color::srgb(0x9147ff);
        let border = Color::srgb(0x2c2c2c);
        let text = Color::srgb(0xefeff1);
        Self {
            bg: Color::srgb(0x181818),
            elevated: Color::srgb(0x202020),
            hover: Color::srgb(0x262626),
            sunken: Color::srgb(0x101010),
            nav_bg: Color::srgb(0x101010),
            nav_hover: Color::WHITE.alpha(0.06),
            nav_active: accent.alpha(0.22),
            border,
            border_strong: Color::srgb(0x3c3c3c),
            topbar: Color::srgb(0x181818),
            text,
            muted: text.alpha(0.62),
            faint: text.alpha(0.52),
            accent,
            accent_hover: Color::srgb(0x772ce8),
            accent_light: Color::srgb(0xbf94ff),
            accent_soft: accent.alpha(0.16),
            accent_line: border.mix(accent, 0.58),
            danger: Color::srgb(0xe91916),
            success: Color::srgb(0x3dd68c),
        }
    }

    fn light() -> Self {
        let accent = Color::srgb(0x9147ff);
        let border = Color::srgb(0xd5d8de);
        Self {
            bg: Color::srgb(0xeef0f3),
            elevated: Color::WHITE,
            hover: Color::srgb(0xe6e8ec),
            sunken: Color::srgb(0xe4e6ea),
            nav_bg: Color::srgb(0xe8eaee),
            nav_hover: Color::srgb(0x0e0e10).alpha(0.05),
            nav_active: accent.alpha(0.12),
            border,
            border_strong: Color::srgb(0xb9bec8),
            topbar: Color::WHITE,
            text: Color::srgb(0x0e0e10),
            muted: Color::srgb(0x53535f),
            faint: Color::srgb(0x62626e),
            accent,
            accent_hover: Color::srgb(0x772ce8),
            accent_light: Color::srgb(0x5c16c5),
            accent_soft: accent.alpha(0.16),
            accent_line: border.mix(accent, 0.58),
            danger: Color::srgb(0xd32f2f),
            success: Color::srgb(0x1f8a4c),
        }
    }
}
