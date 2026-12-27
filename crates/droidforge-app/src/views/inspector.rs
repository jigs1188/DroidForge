//! Central Code Editor view (Android Studio Islands style).
//!
//! Full-bleed JetBrains Mono code surface on `p.bg_editor` with file-type tab badges,
//! per-tab close button, active tab accent bar, dedicated syntax colors, current-line
//! highlight, Explain with AI action, and a purposeful empty state when no file is open.

use gpui::{
    Context, InteractiveElement, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, div, px,
};

use crate::components::{empty_state_panel, file_type_badge, ide_btn};
use crate::editor::{SyntaxTokenKind, tokenize_line};
use crate::state::DroidForgeApp;
use crate::theme::{Palette, font};

const VISIBLE_LINES: usize = 52;

pub fn render(
    app: &DroidForgeApp,
    p: Palette,
    cx: &mut Context<DroidForgeApp>,
) -> impl IntoElement {
    let active_idx = app.editor.active_index;
    let active_tab = app.editor.active_tab();
    let scroll_line = app.editor_scroll_line;
    let font_size = app.settings.editor_font_size as f32;
    let show_line_numbers = app.settings.editor_show_line_numbers;

    div()
        .size_full()
        .min_w_0()
        .min_h_0()
        .flex()
        .flex_col()
        .bg(p.bg_editor)
        .overflow_hidden()
        .child(
            div()
                .h(px(34.0))
                .px_2()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .bg(p.bg_card)
                .border_b_1()
                .border_color(p.border)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_1()
                        .overflow_hidden()
                        .children(app.editor.tabs.iter().enumerate().map(|(i, tab)| {
                            let is_active = Some(i) == active_idx;
                            let (badge, badge_color) = file_type_badge(&tab.path, p);
                            div()
                                .id(SharedString::from(format!("ed-tab-{i}")))
                                .h(px(30.0))
                                .px_2()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap_1p5()
                                .rounded(px(4.0))
                                .border_b_1()
                                .border_color(if is_active { p.accent } else { p.bg_card })
                                .bg(if is_active { p.bg_editor } else { p.bg_card })
                                .hover(move |s| {
                                    s.bg(if is_active { p.bg_editor } else { p.bg_hover })
                                })
                                .text_xs()
                                .cursor_pointer()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.select_editor_tab(i, cx);
                                }))
                                .child(
                                    div()
                                        .px_1()
                                        .rounded(px(3.0))
                                        .bg(p.bg_floating)
                                        .font_family(font::MONO)
                                        .text_size(px(9.5))
                                        .text_color(badge_color)
                                        .child(badge),
                                )
                                .child(
                                    div()
                                        .font_family(font::MONO)
                                        .text_size(px(11.0))
                                        .text_color(if is_active {
                                            p.text_primary
                                        } else {
                                            p.text_secondary
                                        })
                                        .child(tab.display_title()),
                                )
                                .child(if tab.is_dirty {
                                    div()
                                        .w(px(6.0))
                                        .h(px(6.0))
                                        .rounded_full()
                                        .bg(p.warning)
                                        .into_any_element()
                                } else {
                                    div().into_any_element()
                                })
                                .child(
                                    div()
                                        .id(SharedString::from(format!("ed-tab-x-{i}")))
                                        .pl_1()
                                        .text_xs()
                                        .text_color(p.text_muted)
                                        .hover(move |s| s.text_color(p.text_primary))
                                        .cursor_pointer()
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.close_editor_tab(i, cx);
                                        }))
                                        .child("×"),
                                )
                        })),
                )
                .child(
                    div()
                        .flex_none()
                        .flex()
                        .flex_row()
                        .gap_1()
                        .child(ide_btn("ed-open", "Open", p, cx, |this, cx| {
                            this.open_source_file_dialog(cx);
                        }))
                        .child(ide_btn("ed-save", "Save", p, cx, |this, cx| {
                            this.save_active_tab(cx);
                        }))
                        .child(ide_btn("ed-save-as", "Save As", p, cx, |this, cx| {
                            this.save_active_tab_as_dialog(cx);
                        }))
                        .child(ide_btn("ed-undo", "Undo", p, cx, |this, cx| {
                            this.undo_active_tab(cx);
                        }))
                        .child(ide_btn("ed-redo", "Redo", p, cx, |this, cx| {
                            this.redo_active_tab(cx);
                        }))
                        .child(ide_btn("ed-ai", "Explain AI", p, cx, |this, cx| {
                            this.explain_selected_code(cx);
                        }))
                        .child(ide_btn("ed-up", "Up", p, cx, |this, cx| {
                            this.scroll_editor(-15, cx);
                        }))
                        .child(ide_btn("ed-down", "Down", p, cx, |this, cx| {
                            this.scroll_editor(15, cx);
                        }))
                        .children(match active_idx {
                            Some(idx) => vec![
                                ide_btn("ed-close", "Close", p, cx, move |this, cx| {
                                    this.close_editor_tab(idx, cx);
                                })
                                .into_any_element(),
                            ],
                            None => Vec::new(),
                        }),
                ),
        )
        .child(
            div()
                .id("editor-canvas")
                .track_focus(&app.editor_focus_handle)
                .on_key_down(cx.listener(|this, event, _window, cx| {
                    this.handle_editor_key_down(event, cx);
                }))
                .flex_1()
                .bg(p.bg_editor)
                .flex()
                .flex_col()
                .gap_0p5()
                .overflow_hidden()
                .children(match active_tab {
                    None => vec![
                        empty_state_panel(
                            "DF",
                            p.android,
                            "DroidForge Code Editor",
                            "Select a file in the Project Explorer or open a Kotlin, Java, XML, JSON, TOML, or Gradle file to start editing.",
                            crate::components::EmptyStateAction {
                                id: "ed-empty-open",
                                label: "Open Source File",
                                on_action: Box::new(|this, cx| this.open_source_file_dialog(cx)),
                            },
                            p,
                            cx,
                        )
                        .into_any_element(),
                    ],
                    Some(tab) => {
                        let (cur_ln, cur_col) = tab.cursor_line_col();
                        let bracket_hint = tab
                            .matching_bracket_at_cursor()
                            .map(|b| format!("  •  match '{b}'"))
                            .unwrap_or_default();
                        let breadcrumb = div()
                            .px_3()
                            .py_1()
                            .mb_1()
                            .bg(p.bg_sidebar)
                            .border_b_1()
                            .border_color(p.border_subtle)
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .font_family(font::MONO)
                            .text_size(px(11.0))
                            .text_color(p.text_muted)
                            .child(tab.path.display().to_string())
                            .child(format!(
                                "{}  •  Ln {cur_ln}, Col {cur_col}{bracket_hint}{}",
                                tab.language.label(),
                                if tab.is_dirty { "  •  modified" } else { "" }
                            ))
                            .into_any_element();

                        let lines: Vec<_> = tab
                            .content
                            .lines()
                            .enumerate()
                            .skip(scroll_line)
                            .take(VISIBLE_LINES)
                            .map(|(i, line)| {
                                let line_no = i + 1;
                                let is_current = line_no == cur_ln;
                                let tokens = tokenize_line(line, tab.language);
                                div()
                                    .flex()
                                    .flex_row()
                                    .gap_3()
                                    .px_2()
                                    .bg(if is_current { p.bg_hover } else { p.bg_editor })
                                    .border_l_1()
                                    .border_color(if is_current { p.accent } else { p.bg_editor })
                                    .font_family(font::MONO)
                                    .text_size(px(font_size))
                                    .children(show_line_numbers.then(|| {
                                        div()
                                            .w(px(38.0))
                                            .text_color(if is_current {
                                                p.text_primary
                                            } else {
                                                p.text_muted
                                            })
                                            .child(format!("{line_no:>4}"))
                                    }))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_row()
                                            .children(tokens.into_iter().map(|tok| {
                                                let color = match tok.kind {
                                                    SyntaxTokenKind::Plain => p.text_primary,
                                                    SyntaxTokenKind::Keyword => p.syntax_keyword,
                                                    SyntaxTokenKind::StringLit => p.syntax_string,
                                                    SyntaxTokenKind::Comment => p.syntax_comment,
                                                    SyntaxTokenKind::Number => p.syntax_number,
                                                };
                                                div().text_color(color).child(tok.text)
                                            })),
                                    )
                                    .into_any_element()
                            })
                            .collect();

                        std::iter::once(breadcrumb).chain(lines).collect()
                    }
                }),
        )
}
