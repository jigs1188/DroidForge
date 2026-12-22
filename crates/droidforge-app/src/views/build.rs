//! Build Manager & APK Deployment view.

use droidforge_domain::{BuildStatus, BuildTarget, DiagnosticSeverity};
use gpui::{
    Context, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement, Styled,
    div,
};

use crate::state::DroidForgeApp;
use crate::theme::Palette;

pub fn render(app: &DroidForgeApp, p: Palette, cx: &mut Context<DroidForgeApp>) -> impl IntoElement {
    let active_proj = app.active_project();
    let active_name = active_proj
        .map(|pr| pr.name.clone())
        .unwrap_or_else(|| "None selected".to_string());
    let target_serial = app
        .selected_device_serial
        .clone()
        .or_else(|| app.devices.first().map(|d| d.serial.clone()))
        .unwrap_or_else(|| "None".to_string());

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
                        .child(div().text_lg().child("Build Manager"))
                        .child(
                            div()
                                .text_xs()
                                .text_color(p.text_muted)
                                .child(format!(
                                    "Project: {active_name} • Target Device: {target_serial}"
                                )),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .gap_2()
                        .child(action_btn("bld-clean", "Clean", p, cx, |a, cx| {
                            a.clean_project(cx)
                        }))
                        .child(action_btn("bld-test", "Run Tests", p, cx, |a, cx| {
                            a.run_unit_tests(cx)
                        }))
                        .child(if app.is_building {
                            div()
                                .id("bld-cancel")
                                .px_3()
                                .py_1p5()
                                .rounded_sm()
                                .bg(p.danger)
                                .text_xs()
                                .text_color(p.bg_panel)
                                .cursor_pointer()
                                .on_click(cx.listener(|this, _, _, cx| this.cancel_build(cx)))
                                .child("Cancel Build")
                                .into_any_element()
                        } else {
                            div()
                                .flex()
                                .flex_row()
                                .gap_2()
                                .child(
                                    div()
                                        .id("bld-run")
                                        .px_3()
                                        .py_1p5()
                                        .rounded_sm()
                                        .bg(p.bg_card)
                                        .border_1()
                                        .border_color(p.accent)
                                        .text_xs()
                                        .text_color(p.accent)
                                        .cursor_pointer()
                                        .on_click(cx.listener(|this, _, _, cx| this.start_build(cx)))
                                        .child("Build"),
                                )
                                .child(
                                    div()
                                        .id("bld-deploy")
                                        .px_3()
                                        .py_1p5()
                                        .rounded_sm()
                                        .bg(p.accent)
                                        .text_xs()
                                        .text_color(p.bg_panel)
                                        .cursor_pointer()
                                        .on_click(
                                            cx.listener(|this, _, _, cx| this.build_and_deploy(cx)),
                                        )
                                        .child("Build & Deploy"),
                                )
                                .into_any_element()
                        }),
                ),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .gap_2()
                .children(
                    [
                        BuildTarget::DebugApk,
                        BuildTarget::ReleaseApk,
                        BuildTarget::ReleaseAab,
                    ]
                    .into_iter()
                    .map(|target| {
                        let active = app.selected_build_target == target;
                        let bid = format!("target-{}", target.gradle_task());
                        div()
                            .id(gpui::SharedString::from(bid))
                            .px_3()
                            .py_1()
                            .rounded_sm()
                            .bg(if active { p.bg_active } else { p.bg_card })
                            .border_1()
                            .border_color(if active { p.accent } else { p.border })
                            .text_xs()
                            .text_color(if active { p.text_primary } else { p.text_secondary })
                            .cursor_pointer()
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.set_build_target(target, cx);
                            }))
                            .child(target.label())
                    }),
                ),
        )
        .child(
            div()
                .flex_1()
                .flex()
                .flex_row()
                .gap_3()
                .overflow_hidden()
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
                        .overflow_hidden()
                        .child(
                            div()
                                .text_sm()
                                .child(format!("Diagnostics ({})", app.build_diagnostics.len())),
                        )
                        .children(if app.build_diagnostics.is_empty() {
                            vec![
                                div()
                                    .text_xs()
                                    .text_color(p.text_muted)
                                    .child("No compiler errors or warnings parsed yet.")
                                    .into_any_element(),
                            ]
                        } else {
                            app.build_diagnostics
                                .iter()
                                .take(20)
                                .map(|d| {
                                    let c = match d.severity {
                                        DiagnosticSeverity::Error => p.danger,
                                        DiagnosticSeverity::Warning => p.warning,
                                    };
                                    div()
                                        .text_xs()
                                        .text_color(c)
                                        .child(format!(
                                            "{}{} {}",
                                            d.file.as_deref().unwrap_or(""),
                                            d.line.map(|l| format!(":{l}")).unwrap_or_default(),
                                            d.message
                                        ))
                                        .into_any_element()
                                })
                                .collect()
                        }),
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
                        .overflow_hidden()
                        .child(div().text_sm().child("Build History"))
                        .children(if app.recent_builds.is_empty() {
                            vec![
                                div()
                                    .text_xs()
                                    .text_color(p.text_muted)
                                    .child("No builds recorded yet.")
                                    .into_any_element(),
                            ]
                        } else {
                            app.recent_builds
                                .iter()
                                .take(10)
                                .map(|b| {
                                    let status_color = match b.status {
                                        BuildStatus::Succeeded => p.success,
                                        BuildStatus::Failed => p.danger,
                                        BuildStatus::Cancelled => p.warning,
                                        _ => p.text_secondary,
                                    };
                                    div()
                                        .p_2()
                                        .rounded_sm()
                                        .bg(p.bg_panel)
                                        .border_1()
                                        .border_color(p.border)
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .justify_between()
                                        .text_xs()
                                        .child(format!("{} • {}", b.project_name, b.target.label()))
                                        .child(
                                            div()
                                                .text_color(status_color)
                                                .child(b.status.label()),
                                        )
                                        .into_any_element()
                                })
                                .collect()
                        }),
                ),
        )
}

fn action_btn(
    id: &'static str,
    label: &'static str,
    p: Palette,
    cx: &mut Context<DroidForgeApp>,
    on_click: impl Fn(&mut DroidForgeApp, &mut Context<DroidForgeApp>) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .px_3()
        .py_1p5()
        .rounded_sm()
        .bg(p.bg_card)
        .border_1()
        .border_color(p.border)
        .text_xs()
        .text_color(p.text_primary)
        .cursor_pointer()
        .on_click(cx.listener(move |this, _, _, cx| on_click(this, cx)))
        .child(label)
}
