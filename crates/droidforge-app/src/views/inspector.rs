//! Central Code Editor view (Android Studio Islands style).
//!
//! Full-bleed JetBrains Mono code surface on `p.bg_editor` with file-type tab badges,
//! per-tab close button, active tab accent bar, dedicated syntax & LSP semantic colors,
//! current-line highlight, Kotlin LSP completion/hover/signature/references, Gradle Sync,
//! and a purposeful empty state when no file is open.

use droidforge_domain::{
    GradleSyncPhase, LspDiagnosticSeverity, LspSemanticToken, LspServerStatus,
};
use gpui::{
    Context, InteractiveElement, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, div, px,
};

use crate::components::{
    empty_state_panel, file_type_badge, ide_accent_btn, ide_btn, studio_input_box,
};
use crate::editor::{EditorLanguage, SyntaxTokenKind, tokenize_line};
use crate::state::{DroidForgeApp, FormField};
use crate::theme::{Palette, font};

const VISIBLE_LINES: usize = 52;

pub fn render(
    app: &DroidForgeApp,
    p: Palette,
    cx: &mut Context<DroidForgeApp>,
) -> impl IntoElement {
    let active_idx = app.editor.active_index;
    let active_tab = app.editor.active_tab();
    let is_dirty = active_tab.is_some_and(|t| t.is_dirty);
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
            // Row 1: VS Code-style scrollable tab bar + essential file controls
            div()
                .h(px(36.0))
                .px_2()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap_2()
                .bg(p.bg_card)
                .border_b_1()
                .border_color(p.border)
                .child(
                    div()
                        .id("ed-tabs-scroll")
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_1()
                        .overflow_x_scroll()
                        .children(app.editor.tabs.iter().enumerate().map(|(i, tab)| {
                            let is_active = Some(i) == active_idx;
                            let (badge, badge_color) = file_type_badge(&tab.path, p);
                            div()
                                .id(SharedString::from(format!("ed-tab-{i}")))
                                .h(px(30.0))
                                .px_2p5()
                                .flex_none()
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
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.active_form_field = None;
                                    this.select_editor_tab(i, cx);
                                    window.focus(&this.editor_focus_handle, cx);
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
                                        .text_size(px(11.5))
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
                        .child(if is_dirty {
                            ide_accent_btn("ed-save", "Save *", p.accent, p.bg_app, cx, |this, cx| {
                                this.save_active_tab(cx);
                            })
                            .into_any_element()
                        } else {
                            ide_btn("ed-save", "Save", p, cx, |this, cx| {
                                this.save_active_tab(cx);
                            })
                            .into_any_element()
                        })
                        .child(ide_btn("ed-find", "Find", p, cx, |this, cx| {
                            this.toggle_editor_find(cx);
                        }))
                        .child(ide_btn("ed-undo", "Undo", p, cx, |this, cx| {
                            this.undo_active_tab(cx);
                        }))
                        .child(ide_btn("ed-redo", "Redo", p, cx, |this, cx| {
                            this.redo_active_tab(cx);
                        }))
                        .child(ide_btn("ed-open", "Open", p, cx, |this, cx| {
                            this.open_source_file_dialog(cx);
                        })),
                ),
        )
        .child(
            // Row 2: Wrap-safe Kotlin LSP, Gradle & AI IntelliSense bar
            if active_tab.is_some() {
                div()
                    .w_full()
                    .min_w_0()
                    .px_2()
                    .py_1()
                    .bg(p.bg_sidebar)
                    .border_b_1()
                    .border_color(p.border_subtle)
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap_1p5()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .items_center()
                            .gap_1()
                            .child(ide_btn("ed-complete", "Complete", p, cx, |this, cx| {
                                this.request_lsp_completion(cx);
                            }))
                            .child(ide_btn("ed-hover", "Hover", p, cx, |this, cx| {
                                this.request_lsp_hover(cx);
                            }))
                            .child(ide_btn("ed-def", "Def", p, cx, |this, cx| {
                                this.request_lsp_definition(cx);
                            }))
                            .child(ide_btn("ed-refs", "Refs", p, cx, |this, cx| {
                                this.request_lsp_references(cx);
                            }))
                            .child(ide_btn("ed-imp", "Imports", p, cx, |this, cx| {
                                this.request_lsp_organize_imports(cx);
                            }))
                            .child(ide_btn("ed-ai", "Explain AI", p, cx, |this, cx| {
                                this.explain_selected_code(cx);
                            }))
                            .child(ide_btn(
                                "ed-sync",
                                if app.gradle_sync_status.phase.is_busy() {
                                    "Cancel Sync"
                                } else if app.gradle_sync_status.phase == GradleSyncPhase::Succeeded
                                    && app.gradle_sync_stale
                                {
                                    "Sync Gradle *"
                                } else {
                                    "Sync Gradle"
                                },
                                p,
                                cx,
                                |this, cx| {
                                    if this.gradle_sync_status.phase.is_busy() {
                                        this.cancel_gradle_sync(cx);
                                    } else {
                                        this.sync_gradle_project(cx);
                                    }
                                },
                            )),
                    )
                    .child(
                        div()
                            .font_family(font::MONO)
                            .text_size(px(10.5))
                            .text_color(match app.gradle_sync_status.phase {
                                GradleSyncPhase::Succeeded => p.android,
                                GradleSyncPhase::Failed => p.danger,
                                GradleSyncPhase::Idle | GradleSyncPhase::Cancelled => p.text_muted,
                                _ => p.warning,
                            })
                            .child(format!("Gradle: {}", app.gradle_sync_status.phase.label())),
                    )
                    .into_any_element()
            } else {
                div().into_any_element()
            },
        )
        .child(
            if app.editor_find_open && active_tab.is_some() {
                div()
                    .w_full()
                    .px_3()
                    .py_1p5()
                    .bg(p.bg_card)
                    .border_b_1()
                    .border_color(p.accent)
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(div().flex_1().min_w_0().child(studio_input_box(
                        "ed-find-input",
                        &app.editor_find_query,
                        "Find in current file (Enter for next)...",
                        app.active_form_field == Some(FormField::EditorFind),
                        p,
                        cx,
                        FormField::EditorFind,
                    )))
                    .child(ide_btn("ed-find-prev", "Prev", p, cx, |this, cx| {
                        this.find_in_editor_next(true, cx);
                    }))
                    .child(ide_btn("ed-find-next", "Next", p, cx, |this, cx| {
                        this.find_in_editor_next(false, cx);
                    }))
                    .child(ide_btn("ed-find-x", "Close", p, cx, |this, cx| {
                        this.toggle_editor_find(cx);
                    }))
                    .into_any_element()
            } else {
                div().into_any_element()
            },
        )
        .child(
            div()
                .id("editor-canvas")
                .track_focus(&app.editor_focus_handle)
                .on_key_down(cx.listener(|this, event, _window, cx| {
                    this.handle_editor_key_down(event, cx);
                }))
                .on_scroll(cx.listener(|this, event, _window, cx| {
                    this.handle_editor_scroll(event, cx);
                }))
                .on_click(cx.listener(|this, _, window, cx| {
                    this.active_form_field = None;
                    window.focus(&this.editor_focus_handle, cx);
                    cx.notify();
                }))
                .flex_1()
                .min_w_0()
                .min_h_0()
                .bg(p.bg_editor)
                .flex()
                .flex_row()
                .overflow_hidden()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .min_h_0()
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
                                    "Select a file in the Project Explorer or open a Kotlin, Java, JS/JSX, XML, JSON, TOML, or Gradle file to start editing.",
                                    crate::components::EmptyStateAction {
                                        id: "ed-empty-open",
                                        label: "Open Source File",
                                        on_action: Box::new(|this, cx| {
                                            this.open_source_file_dialog(cx)
                                        }),
                                    },
                                    p,
                                    cx,
                                )
                                .into_any_element(),
                            ],
                            Some(tab) => {
                                let (cur_ln, cur_col) = tab.cursor_line_col();
                                let file_diags = app
                                    .lsp_diagnostics
                                    .get(&tab.path)
                                    .map(Vec::as_slice)
                                    .unwrap_or(&[]);
                                let file_sem_tokens = app
                                    .lsp_semantic_tokens
                                    .get(&tab.path)
                                    .map(Vec::as_slice)
                                    .unwrap_or(&[]);
                                let (lsp_badge_text, lsp_badge_color) =
                                    if tab.language == EditorLanguage::Kotlin {
                                        let color = match &app.lsp_status {
                                            LspServerStatus::Ready { .. } => p.android,
                                            LspServerStatus::Starting
                                            | LspServerStatus::Indexing { .. } => p.warning,
                                            LspServerStatus::Error { .. } => p.danger,
                                            LspServerStatus::Stopped => p.text_muted,
                                        };
                                        (app.lsp_status.short_label(), color)
                                    } else {
                                        ("Syntax: Built-in".to_string(), p.text_muted)
                                    };
                                let bracket_hint = tab
                                    .matching_bracket_at_cursor()
                                    .map(|b| format!("  •  match '{b}'"))
                                    .unwrap_or_default();
                                let total_lines = tab.line_count().max(1);
                                let breadcrumb = div()
                                    .px_3()
                                    .py_1()
                                    .mb_1()
                                    .bg(p.bg_sidebar)
                                    .border_b_1()
                                    .border_color(p.border_subtle)
                                    .flex()
                                    .flex_row()
                                    .flex_wrap()
                                    .items_center()
                                    .justify_between()
                                    .gap_2()
                                    .font_family(font::MONO)
                                    .text_size(px(11.0))
                                    .text_color(p.text_muted)
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .whitespace_nowrap()
                                            .text_ellipsis()
                                            .child(tab.path.display().to_string()),
                                    )
                                    .child(
                                        div()
                                            .flex_none()
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .gap_3()
                                            .child(
                                                div()
                                                    .text_color(lsp_badge_color)
                                                    .child(lsp_badge_text),
                                            )
                                            .child(format!(
                                                "{}  •  Ln {cur_ln}/{total_lines}, Col {cur_col}{bracket_hint}{}",
                                                tab.language.label(),
                                                if tab.is_dirty { "  •  Ctrl+S to save" } else { "" }
                                            )),
                                    )
                                    .into_any_element();

                                let cur_line_diag = file_diags
                                    .iter()
                                    .find(|d| d.range.start.line as usize + 1 == cur_ln);

                                let lines: Vec<_> = tab
                                    .content
                                    .lines()
                                    .enumerate()
                                    .skip(scroll_line)
                                    .take(VISIBLE_LINES)
                                    .map(|(i, line)| {
                                        let line_no = i + 1;
                                        let is_current = line_no == cur_ln;
                                        let line_diag = file_diags
                                            .iter()
                                            .find(|d| d.range.start.line as usize == i);
                                        let diag_color = line_diag.map(|d| match d.severity {
                                            LspDiagnosticSeverity::Error => p.danger,
                                            LspDiagnosticSeverity::Warning => p.warning,
                                            LspDiagnosticSeverity::Information => p.accent,
                                            LspDiagnosticSeverity::Hint => p.text_muted,
                                        });
                                        let line_sem: Vec<&LspSemanticToken> = file_sem_tokens
                                            .iter()
                                            .filter(|t| t.line as usize == i)
                                            .collect();
                                        let span_elements = if is_current {
                                            render_line_with_caret(
                                                line,
                                                cur_col.saturating_sub(1),
                                                &line_sem,
                                                tab.language,
                                                p,
                                            )
                                        } else {
                                            render_line_spans(line, &line_sem, tab.language, p)
                                        };
                                        let line_char_len = line.chars().count();

                                        div()
                                            .id(SharedString::from(format!("ed-line-{i}")))
                                            .flex()
                                            .flex_row()
                                            .gap_3()
                                            .px_2()
                                            .bg(if is_current { p.bg_hover } else { p.bg_editor })
                                            .border_l_1()
                                            .border_color(diag_color.unwrap_or(if is_current {
                                                p.accent
                                            } else {
                                                p.bg_editor
                                            }))
                                            .font_family(font::MONO)
                                            .text_size(px(font_size))
                                            .cursor_text()
                                            .on_click(cx.listener(move |this, _, window, cx| {
                                                this.click_editor_line(
                                                    i,
                                                    line_char_len,
                                                    window,
                                                    cx,
                                                );
                                            }))
                                            .children(show_line_numbers.then(|| {
                                                div()
                                                    .w(px(38.0))
                                                    .flex_none()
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
                                                    .whitespace_nowrap()
                                                    .children(span_elements),
                                            )
                                            .into_any_element()
                                    })
                                    .collect();

                                let mut elements = Vec::with_capacity(lines.len() + 7);
                                elements.push(breadcrumb);
                        if let Some(d) = cur_line_diag {
                            let c = match d.severity {
                                LspDiagnosticSeverity::Error => p.danger,
                                LspDiagnosticSeverity::Warning => p.warning,
                                LspDiagnosticSeverity::Information => p.accent,
                                LspDiagnosticSeverity::Hint => p.text_muted,
                            };
                            elements.push(
                                div()
                                    .px_3()
                                    .py_1()
                                    .bg(p.bg_floating)
                                    .border_b_1()
                                    .border_color(c)
                                    .font_family(font::MONO)
                                    .text_size(px(11.0))
                                    .text_color(c)
                                    .child(format!("Line {cur_ln}: {}", d.message))
                                    .into_any_element(),
                            );
                        }
                        if let Some(sig) = &app.lsp_signature_help
                            && let Some(active_sig) = sig.signatures.get(sig.active_signature)
                        {
                            elements.push(
                                div()
                                    .px_3()
                                    .py_1()
                                    .bg(p.bg_floating)
                                    .border_b_1()
                                    .border_color(p.accent)
                                    .font_family(font::MONO)
                                    .text_size(px(11.0))
                                    .text_color(p.cyan)
                                    .child(active_sig.label.clone())
                                    .into_any_element(),
                            );
                        }
                        if let Some(hover) = &app.lsp_hover {
                            elements.push(
                                div()
                                    .px_3()
                                    .py_1p5()
                                    .bg(p.bg_card)
                                    .border_b_1()
                                    .border_color(p.border)
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .justify_between()
                                    .gap_2()
                                    .child(
                                        div()
                                            .font_family(font::MONO)
                                            .text_size(px(11.0))
                                            .text_color(p.text_primary)
                                            .child(
                                                hover
                                                    .contents
                                                    .lines()
                                                    .take(3)
                                                    .collect::<Vec<_>>()
                                                    .join(" • "),
                                            ),
                                    )
                                    .child(ide_btn("ed-hover-x", "Dismiss", p, cx, |this, cx| {
                                        this.dismiss_completion(cx);
                                    }))
                                    .into_any_element(),
                            );
                        }
                        elements.extend(lines);
                        if app.lsp_completion_open && !app.lsp_completions.is_empty() {
                            let popup = div()
                                .mx_3()
                                .my_1()
                                .p_1p5()
                                .rounded(px(6.0))
                                .bg(p.bg_floating)
                                .border_1()
                                .border_color(p.accent)
                                .flex()
                                .flex_col()
                                .gap_0p5()
                                .child(
                                    div()
                                        .px_2()
                                        .pb_1()
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .justify_between()
                                        .text_size(px(10.0))
                                        .text_color(p.text_muted)
                                        .child("Kotlin Completion (Up/Down, Enter/Tab to insert, Esc to close)")
                                        .child(ide_btn("ed-comp-x", "×", p, cx, |this, cx| {
                                            this.dismiss_completion(cx);
                                        })),
                                )
                                .children(app.lsp_completions.iter().take(10).enumerate().map(
                                    |(ci, item)| {
                                        let selected = ci == app.lsp_completion_selected;
                                        div()
                                            .id(SharedString::from(format!("ed-comp-{ci}")))
                                            .px_2()
                                            .py_1()
                                            .rounded(px(4.0))
                                            .bg(if selected {
                                                p.bg_active
                                            } else {
                                                p.bg_floating
                                            })
                                            .hover(move |s| s.bg(p.bg_hover))
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .justify_between()
                                            .gap_2()
                                            .cursor_pointer()
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.accept_completion_at(ci, cx);
                                            }))
                                            .child(
                                                div()
                                                    .flex()
                                                    .flex_row()
                                                    .items_center()
                                                    .gap_2()
                                                    .font_family(font::MONO)
                                                    .text_size(px(11.0))
                                                    .child(
                                                        div()
                                                            .text_size(px(9.5))
                                                            .text_color(p.cyan)
                                                            .child(item.kind_label.clone()),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_color(p.text_primary)
                                                            .child(item.label.clone()),
                                                    ),
                                            )
                                            .child(
                                                div()
                                                    .font_family(font::MONO)
                                                    .text_size(px(10.0))
                                                    .text_color(p.text_muted)
                                                    .child(item.detail.clone().unwrap_or_default()),
                                            )
                                    },
                                ))
                                .into_any_element();
                            elements.push(popup);
                        }
                        if !app.lsp_references.is_empty() {
                            let refs_panel = div()
                                .mx_3()
                                .my_1()
                                .p_2()
                                .rounded(px(6.0))
                                .bg(p.bg_card)
                                .border_1()
                                .border_color(p.border)
                                .flex()
                                .flex_col()
                                .gap_1()
                                .child(
                                    div()
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .justify_between()
                                        .text_xs()
                                        .text_color(p.text_secondary)
                                        .child(format!(
                                            "Kotlin References ({})",
                                            app.lsp_references.len()
                                        ))
                                        .child(ide_btn("ed-refs-x", "Close", p, cx, |this, cx| {
                                            this.dismiss_lsp_references(cx);
                                        })),
                                )
                                .children(app.lsp_references.iter().take(12).enumerate().map(
                                    |(ri, loc)| {
                                        let loc_clone = loc.clone();
                                        let file_label = loc
                                            .path
                                            .file_name()
                                            .map(|n| n.to_string_lossy().to_string())
                                            .unwrap_or_else(|| loc.path.display().to_string());
                                        div()
                                            .id(SharedString::from(format!("ed-ref-{ri}")))
                                            .px_2()
                                            .py_0p5()
                                            .rounded(px(4.0))
                                            .bg(p.bg_floating)
                                            .hover(move |s| s.bg(p.bg_hover))
                                            .flex()
                                            .flex_row()
                                            .justify_between()
                                            .font_family(font::MONO)
                                            .text_size(px(11.0))
                                            .cursor_pointer()
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.open_lsp_location(loc_clone.clone(), cx);
                                            }))
                                            .child(div().text_color(p.accent).child(file_label))
                                            .child(div().text_color(p.text_muted).child(format!(
                                                "Ln {}, Col {}",
                                                loc.range.start.line + 1,
                                                loc.range.start.character + 1
                                            )))
                                    },
                                ))
                                .into_any_element();
                            elements.push(refs_panel);
                        }
                        elements
                    }
                }),
                )
                .child({
                    let total_lines = active_tab.map(|t| t.line_count()).unwrap_or(0);
                    let max_scroll = DroidForgeApp::max_editor_scroll(total_lines);
                    if max_scroll > 0 {
                        let thumb_pct =
                            (scroll_line as f32 / (max_scroll.max(1) as f32)).clamp(0.0, 1.0);
                        let top_spacer = (thumb_pct * 220.0).round();
                        div()
                            .w(px(8.0))
                            .flex_none()
                            .h_full()
                            .bg(p.bg_sidebar)
                            .border_l_1()
                            .border_color(p.border_subtle)
                            .flex()
                            .flex_col()
                            .child(div().h(px(top_spacer)))
                            .child(
                                div()
                                    .w(px(6.0))
                                    .h(px(44.0))
                                    .mx_auto()
                                    .rounded(px(3.0))
                                    .bg(p.border),
                            )
                            .into_any_element()
                    } else {
                        div().into_any_element()
                    }
                }),
        )
}

