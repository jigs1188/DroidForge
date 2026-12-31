//! Reusable IntelliJ / Android Studio Islands UI components for DroidForge.
//!
//! Zero emojis are used; icons are rendered via native GPUI `svg()` primitives,
//! project monograms, and monospace keycaps aligned to `Palette` tokens.

use std::path::Path;

use gpui::{
    Context, FontWeight, Hsla, InteractiveElement, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, div, px,
};

use crate::icons;
use crate::state::{DroidForgeApp, FormField};
use crate::theme::{Palette, font, radius};

/// Compact bordered secondary IDE button with hover feedback and non-shrinking width.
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
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(radius::SM))
        .bg(p.bg_card)
        .border_1()
        .border_color(p.border)
        .hover(move |s| s.bg(p.bg_hover).border_color(p.text_muted))
        .font_family(font::UI)
        .font_weight(FontWeight::MEDIUM)
        .text_xs()
        .text_color(p.text_primary)
        .cursor_pointer()
        .on_click(cx.listener(move |this, _, _, cx| on_click(this, cx)))
        .child(label)
}

/// Compact bordered secondary IDE button with explicit enabled/disabled state.
pub fn ide_btn_state(
    id: impl Into<SharedString>,
    label: impl Into<String>,
    enabled: bool,
    p: Palette,
    cx: &mut Context<DroidForgeApp>,
    on_click: impl Fn(&mut DroidForgeApp, &mut Context<DroidForgeApp>) + 'static,
) -> impl IntoElement {
    let label = label.into();
    let el = div()
        .id(id.into())
        .h(px(28.0))
        .px_2p5()
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(radius::SM))
        .bg(if enabled { p.bg_card } else { p.bg_panel })
        .border_1()
        .border_color(if enabled { p.border } else { p.border_subtle })
        .font_family(font::UI)
        .font_weight(FontWeight::MEDIUM)
        .text_xs()
        .text_color(if enabled {
            p.text_primary
        } else {
            p.text_muted
        });
    if enabled {
        el.hover(move |s| s.bg(p.bg_hover).border_color(p.text_muted))
            .cursor_pointer()
            .on_click(cx.listener(move |this, _, _, cx| on_click(this, cx)))
            .child(label)
    } else {
        el.cursor_default().child(label)
    }
}

/// Secondary IDE button with a crisp leading SVG icon.
pub fn ide_icon_btn(
    id: impl Into<SharedString>,
    svg_data: &'static [u8],
    icon_color: Hsla,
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
        .flex_none()
        .flex()
        .flex_row()
        .items_center()
        .justify_center()
        .gap_1p5()
        .rounded(px(radius::SM))
        .bg(p.bg_card)
        .border_1()
        .border_color(p.border)
        .hover(move |s| s.bg(p.bg_hover).border_color(p.text_muted))
        .font_family(font::UI)
        .font_weight(FontWeight::MEDIUM)
        .text_xs()
        .text_color(p.text_primary)
        .cursor_pointer()
        .on_click(cx.listener(move |this, _, _, cx| on_click(this, cx)))
        .child(icons::icon(svg_data, 13.0, icon_color))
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
        .flex_none()
        .flex()
        .items_center()
        .rounded(px(radius::SM))
        .hover(move |s| s.bg(p.bg_hover))
        .font_family(font::UI)
        .font_weight(FontWeight::MEDIUM)
        .text_xs()
        .text_color(color)
        .cursor_pointer()
        .on_click(cx.listener(move |this, _, _, cx| on_click(this, cx)))
        .child(label)
}

/// Accent primary button (e.g. Run, New Project, Open, Create).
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
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .gap_1p5()
        .rounded(px(radius::SM))
        .bg(bg)
        .font_family(font::UI)
        .font_weight(FontWeight::SEMIBOLD)
        .text_xs()
        .text_color(fg)
        .cursor_pointer()
        .on_click(cx.listener(move |this, _, _, cx| on_click(this, cx)))
        .child(label)
}

/// Accent primary button with a leading SVG icon.
pub fn ide_accent_icon_btn(
    id: impl Into<SharedString>,
    svg_data: &'static [u8],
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
        .flex_none()
        .flex()
        .flex_row()
        .items_center()
        .justify_center()
        .gap_1p5()
        .rounded(px(radius::SM))
        .bg(bg)
        .font_family(font::UI)
        .font_weight(FontWeight::SEMIBOLD)
        .text_xs()
        .text_color(fg)
        .cursor_pointer()
        .on_click(cx.listener(move |this, _, _, cx| on_click(this, cx)))
        .child(icons::icon(svg_data, 13.0, fg))
        .child(label)
}

/// Crisp geometric DroidForge Android Studio emblem badge with embedded SVG visor.
pub fn droid_forge_mark(size_px: f32, p: Palette) -> impl IntoElement {
    let icon_size = (size_px * 0.58).round();
    div()
        .w(px(size_px))
        .h(px(size_px))
        .flex_none()
        .rounded(px(if size_px >= 32.0 {
            radius::MD
        } else {
            radius::SM
        }))
        .bg(p.android)
        .flex()
        .items_center()
        .justify_center()
        .child(icons::icon(icons::DROID_FORGE_EMBLEM, icon_size, p.bg_app))
}

