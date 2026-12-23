//! Reusable compact IDE UI components and design primitives for DroidForge.
//!
//! Styled after `droidforge-screens.html` using the centralized `Palette`,
//! `space`, and `radius` tokens.

use std::path::Path;

use gpui::{
    Context, Hsla, InteractiveElement, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, div, px,
};

use crate::state::DroidForgeApp;
use crate::theme::{Palette, radius};

/// Compact bordered secondary IDE button with hover feedback.
pub fn ide_btn(
    id: impl Into<SharedString>,
    label: impl Into<String>,
    p: Palette,
    cx: &mut Context<DroidForgeApp>,
    on_click: impl Fn(&mut DroidForgeApp, &mut Context<DroidForgeApp>) + 'static,
) -> impl IntoElement {
    let label = label.into();
    div()
        .id(id.into())
        .h(px(28.0))
        .px_2p5()
        .flex()
        .items_center()
        .rounded(px(radius::CONTROL))
        .bg(p.bg_floating)
        .border_1()
        .border_color(p.border)
        .hover(move |s| s.bg(p.bg_hover).border_color(p.accent_secondary))
        .text_xs()
        .text_color(p.text_primary)
        .cursor_pointer()
        .on_click(cx.listener(move |this, _, _, cx| on_click(this, cx)))
        .child(label)
}

/// Borderless ghost button for dense toolbars and tab strips.
#[allow(dead_code)]
pub fn ide_ghost_btn(
    id: impl Into<SharedString>,
    label: impl Into<String>,
    color: Hsla,
    p: Palette,
    cx: &mut Context<DroidForgeApp>,
    on_click: impl Fn(&mut DroidForgeApp, &mut Context<DroidForgeApp>) + 'static,
) -> impl IntoElement {
    let label = label.into();
    div()
        .id(id.into())
        .h(px(24.0))
        .px_2()
        .flex()
        .items_center()
        .rounded(px(radius::CONTROL))
        .hover(move |s| s.bg(p.bg_hover))
        .text_xs()
        .text_color(color)
        .cursor_pointer()
        .on_click(cx.listener(move |this, _, _, cx| on_click(this, cx)))
        .child(label)
}

/// Accent primary button (e.g. Run, Open Project, Save).
pub fn ide_accent_btn(
    id: impl Into<SharedString>,
    label: impl Into<String>,
    bg: Hsla,
    fg: Hsla,
    cx: &mut Context<DroidForgeApp>,
    on_click: impl Fn(&mut DroidForgeApp, &mut Context<DroidForgeApp>) + 'static,
) -> impl IntoElement {
    let label = label.into();
    div()
        .id(id.into())
        .h(px(28.0))
        .px_3()
        .flex()
        .items_center()
        .gap_1()
        .rounded(px(radius::CONTROL))
        .bg(bg)
        .text_xs()
        .text_color(fg)
        .cursor_pointer()
        .on_click(cx.listener(move |this, _, _, cx| on_click(this, cx)))
        .child(label)
}

/// Sidebar navigation row with optional cyan left accent bar when active.
#[allow(dead_code)]
pub fn nav_item(
    id: impl Into<SharedString>,
    glyph: &'static str,
    label: &'static str,
    active: bool,
    p: Palette,
    cx: &mut Context<DroidForgeApp>,
    on_click: impl Fn(&mut DroidForgeApp, &mut Context<DroidForgeApp>) + 'static,
) -> impl IntoElement {
    div()
        .id(id.into())
        .h(px(32.0))
        .px_2()
        .rounded(px(radius::CONTROL))
        .bg(if active { p.bg_active } else { p.bg_sidebar })
        .border_l_2()
        .border_color(if active { p.accent } else { p.bg_sidebar })
        .hover(move |s| s.bg(p.bg_hover))
        .flex()
        .flex_row()
        .items_center()
        .gap_2()
        .text_xs()
        .cursor_pointer()
        .on_click(cx.listener(move |this, _, _, cx| on_click(this, cx)))
        .child(
            div()
                .w(px(16.0))
                .text_color(if active { p.accent } else { p.text_muted })
                .child(glyph),
        )
        .child(
            div()
                .text_color(if active {
                    p.text_primary
                } else {
                    p.text_secondary
                })
                .child(label),
        )
}

/// Uppercase section kicker label matching the design handoff.
#[allow(dead_code)]
pub fn section_kicker(text: &'static str, color: Hsla) -> impl IntoElement {
    div()
        .text_xs()
        .text_color(color)
        .child(text.to_ascii_uppercase())
}

