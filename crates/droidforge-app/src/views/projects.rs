//! Projects workspace view showing parsed Gradle SDK metadata, modules, and project selection.

use gpui::{
    Context, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement, Styled,
    div,
};

use crate::state::DroidForgeApp;
use crate::theme::Palette;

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
                        .child(div().text_lg().child("Projects"))
                        .child(
                            div()
                                .text_xs()
                                .text_color(p.text_muted)
                                .child("Registered Android Gradle projects with parsed SDK levels and modules."),
                        ),
                )
                .child(
                    div()
                        .id("proj-open-dialog")
                        .px_3()
                        .py_1p5()
                        .rounded_sm()
                        .bg(p.accent)
                        .text_xs()
                        .text_color(p.bg_panel)
                        .cursor_pointer()
                        .on_click(cx.listener(|this, _, _, cx| this.open_project_dialog(cx)))
                        .child("Open Project Folder..."),
                ),
        )
        .child(
            div()
                .flex_1()
                .p_3()
                .rounded_md()
                .bg(p.bg_card)
                .border_1()
                .border_color(p.border)
                .flex()
                .flex_col()
                .gap_2()
                .children(if app.projects.is_empty() {
                    vec![
                        div()
                            .p_4()
                            .text_xs()
                            .text_color(p.text_muted)
                            .child("No Android projects registered yet. Use `AppCommand::RegisterProject { path }` or `AppCommand::CreateProject(...)` to inspect or scaffold a Gradle project.")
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
                                .rounded_sm()
                                .bg(if is_selected { p.bg_active } else { p.bg_panel })
                                .border_1()
                                .border_color(if is_selected { p.accent } else { p.border })
                                .flex()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .child(
                                    div()
                                        .id(gpui::SharedString::from(format!("sel-proj-{id}")))
                                        .flex()
                                        .flex_col()
                                        .gap_0p5()
                                        .cursor_pointer()
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.select_project(id, cx);
                                        }))
                                        .child(div().text_sm().child(proj.name.clone()))
                                        .child(
                                            div()
                                                .text_xs()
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
                                                .text_xs()
                                                .text_color(p.text_muted)
                                                .child(sdk_summary),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .flex_row()
                                        .gap_2()
                                        .child(
                                            div()
                                                .id(gpui::SharedString::from(format!("refresh-proj-{id}")))
                                                .px_2()
                                                .py_1()
                                                .rounded_sm()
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
                                                .id(gpui::SharedString::from(format!("remove-proj-{id}")))
                                                .px_2()
                                                .py_1()
                                                .rounded_sm()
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