/// Deterministic 2-letter Android Studio project monogram avatar.
pub fn project_monogram(name: &str, size_px: f32, p: Palette) -> impl IntoElement {
    let initials: String = name
        .split(|c: char| !c.is_alphanumeric())
        .filter(|part| !part.is_empty())
        .take(2)
        .filter_map(|part| part.chars().next())
        .collect::<String>()
        .to_uppercase();
    let initials = if initials.is_empty() {
        name.chars().take(2).collect::<String>().to_uppercase()
    } else {
        initials
    };
    let initials = if initials.is_empty() {
        "AP".to_string()
    } else {
        initials
    };

    let hash: usize = name
        .bytes()
        .fold(0usize, |acc, b| acc.wrapping_add(b as usize));
    let palette_colors = [p.android, p.accent, p.purple, p.cyan, p.warning];
    let tint = palette_colors[hash % palette_colors.len()];

    div()
        .w(px(size_px))
        .h(px(size_px))
        .flex_none()
        .rounded(px(if size_px >= 30.0 { radius::MD } else { 4.0 }))
        .bg(p.bg_floating)
        .border_1()
        .border_color(tint)
        .flex()
        .items_center()
        .justify_center()
        .font_family(font::MONO)
        .font_weight(FontWeight::SEMIBOLD)
        .text_size(px(if size_px >= 30.0 { 11.5 } else { 9.0 }))
        .text_color(tint)
        .child(initials)
}

/// Monospace keyboard shortcut badge (`Ctrl+K`, `Shift+F10`, etc.).
pub fn keycap(label: &'static str, p: Palette) -> impl IntoElement {
    div()
        .px_1p5()
        .py_0p5()
        .flex_none()
        .rounded(px(4.0))
        .bg(p.bg_floating)
        .border_1()
        .border_color(p.border)
        .font_family(font::MONO)
        .text_size(px(10.0))
        .text_color(p.text_secondary)
        .child(label)
}

/// Uniform rounded square icon badge for providers and section headers.
pub fn icon_chip(code: &'static str, color: Hsla, p: Palette) -> impl IntoElement {
    div()
        .w(px(22.0))
        .h(px(22.0))
        .flex_none()
        .rounded(px(radius::SM))
        .bg(p.bg_floating)
        .border_1()
        .border_color(color)
        .flex()
        .items_center()
        .justify_center()
        .font_family(font::MONO)
        .font_weight(FontWeight::MEDIUM)
        .text_size(px(9.5))
        .text_color(color)
        .child(code)
}

/// Pill-shaped status badge with leading status dot.
pub fn status_badge(label: impl Into<String>, color: Hsla, p: Palette) -> impl IntoElement {
    div()
        .px_2()
        .py_0p5()
        .flex_none()
        .rounded_full()
        .bg(p.bg_floating)
        .border_1()
        .border_color(p.border)
        .flex()
        .flex_row()
        .items_center()
        .gap_1p5()
        .font_family(font::UI)
        .text_size(px(11.0))
        .text_color(color)
        .child(div().w(px(6.0)).h(px(6.0)).rounded_full().bg(color))
        .child(label.into())
}

/// Interactive text input box wired to `DroidForgeApp::focus_form_field` with overflow safety.
pub fn studio_input_box(
    id: &'static str,
    value: &str,
    placeholder: &'static str,
    focused: bool,
    p: Palette,
    cx: &mut Context<DroidForgeApp>,
    field: FormField,
) -> impl IntoElement {
    let is_empty = value.is_empty();
    let display = if is_empty {
        placeholder.to_string()
    } else if focused {
        format!("{value}|")
    } else {
        value.to_string()
    };

    div()
        .id(id)
        .w_full()
        .min_w_0()
        .h(px(32.0))
        .px_2p5()
        .rounded(px(radius::SM))
        .bg(p.bg_editor)
        .border_1()
        .border_color(if focused { p.accent } else { p.border })
        .hover(move |s| s.border_color(if focused { p.accent } else { p.text_muted }))
        .flex()
        .items_center()
        .overflow_hidden()
        .font_family(font::UI)
        .text_xs()
        .text_color(if is_empty {
            p.text_muted
        } else {
            p.text_primary
        })
        .cursor_pointer()
        .on_click(cx.listener(move |this, _, window, cx| {
            window.focus(&this.form_focus_handle, cx);
            this.focus_form_field(field, cx);
        }))
        .child(display)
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
        .gap_2()
        .border_b_1()
        .border_color(p.border_subtle)
        .text_xs()
        .child(div().flex_none().text_color(p.text_secondary).child(label))
        .child(
            div()
                .min_w_0()
                .overflow_hidden()
                .font_family(font::MONO)
                .text_size(px(11.0))
                .text_color(value_color)
                .child(value.into()),
        )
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
    _badge: &'static str,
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
                .w(px(440.0))
                .p_6()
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
                        .w(px(46.0))
                        .h(px(46.0))
                        .rounded(px(radius::MD))
                        .bg(p.bg_floating)
                        .border_1()
                        .border_color(badge_color)
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(icons::icon(icons::DROID_FORGE_EMBLEM, 24.0, badge_color)),
                )
                .child(
                    div()
                        .font_family(font::UI)
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_base()
                        .text_color(p.text_primary)
                        .child(title),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(p.text_secondary)
                        .child(description),
                )
                .child(
                    div()
                        .pt_1()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(ide_accent_btn(
                            action.id,
                            action.label,
                            p.accent,
                            p.bg_editor,
                            cx,
                            action.on_action,
                        ))
                        .child(ide_btn(
                            "es-welcome",
                            "Welcome Screen",
                            p,
                            cx,
                            |this, cx| this.navigate(droidforge_domain::NavSection::Overview, cx),
                        )),
                ),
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
        "js" | "jsx" | "mjs" => ("JS", p.warning),
        "ts" | "tsx" => ("TS", p.accent),
        "css" => ("CS", p.cyan),
        "html" => ("HT", p.danger),
        "toml" => ("TM", p.cyan),
        "properties" | "pro" => ("CF", p.text_muted),
        "md" => ("MD", p.text_secondary),
        "rs" => ("RS", p.warning),
        _ => ("TX", p.text_muted),
    }
}
