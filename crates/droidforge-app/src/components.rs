//! Reusable compact IDE UI components and design primitives for DroidForge.
//!
//! No emojis are used anywhere; icons are rendered as crisp, uniform, color-coded
//! geometric badges aligned to the centralized `Palette` tokens.

use std::path::Path;

use gpui::{
    Context, Hsla, InteractiveElement, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, div, px,
};

use crate::state::DroidForgeApp;
use crate::theme::Palette;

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
        .h(px(24.0))
        .px_2()
        .flex()
        .items_center()
        .rounded_sm()
        .bg(p.bg_card)
        .border_1()
        .border_color(p.border)
        .hover(move |s| s.bg(p.bg_hover).border_color(p.text_muted))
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
        .h(px(22.0))
        .px_1p5()
        .flex()
        .items_center()
        .rounded_sm()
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
        .h(px(24.0))
        .px_2p5()
        .flex()
        .items_center()
        .gap_1()
        .rounded_sm()
        .bg(bg)
        .text_xs()
        .text_color(fg)
        .cursor_pointer()
        .on_click(cx.listener(move |this, _, _, cx| on_click(this, cx)))
        .child(label)
}

/// Uniform 18x18 rounded square icon badge for navigation, file types, and providers.
pub fn icon_chip(code: &'static str, color: Hsla, p: Palette) -> impl IntoElement {
    div()
        .w(px(18.0))
        .h(px(18.0))
        .rounded_sm()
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
        .rounded_full()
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
                .rounded_md()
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
                        .rounded_md()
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
                    p.bg_editor,
                    cx,
                    action.on_action,
                )),
        )
}

/// Short, color-coded file-type tag (no emojis) for Android project trees and editor tabs.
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
        "java" => ("JV", p.danger),
        "xml" => ("XM", p.badge_xml),
        "json" => ("JS", p.warning),
        "toml" => ("TM", p.cyan),
        "md" => ("MD", p.text_secondary),
        "rs" => ("RS", p.warning),
        _ => ("TX", p.text_muted),
    }
}
