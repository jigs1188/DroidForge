//! Build Manager & APK Deployment view.

use droidforge_domain::{BuildStatus, BuildTarget, DiagnosticSeverity, GradleDaemonStopPhase};
use gpui::{
    Context, FontWeight, InteractiveElement, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, div, px,
};

use crate::components::{ide_accent_icon_btn, ide_btn, ide_btn_state, ide_icon_btn};
use crate::icons;
use crate::state::DroidForgeApp;
use crate::theme::{Palette, font, radius};

pub fn render(
    app: &DroidForgeApp,
    p: Palette,
    cx: &mut Context<DroidForgeApp>,
) -> impl IntoElement {
    let active_proj = app.active_project();
    let active_name = active_proj
        .map(|pr| pr.name.clone())
        .unwrap_or_else(|| "None selected".to_string());
    let target_serial = app
        .selected_device_serial
        .clone()
        .or_else(|| app.devices.first().map(|d| d.serial.clone()))
        .unwrap_or_else(|| "None".to_string());
    let has_wrapper = app.has_valid_active_gradle_wrapper();
    let can_stop_daemons =
        !app.is_building && !app.gradle_daemon_status.phase.is_stopping() && has_wrapper;
    let daemon_color = match app.gradle_daemon_status.phase {
        GradleDaemonStopPhase::Ready => p.text_muted,
        GradleDaemonStopPhase::Stopping => p.warning,
        GradleDaemonStopPhase::Succeeded => p.android,
        GradleDaemonStopPhase::Failed => p.danger,
    };

    div()
        .size_full()
        .min_w_0()
        .min_h_0()
        .flex()
        .flex_col()
        .gap_3()
        .child(
            div()
                .w_full()
                .flex()
                .flex_row()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap_3()
                .child(
                    div()
                        .min_w(px(220.0))
                        .flex_1()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_2p5()
                        .child(
                            div()
                                .w(px(32.0))
                                .h(px(32.0))
                                .flex_none()
                                .rounded(px(radius::MD))
                                .bg(p.bg_floating)
                                .border_1()
                                .border_color(p.border)
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(icons::icon(icons::HAMMER, 16.0, p.warning)),
                        )
                        .child(
                            div()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .gap_0p5()
                                .child(
                                    div()
                                        .font_weight(FontWeight::BOLD)
                                        .text_base()
                                        .text_color(p.text_primary)
                                        .child("Build Manager"),
                                )
                                .child(
                                    div()
                                        .font_family(font::MONO)
                                        .text_size(px(11.0))
                                        .text_color(p.text_muted)
                                        .child(format!(
                                            "Project: {active_name} • Target Device: {target_serial}"
                                        )),
                                ),
                        ),
                )
                .child(
                    div()
                        .flex_none()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .gap_1p5()
                        .child(ide_btn("bld-clean", "Clean", p, cx, |a, cx| {
                            a.clean_project(cx)
                        }))
                        .child(ide_btn("bld-test", "Run Tests", p, cx, |a, cx| {
                            a.run_unit_tests(cx)
                        }))
                        .child(ide_btn_state(
                            "bld-stop-daemons",
                            if app.gradle_daemon_status.phase.is_stopping() {
                                "Stopping Daemons..."
                            } else {
                                "Stop Daemons"
                            },
                            can_stop_daemons,
                            p,
                            cx,
                            |a, cx| a.stop_gradle_daemons(cx),
                        ))
                        .child(if app.is_building {
                            crate::components::ide_accent_btn(
                                "bld-cancel",
                                "Cancel Build",
                                p.danger,
                                p.bg_app,
                                cx,
                                |this, cx| this.cancel_build(cx),
                            )
                            .into_any_element()
                        } else {
                            div()
                                .flex()
                                .flex_row()
                                .gap_1p5()
                                .child(ide_icon_btn(
                                    "bld-run",
                                    icons::HAMMER,
                                    p.warning,
                                    "Build",
                                    p,
                                    cx,
                                    |this, cx| this.start_build(cx),
                                ))
                                .child(ide_accent_icon_btn(
                                    "bld-deploy",
                                    icons::PLAY,
                                    "Build & Deploy",
                                    p.android,
                                    p.bg_app,
                                    cx,
                                    |this, cx| this.build_and_deploy(cx),
                                ))
                                .into_any_element()
                        }),
                ),
        )
        .child(
            div().flex().flex_row().gap_1p5().children(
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
                        .id(SharedString::from(bid))
                        .px_3()
                        .py_1()
                        .rounded(px(radius::SM))
                        .bg(if active { p.bg_active } else { p.bg_panel })
                        .border_1()
                        .border_color(if active { p.accent } else { p.border })
                        .font_family(font::MONO)
                        .text_size(px(11.0))
                        .text_color(if active {
                            p.text_primary
                        } else {
                            p.text_secondary
                        })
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
                .w_full()
                .px_3()
                .py_1p5()
                .rounded(px(radius::SM))
                .bg(p.bg_panel)
                .border_1()
                .border_color(p.border_subtle)
                .flex()
                .flex_row()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap_2()
                .font_family(font::MONO)
                .text_size(px(11.0))
                .child(
                    div()
                        .min_w_0()
                        .text_color(daemon_color)
                        .child(format!(
                            "Gradle Daemons: {}{}",
                            app.gradle_daemon_status.message,
                            if !has_wrapper {
                                " (no Gradle wrapper at project root)"
                            } else {
                                ""
                            }
                        )),
                )
                .child(
                    div()
                        .flex_none()
                        .text_color(if app.settings.stop_gradle_daemons_after_build {
                            p.warning
                        } else {
                            p.text_muted
                        })
                        .child(if app.settings.stop_gradle_daemons_after_build {
                            "Auto-stop after build: ON"
                        } else {
                            "Auto-stop after build: OFF"
                        }),
                ),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .min_h_0()
                .flex()
                .flex_row()
                .gap_3()
                .overflow_hidden()
                .child(
                    div()
                        .id("bld-diag-scroll")
                        .flex_1()
                        .min_w_0()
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
                        .child(
                            div()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_xs()
                                .text_color(p.text_primary)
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
                                        .font_family(font::MONO)
                                        .text_size(px(11.0))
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
                        .id("bld-diag-scroll")
                        .flex_1()
                        .min_w_0()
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
                        .child(
                            div()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_xs()
                                .text_color(p.text_primary)
                                .child("Build History"),
                        )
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
                                        BuildStatus::Succeeded => p.android,
                                        BuildStatus::Failed => p.danger,
                                        BuildStatus::Cancelled => p.warning,
                                        _ => p.text_secondary,
                                    };
                                    div()
                                        .p_2()
                                        .rounded(px(radius::SM))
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
                                                .font_family(font::MONO)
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