fn render_line_with_caret(
    line: &str,
    cursor_char_col: usize,
    sem_tokens: &[&LspSemanticToken],
    lang: EditorLanguage,
    p: Palette,
) -> Vec<gpui::AnyElement> {
    let split_byte = line
        .char_indices()
        .nth(cursor_char_col)
        .map(|(b, _)| b)
        .unwrap_or(line.len());
    let before = &line[..split_byte];
    let after = &line[split_byte..];
    let mut out = Vec::new();
    if !before.is_empty() {
        out.extend(render_line_spans(before, sem_tokens, lang, p));
    }
    out.push(div().w(px(2.0)).h(px(16.0)).bg(p.accent).into_any_element());
    if !after.is_empty() {
        out.extend(render_line_spans(after, &[], lang, p));
    }
    out
}

fn render_line_spans(
    line: &str,
    sem_tokens: &[&LspSemanticToken],
    lang: EditorLanguage,
    p: Palette,
) -> Vec<gpui::AnyElement> {
    if sem_tokens.is_empty() || line.is_empty() {
        return tokenize_line(line, lang)
            .into_iter()
            .map(|tok| {
                let color = match tok.kind {
                    SyntaxTokenKind::Plain => p.text_primary,
                    SyntaxTokenKind::Keyword => p.syntax_keyword,
                    SyntaxTokenKind::StringLit => p.syntax_string,
                    SyntaxTokenKind::Comment => p.syntax_comment,
                    SyntaxTokenKind::Number => p.syntax_number,
                };
                div().text_color(color).child(tok.text).into_any_element()
            })
            .collect();
    }

    let mut out = Vec::new();
    let mut cursor_byte = 0usize;
    let mut sorted = sem_tokens.to_vec();
    sorted.sort_by_key(|t| t.start_char);

    for tok in sorted {
        let start_b = utf16_col_to_byte(line, tok.start_char);
        let end_b = utf16_col_to_byte(line, tok.start_char.saturating_add(tok.length));
        if start_b < cursor_byte || end_b <= start_b || end_b > line.len() {
            continue;
        }
        if start_b > cursor_byte {
            out.push(
                div()
                    .text_color(p.text_primary)
                    .child(line[cursor_byte..start_b].to_string())
                    .into_any_element(),
            );
        }
        let sem_color = match tok.token_type {
            // 0=namespace, 1=type, 2=class, 3=enum, 4=interface, 5=struct, 6=typeParameter
            0..=6 => p.cyan,
            // 7=parameter, 8=variable, 9=property, 10=enumMember, 11=event
            7..=11 => p.purple,
            // 12=function, 13=method, 14=macro
            12..=14 => p.accent,
            // 15=keyword, 16=modifier
            15..=16 => p.syntax_keyword,
            // 17=comment
            17 => p.syntax_comment,
            // 18=string, 20=regexp
            18 | 20 => p.syntax_string,
            // 19=number
            19 => p.syntax_number,
            _ => p.text_primary,
        };
        out.push(
            div()
                .text_color(sem_color)
                .child(line[start_b..end_b].to_string())
                .into_any_element(),
        );
        cursor_byte = end_b;
    }

    if cursor_byte < line.len() {
        out.push(
            div()
                .text_color(p.text_primary)
                .child(line[cursor_byte..].to_string())
                .into_any_element(),
        );
    }
    out
}

fn utf16_col_to_byte(line: &str, target_utf16: u32) -> usize {
    let mut cur = 0u32;
    for (idx, ch) in line.char_indices() {
        if cur >= target_utf16 {
            return idx;
        }
        cur += ch.len_utf16() as u32;
    }
    line.len()
}
