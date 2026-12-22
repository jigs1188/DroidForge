//! IDE Start / Overview screen using low-contrast tool-window styling (no dashboard bloat).

use droidforge_domain::{DeviceState, NavSection};
use gpui::{Context, IntoElement, ParentElement, Styled, div};

use crate::components::{empty_hint, ide_accent_btn, ide_btn, kv_row};
use crate::state::DroidForgeApp;
use crate::theme::Palette;

pub fn render(
    app: &DroidForgeApp,
    p: Palette,
    cx: &mut Context<DroidForgeApp>,
) -> impl IntoElement {
    let online_count = app
        .devices
        .iter()
        .filter(|d| d.state == DeviceState::Online)
        .count();

    let (adb_text, adb_ok, sdk_text, sdk_ok, scrcpy_text, scrcpy_ok, db_text, db_ok, mock_banner) =
        match &app.readiness {
            Some(r) => (
                if r.adb.available {
                    format!("Ready ({})", r.adb.version.as_deref().unwrap_or("unknown"))
                } else {
                    "Not Found".to_string()
                },
                r.adb.available,
                if r.sdk.sdk_root.is_some() {
                    format!(
                        "{} platform(s), {} build-tools",
                        r.sdk.installed_platforms.len(),
                        r.sdk.build_tools_versions.len()
                    )
                } else {
                    "Not Detected".to_string()
                },
                r.sdk.sdk_root.is_some(),
                if r.scrcpy_available {
                    "Available".to_string()
                } else {
                    "Not Found".to_string()
                },
                r.scrcpy_available,
                if r.database_ready {
                    "SQLite Ready".to_string()
                } else {
                    "Unavailable".to_string()
                },
                r.database_ready,
                r.using_mock_backend,
            ),
            None => (
                "Probing...".to_string(),
                false,
                "Probing...".to_string(),
                false,
                "Probing...".to_string(),
                false,
                "Initializing...".to_string(),
                false,
                false,
            ),
        };

    div()
        .size_full()
        .flex()
        .flex_col()
        .gap_3()
        .child(
            div()
                .pb_2()
                .border_b_1()
                .border_color(p.border)
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_0p5()
                        .child(div().text_sm().text_color(p.text_primary).child("Workspace"))
                        .child(
                            div()
                                .text_xs()
                                .text_color(p.text_muted)
                                .child(format!(
                                    "DroidForge v{}  •  Rust + GPUI 0.3.0  •  {} online device(s)",
                                    env!("CARGO_PKG_VERSION"),
                                    online_count
                                )),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .gap_1()
                        .child(ide_accent_btn(
                            "ov-open-proj",
                            "Open Project...",
                            p.accent,
                            p.bg_app,
                            cx,
                            |this, cx| this.open_project_dialog(cx),
                        ))
                        .child(ide_btn("ov-editor", "Open Editor", p, cx, |this, cx| {
                            this.navigate(NavSection::Inspector, cx);
                        }))
                        .child(ide_btn("ov-devices", "Devices", p, cx, |this, cx| {
                            this.navigate(NavSection::Devices, cx);
                        }))
                        .child(ide_btn("ov-refresh", "Refresh ADB", p, cx, |this, cx| {
                            this.refresh_devices(cx);
                        })),
                ),
        )
        .children(mock_banner.then(|| {
            div()
                .px_2()
                .py_1()
                .rounded_sm()
                .bg(p.bg_card)
                .border_1()
                .border_color(p.warning)
                .text_xs()
                .text_color(p.warning)
                .child("Mock ADB backend active — devices shown are synthetic development fixtures.")
        }))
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
                        .rounded_sm()
                        .bg(p.bg_sidebar)
                        .border_1()
                        .border_color(p.border)
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .pb_1()
                                .text_xs()
                                .text_color(p.text_primary)
                                .child("Toolchain & Environment"),
                        )
                        .child(kv_row(
                            "ADB Binary",
                            adb_text,
                            if adb_ok { p.success } else { p.warning },
                            p,
                        ))
                        .child(kv_row(
                            "Android SDK",
                            sdk_text,
                            if sdk_ok { p.success } else { p.warning },
                            p,
                        ))
                        .child(kv_row(
                            "scrcpy",
                            scrcpy_text,
                            if scrcpy_ok { p.success } else { p.text_muted },
                            p,
                        ))
                        .child(kv_row(
                            "Persistence",
                            db_text,
                            if db_ok { p.success } else { p.danger },
                            p,
                        ))
                        .child(kv_row(
                            "Recent Builds",
                            format!("{}", app.recent_builds.len()),
                            p.text_secondary,
                            p,
                        ))
                        .child(kv_row(
                            "Open Editor Tabs",
                            format!("{}", app.editor.tabs.len()),
                            p.text_secondary,
                            p,
                        )),
                )
                .child(
                    div()
                        .flex_1()
                        .p_3()
                        .rounded_sm()
                        .bg(p.bg_sidebar)
                        .border_1()
                        .border_color(p.border)
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .pb_1()
                                .text_xs()
                                .text_color(p.text_primary)
                                .child("Recent Projects"),
                        )
                        .children(if app.projects.is_empty() {
                            vec![
                                empty_hint(
                                    "No projects registered yet. Click Open Project... to inspect a Gradle directory.",
                                    p,
                                )
                                .into_any_element(),
                            ]
                        } else {
                            app.projects
                                .iter()
                                .take(6)
                                .map(|proj| {
                                    div()
                                        .px_2()
                                        .py_1()
                                        .rounded_sm()
                                        .bg(p.bg_card)
                                        .border_1()
                                        .border_color(p.border)
                                        .flex()
                                        .flex_col()
                                        .gap_0p5()
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(p.text_primary)
                                                .child(proj.name.clone()),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(p.text_muted)
                                                .child(proj.root_path.display().to_string()),
                                        )
                                        .into_any_element()
                                })
                                .collect()
                        }),
                ),
        )
}
