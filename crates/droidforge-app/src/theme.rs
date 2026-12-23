//! Centralized DroidForge design tokens matching `droidforge-screens.html`.
//!
//! Deep navy / charcoal dark theme with cool cyan accent (`#55D5E3`) and
//! restrained lime-green success (`#87DCA3`).

use droidforge_domain::ThemeMode;
use gpui::{Hsla, rgb};

/// Centralized spacing scale (px).
#[allow(dead_code)]
pub mod space {
    pub const XS: f32 = 4.0;
    pub const SM: f32 = 8.0;
    pub const MD: f32 = 12.0;
    pub const LG: f32 = 16.0;
    pub const XL: f32 = 24.0;
    pub const XXL: f32 = 32.0;
}

/// Centralized corner radius scale (px).
#[allow(dead_code)]
pub mod radius {
    pub const SM: f32 = 6.0;
    pub const CONTROL: f32 = 7.0;
    pub const MD: f32 = 9.0;
    pub const CARD: f32 = 10.0;
    pub const WINDOW: f32 = 14.0;
}

#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub bg_app: Hsla,
    pub bg_editor: Hsla,
    pub bg_sidebar: Hsla,
    pub bg_panel: Hsla,
    pub bg_card: Hsla,
    pub bg_floating: Hsla,
    pub bg_hover: Hsla,
    pub bg_active: Hsla,
    pub bg_toolbar: Hsla,
    pub bg_statusbar: Hsla,
    pub border: Hsla,
    pub border_subtle: Hsla,
    pub text_primary: Hsla,
    pub text_secondary: Hsla,
    pub text_muted: Hsla,
    pub accent: Hsla,
    pub accent_secondary: Hsla,
    pub success: Hsla,
    pub warning: Hsla,
    pub danger: Hsla,
    pub purple: Hsla,
    pub cyan: Hsla,
    pub badge_kt: Hsla,
    pub badge_xml: Hsla,
    pub badge_gradle: Hsla,
    // Dedicated syntax colors
    pub syntax_keyword: Hsla,
    pub syntax_string: Hsla,
    pub syntax_comment: Hsla,
    pub syntax_number: Hsla,
}

impl Palette {
    pub fn for_mode(mode: ThemeMode) -> Self {
        match mode {
            ThemeMode::Dark => Self::dark(),
            ThemeMode::Light => Self::light(),
        }
    }

    pub fn dark() -> Self {
        Self {
            bg_app: rgb(0x0b1118).into(),
            bg_editor: rgb(0x0b1219).into(),
            bg_sidebar: rgb(0x0e151d).into(),
            bg_panel: rgb(0x121c26).into(),
            bg_card: rgb(0x121c26).into(),
            bg_floating: rgb(0x18232e).into(),
            bg_hover: rgb(0x1a2a36).into(),
            bg_active: rgb(0x1d303a).into(),
            bg_toolbar: rgb(0x101820).into(),
            bg_statusbar: rgb(0x13212b).into(),
            border: rgb(0x293947).into(),
            border_subtle: rgb(0x263443).into(),
            text_primary: rgb(0xe9f0f6).into(),
            text_secondary: rgb(0x8697a7).into(),
            text_muted: rgb(0x637587).into(),
            accent: rgb(0x55d5e3).into(),
            accent_secondary: rgb(0x25889c).into(),
            success: rgb(0x87dca3).into(),
            warning: rgb(0xe5bc76).into(),
            danger: rgb(0xf18c95).into(),
            purple: rgb(0xc6aaff).into(),
            cyan: rgb(0x55d5e3).into(),
            badge_kt: rgb(0xc6aaff).into(),
            badge_xml: rgb(0xe5bc76).into(),
            badge_gradle: rgb(0x87dca3).into(),
            syntax_keyword: rgb(0xc3a6f7).into(),
            syntax_string: rgb(0xa7d88d).into(),
            syntax_comment: rgb(0x6c8293).into(),
            syntax_number: rgb(0xe5b46d).into(),
        }
    }

    pub fn light() -> Self {
        Self {
            bg_app: rgb(0xf4f6f9).into(),
            bg_editor: rgb(0xffffff).into(),
            bg_sidebar: rgb(0xf0f3f7).into(),
            bg_panel: rgb(0xffffff).into(),
            bg_card: rgb(0xffffff).into(),
            bg_floating: rgb(0xe8edf3).into(),
            bg_hover: rgb(0xe2e8f0).into(),
            bg_active: rgb(0xd7eef2).into(),
            bg_toolbar: rgb(0xeef2f6).into(),
            bg_statusbar: rgb(0xe6ecf2).into(),
            border: rgb(0xd0d9e3).into(),
            border_subtle: rgb(0xe1e7ee).into(),
            text_primary: rgb(0x16202a).into(),
            text_secondary: rgb(0x4b5c6b).into(),
            text_muted: rgb(0x708294).into(),
            accent: rgb(0x0f8a99).into(),
            accent_secondary: rgb(0x0c6f7c).into(),
            success: rgb(0x1f7a4c).into(),
            warning: rgb(0x9a6200).into(),
            danger: rgb(0xb93240).into(),
            purple: rgb(0x6c3bd4).into(),
            cyan: rgb(0x0f8a99).into(),
            badge_kt: rgb(0x6c3bd4).into(),
            badge_xml: rgb(0x9a6200).into(),
            badge_gradle: rgb(0x1f7a4c).into(),
            syntax_keyword: rgb(0x6c3bd4).into(),
            syntax_string: rgb(0x1f7a4c).into(),
            syntax_comment: rgb(0x6e7f90).into(),
            syntax_number: rgb(0x9a6200).into(),
        }
    }
}