/// Compact metric card used in device, SDK, and build summary views.
#[allow(dead_code)]
pub fn metric_card(
    caption: &'static str,
    value: impl Into<String>,
    sub: impl Into<String>,
    sub_color: Hsla,
    p: Palette,
) -> impl IntoElement {
    div()
        .flex_1()
        .p_3()
        .rounded(px(radius::MD))
        .bg(p.bg_panel)
        .border_1()
        .border_color(p.border)
        .flex()
        .flex_col()
        .gap_1()
        .child(div().text_xs().text_color(p.text_muted).child(caption))
        .child(
            div()
                .text_lg()
                .text_color(p.text_primary)
                .child(value.into()),
        )
        .child(div().text_xs().text_color(sub_color).child(sub.into()))
}

/// Uniform 22x22 rounded icon badge for navigation, file types, and providers.
pub fn icon_chip(code: &'static str, color: Hsla, p: Palette) -> impl IntoElement {
    div()
        .w(px(22.0))
        .h(px(22.0))
        .rounded(px(radius::SM))
        .bg(p.bg_floating)
        .border_1()
        .border_color(color)
        .flex()
        .items_center()
        .justify_center()
        .text_xs()
        .text_color(color)
        .child(code)
}

/// Pill-shaped status badge with leading status dot.
#[allow(dead_code)]
pub fn status_badge(label: impl Into<String>, color: Hsla, p: Palette) -> impl IntoElement {
    div()
        .px_2()
        .py_0p5()
        .rounded(px(radius::SM))
        .bg(p.bg_floating)
        .border_1()
        .border_color(color)
        .flex()
        .flex_row()
        .items_center()
        .gap_1()
        .text_xs()
        .text_color(color)
        .child(div().w(px(6.0)).h(px(6.0)).rounded_full().bg(color))
        .child(label.into())
}

/// Compact key-value row with subtle divider for tool windows and metadata panels.
pub fn kv_row(
    label: &'static str,
    value: impl Into<String>,
    value_color: Hsla,
    p: Palette,
) -> impl IntoElement {
    div()
        .py_1()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .border_b_1()
        .border_color(p.border_subtle)
        .text_xs()
        .child(div().text_color(p.text_secondary).child(label))
        .child(div().text_color(value_color).child(value.into()))
}

/// Minimal empty-state hint inside a compact tool window.
pub fn empty_hint(message: &'static str, p: Palette) -> impl IntoElement {
    div()
        .p_3()
        .text_xs()
        .text_color(p.text_muted)
        .child(message)
}

/// Action descriptor for an empty-state panel button.
type EmptyAction = Box<dyn Fn(&mut DroidForgeApp, &mut Context<DroidForgeApp>)>;

/// Action descriptor for an empty-state panel button.
pub struct EmptyStateAction {
    pub id: &'static str,
    pub label: &'static str,
    pub on_action: EmptyAction,
}

/// Purposeful IDE empty state card with icon badge, heading, description, and action button.
pub fn empty_state_panel(
    badge: &'static str,
    badge_color: Hsla,
    title: &'static str,
    description: &'static str,
    action: EmptyStateAction,
    p: Palette,
    cx: &mut Context<DroidForgeApp>,
) -> impl IntoElement {
    div()
        .size_full()
        .flex()
        .items_center()
        .justify_center()
        .p_6()
        .child(
            div()
                .w(px(420.0))
                .p_5()
                .rounded(px(radius::CARD))
                .bg(p.bg_panel)
                .border_1()
                .border_color(p.border)
                .flex()
                .flex_col()
                .items_center()
                .gap_3()
                .child(
                    div()
                        .w(px(40.0))
                        .h(px(40.0))
                        .rounded(px(radius::MD))
                        .bg(p.bg_floating)
                        .border_1()
                        .border_color(badge_color)
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_sm()
                        .text_color(badge_color)
                        .child(badge),
                )
                .child(div().text_sm().text_color(p.text_primary).child(title))
                .child(div().text_xs().text_color(p.text_muted).child(description))
                .child(ide_accent_btn(
                    action.id,
                    action.label,
                    p.accent,
                    p.bg_app,
                    cx,
                    action.on_action,
                )),
        )
}

/// Short, color-coded file-type tag for Android/iOS project trees and editor tabs.
pub fn file_type_badge(path: &Path, p: Palette) -> (&'static str, Hsla) {
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default()
        .to_lowercase();
    if name.ends_with(".gradle.kts") || name.ends_with(".gradle") {
        return ("GR", p.badge_gradle);
    }
    match path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default()
    {
        "kt" | "kts" => ("KT", p.badge_kt),
        "swift" => ("SW", p.warning),
        "java" => ("JV", p.danger),
        "xml" => ("XM", p.badge_xml),
        "json" => ("JS", p.warning),
        "toml" => ("TM", p.cyan),
        "md" => ("MD", p.text_secondary),
        "rs" => ("RS", p.warning),
        _ => ("TX", p.text_muted),
    }
}
