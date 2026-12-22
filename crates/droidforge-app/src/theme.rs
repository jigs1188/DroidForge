//! Dark and Light IDE design tokens inspired by JetBrains New UI / Android Studio.
//!
//! Default theme is Dark (`#1E1F22` editor, `#25262B` tool windows, `#2B2D30` chrome).
//! Light theme uses warm neutral surfaces instead of inverted dark colors.

use droidforge_domain::ThemeMode;
use gpui::{Hsla, rgb};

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
            bg_app: rgb(0x1e1f22).into(),
            bg_editor: rgb(0x1e1f22).into(),
            bg_sidebar: rgb(0x25262b).into(),
            bg_panel: rgb(0x25262b).into(),
            bg_card: rgb(0x2b2d30).into(),
            bg_floating: rgb(0x303238).into(),
            bg_hover: rgb(0x2e3036).into(),
            bg_active: rgb(0x353841).into(),
            bg_toolbar: rgb(0x2b2d30).into(),
            bg_statusbar: rgb(0x2b2d30).into(),
            border: rgb(0x393b40).into(),
            border_subtle: rgb(0x303238).into(),
            text_primary: rgb(0xdfe1e5).into(),
            text_secondary: rgb(0xa0a4ad).into(),
            text_muted: rgb(0x777c86).into(),
            accent: rgb(0x6b9eff).into(),
            accent_secondary: rgb(0x4c8ddb).into(),
            success: rgb(0x65b88a).into(),
            warning: rgb(0xe6b566).into(),
            danger: rgb(0xe47777).into(),
            purple: rgb(0xb69cff).into(),
            cyan: rgb(0x66c7d9).into(),
            badge_kt: rgb(0xb69cff).into(),
            badge_xml: rgb(0xe6b566).into(),
            badge_gradle: rgb(0x65b88a).into(),
            syntax_keyword: rgb(0xb69cff).into(),
            syntax_string: rgb(0x65b88a).into(),
            syntax_comment: rgb(0x777c86).into(),
            syntax_number: rgb(0xe6b566).into(),
        }
    }

    pub fn light() -> Self {
        Self {
            bg_app: rgb(0xf4f5f7).into(),
            bg_editor: rgb(0xffffff).into(),
            bg_sidebar: rgb(0xf7f8fa).into(),
            bg_panel: rgb(0xf7f8fa).into(),
            bg_card: rgb(0xffffff).into(),
            bg_floating: rgb(0xebedf2).into(),
            bg_hover: rgb(0xebedf2).into(),
            bg_active: rgb(0xdfe7f6).into(),
            bg_toolbar: rgb(0xf0f2f5).into(),
            bg_statusbar: rgb(0xebedf2).into(),
            border: rgb(0xd8dde6).into(),
            border_subtle: rgb(0xe6e9ef).into(),
            text_primary: rgb(0x1f2329).into(),
            text_secondary: rgb(0x4c5461).into(),
            text_muted: rgb(0x737b89).into(),
            accent: rgb(0x2e6be6).into(),
            accent_secondary: rgb(0x2556b8).into(),
            success: rgb(0x257a4d).into(),
            warning: rgb(0x9a5d00).into(),
            danger: rgb(0xc23535).into(),
            purple: rgb(0x6c3bd4).into(),
            cyan: rgb(0x0c7a8c).into(),
            badge_kt: rgb(0x6c3bd4).into(),
            badge_xml: rgb(0x9a5d00).into(),
            badge_gradle: rgb(0x257a4d).into(),
            syntax_keyword: rgb(0x6c3bd4).into(),
            syntax_string: rgb(0x1f7a4c).into(),
            syntax_comment: rgb(0x737b89).into(),
            syntax_number: rgb(0x9a5d00).into(),
        }
    }
}
