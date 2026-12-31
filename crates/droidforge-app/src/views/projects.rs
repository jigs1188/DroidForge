//! Projects workspace view showing parsed Gradle SDK metadata, modules, monograms,
//! project creation trigger, and 1-click Open in Editor.

use gpui::{
    Context, FontWeight, InteractiveElement, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, div, px,
};

use crate::components::{ide_accent_btn, ide_btn, project_monogram};
use crate::state::DroidForgeApp;
use crate::theme::{Palette, font, radius};

pub fn render(
    app: &DroidForgeApp,
    p: Palette,
    cx: &mut Context<DroidForgeApp>,
) -> impl IntoElement {
    div()
        .size_full()
        .flex()
        .flex_col()
        .gap_3()
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .font_weight(FontWeight::BOLD)
                                .text_lg()
                                .text_color(p.text_primary)
                                .child("Android Projects"),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(p.text_muted)
                                .child("Registered Android Gradle projects with parsed SDK levels, applicationId, and modules."),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .gap_2()
                        .child(ide_accent_btn(
                            "proj-new-wizard",
                            "+ New Project",
                            p.android,
                            p.bg_app,
                            cx,
                            |this, cx| this.open_new_project_wizard(cx),
                        ))
                        .child(ide_btn(
                            "proj-open-dialog",
                            "Open Folder...",
                            p,
                            cx,
                            |this, cx| this.open_project_dialog(cx),
                        )),
                ),
        )
        .child(
            div()
                .id("projects-scroll")
                .flex_1()
                .min_h_0()
                .p_3()
                .rounded(px(radius::CARD))
                .bg(p.bg_sidebar)
                .border_1()
                .border_color(p.border)
                .flex()
                .flex_col()
                .gap_2()
                .overflow_y_scroll()
                .children(if app.projects.is_empty() {
                    vec![
                        div()
                            .p_4()
                            .text_xs()
                            .text_color(p.text_muted)
                            .child("No Android projects registered yet. Click + New Project to scaffold a Kotlin/Java Gradle app or Open Folder... to inspect an existing workspace.")
                            .into_any_element(),
                    ]
                } else {
                    app.projects
                        .iter()
                        .map(|proj| {
                            let id = proj.id;
                            let is_selected = app.selected_project_id == Some(id);
                            let wrapper_status = if proj.gradle_wrapper_path.is_some() {
                                "Gradle Wrapper"
                            } else {
                                "No gradlew"
                            };
                            let sdk_summary = format!(
                                "compileSdk {} • minSdk {} • targetSdk {}",
                                proj.compile_sdk
                                    .map(|v| v.to_string())
                                    .unwrap_or_else(|| "—".to_string()),
                                proj.min_sdk
                                    .map(|v| v.to_string())
                                    .unwrap_or_else(|| "—".to_string()),
                                proj.target_sdk
                                    .map(|v| v.to_string())
                                    .unwrap_or_else(|| "—".to_string()),
                            );
                            let modules_summary = if proj.modules.is_empty() {
                                "No modules parsed".to_string()
                            } else {
                                proj.modules.join(", ")
                            };

                            div()
                                .p_3()
                                .rounded(px(radius::SM))
                                .bg(if is_selected { p.bg_active } else { p.bg_panel })
                                .border_1()
                                .border_color(if is_selected { p.accent } else { p.border })
                                .flex()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .child(
                                    div()
                                        .id(SharedString::from(format!("sel-proj-{id}")))
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .gap_3()
                                        .cursor_pointer()
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.select_project(id, cx);
                                        }))
                                        .child(project_monogram(&proj.name, 36.0, p))
                                        .child(
                                            div()
                                                .flex()
                                                .flex_col()
                                                .gap_0p5()
                                                .child(
                                                    div()
                                                        .font_weight(FontWeight::SEMIBOLD)
                                                        .text_sm()
                                                        .text_color(p.text_primary)
                                                        .child(proj.name.clone()),
                                                )
                                                .child(
                                                    div()
                                                        .font_family(font::MONO)
                                                        .text_size(px(11.0))
                                                        .text_color(p.text_muted)
                                                        .child(proj.root_path.display().to_string()),
                                                )
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(p.text_secondary)
                                                        .child(format!(
                                                            "{} • {} • {} • {}",
                                                            proj.language.label(),
                                                            wrapper_status,
                                                            proj.application_id
                                                                .as_deref()
                                                                .unwrap_or("No applicationId"),
                                                            modules_summary
                                                        )),
                                                )
                                                .child(
                                                    div()
                                                        .font_family(font::MONO)
                                                        .text_size(px(10.5))
                                                        .text_color(p.text_muted)
                                                        .child(sdk_summary),
                                                ),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .flex_row()
                                        .gap_2()
                                        .child(ide_accent_btn(
                                            SharedString::from(format!("open-ed-{id}")),
                                            "Open in Editor",
                                            p.accent,
                                            p.bg_editor,
                                            cx,
                                            move |this, cx| {
                                                this.open_project_in_editor(id, cx);
                                            },
                                        ))
                                        .child(
                                            div()
                                                .id(SharedString::from(format!("refresh-proj-{id}")))
                                                .px_2()
                                                .py_1()
                                                .rounded(px(radius::SM))
                                                .bg(p.bg_card)
                                                .border_1()
                                                .border_color(p.border)
                                                .text_xs()
                                                .cursor_pointer()
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.refresh_project(id, cx);
                                                }))
                                                .child("Re-scan"),
                                        )
                                        .child(
                                            div()
                                                .id(SharedString::from(format!("remove-proj-{id}")))
                                                .px_2()
                                                .py_1()
                                                .rounded(px(radius::SM))
                                                .bg(p.bg_card)
                                                .border_1()
                                                .border_color(p.border)
                                                .text_xs()
                                                .text_color(p.danger)
                                                .cursor_pointer()
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.remove_project(id, cx);
                                                }))
                                                .child("Remove"),
                                        ),
                                )
                                .into_any_element()
                        })
                        .collect()
                }),
        )
}
