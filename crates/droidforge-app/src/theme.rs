//! Centralized Obsidian Forge Islands (Dark) and Studio Daylight (Light) design tokens
//! plus bundled Manrope & JetBrains Mono font registration.

use std::borrow::Cow;

use droidforge_domain::ThemeMode;
use gpui::{Hsla, rgb};

/// Embedded typography family names registered in GPUI's `TextSystem`.
pub mod font {
    pub const UI: &str = "Manrope";
    pub const MONO: &str = "JetBrains Mono";
}

/// Return raw TTF bytes for bundled Manrope and JetBrains Mono weights.
pub fn load_bundled_fonts() -> Vec<Cow<'static, [u8]>> {
    vec![
        Cow::Borrowed(include_bytes!("../assets/fonts/Manrope-Regular.ttf")),
        Cow::Borrowed(include_bytes!("../assets/fonts/Manrope-Medium.ttf")),
        Cow::Borrowed(include_bytes!("../assets/fonts/Manrope-SemiBold.ttf")),
        Cow::Borrowed(include_bytes!("../assets/fonts/Manrope-Bold.ttf")),
        Cow::Borrowed(include_bytes!("../assets/fonts/JetBrainsMono-Regular.ttf")),
        Cow::Borrowed(include_bytes!("../assets/fonts/JetBrainsMono-Medium.ttf")),
        Cow::Borrowed(include_bytes!("../assets/fonts/JetBrainsMono-SemiBold.ttf")),
    ]
}

/// Corner radius scale (px) for IntelliJ / Android Studio Islands surfaces.
#[allow(dead_code)]
pub mod radius {
    pub const SM: f32 = 6.0;
    pub const MD: f32 = 8.0;
    pub const CARD: f32 = 10.0;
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
    pub android: Hsla,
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
            bg_app: rgb(0x121316).into(),
            bg_editor: rgb(0x191b20).into(),
            bg_sidebar: rgb(0x1d1f25).into(),
            bg_panel: rgb(0x21242b).into(),
            bg_card: rgb(0x262a33).into(),
            bg_floating: rgb(0x2d323d).into(),
            bg_hover: rgb(0x333946).into(),
            bg_active: rgb(0x24385b).into(),
            bg_toolbar: rgb(0x191b20).into(),
            bg_statusbar: rgb(0x16181d).into(),
            border: rgb(0x2e333e).into(),
            border_subtle: rgb(0x252831).into(),
            text_primary: rgb(0xedf0f7).into(),
            text_secondary: rgb(0xa6aebd).into(),
            text_muted: rgb(0x737b8b).into(),
            accent: rgb(0x548af7).into(),
            android: rgb(0x3ddc84).into(),
            success: rgb(0x3ddc84).into(),
            warning: rgb(0xe5b567).into(),
            danger: rgb(0xf47067).into(),
            purple: rgb(0xb88cff).into(),
            cyan: rgb(0x56c2d6).into(),
            badge_kt: rgb(0xb88cff).into(),
            badge_xml: rgb(0xe5b567).into(),
            badge_gradle: rgb(0x3ddc84).into(),
            syntax_keyword: rgb(0xc792ea).into(),
            syntax_string: rgb(0x80cbc4).into(),
            syntax_comment: rgb(0x6d7583).into(),
            syntax_number: rgb(0xe5b567).into(),
        }
    }

    pub fn light() -> Self {
        Self {
            bg_app: rgb(0xe8ebf0).into(),
            bg_editor: rgb(0xffffff).into(),
            bg_sidebar: rgb(0xf7f8fa).into(),
            bg_panel: rgb(0xf3f5f8).into(),
            bg_card: rgb(0xffffff).into(),
            bg_floating: rgb(0xe6e9f0).into(),
            bg_hover: rgb(0xe1e5ed).into(),
            bg_active: rgb(0xdbe5fa).into(),
            bg_toolbar: rgb(0xf3f5f8).into(),
            bg_statusbar: rgb(0xeaeef4).into(),
            border: rgb(0xd4d9e2).into(),
            border_subtle: rgb(0xe4e8ef).into(),
            text_primary: rgb(0x181a1f).into(),
            text_secondary: rgb(0x4c5361).into(),
            text_muted: rgb(0x747c8c).into(),
            accent: rgb(0x2c6bed).into(),
            android: rgb(0x1a9e58).into(),
            success: rgb(0x1a9e58).into(),
            warning: rgb(0xa86400).into(),
            danger: rgb(0xcc3333).into(),
            purple: rgb(0x7240d8).into(),
            cyan: rgb(0x0b7c91).into(),
            badge_kt: rgb(0x7240d8).into(),
            badge_xml: rgb(0xa86400).into(),
            badge_gradle: rgb(0x1a9e58).into(),
            syntax_keyword: rgb(0x7240d8).into(),
            syntax_string: rgb(0x1a7f4b).into(),
            syntax_comment: rgb(0x747c8c).into(),
            syntax_number: rgb(0xa86400).into(),
        }
    }
}
