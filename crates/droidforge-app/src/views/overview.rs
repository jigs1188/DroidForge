//! Welcome / Recent Projects screen matching Screen 1 of `droidforge-screens.html`.
//!
//! Renders only real registered projects from SQLite and live toolchain status.

use droidforge_domain::{DeviceState, NavSection};
use gpui::{
    Context, InteractiveElement, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, div, px,
};

use crate::components::{ide_accent_btn, ide_btn, kv_row, section_kicker, status_badge};
use crate::state::DroidForgeApp;
use crate::theme::{Palette, radius};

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

    let (adb_text, adb_ok, sdk_text, sdk_ok, jdk_text, jdk_ok, db_text, db_ok, mock_banner) =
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
                r.sdk
                    .java_version
                    .clone()
                    .unwrap_or_else(|| "Not Detected".to_string()),
                r.sdk.java_home.is_some(),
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
        .p_4()
        .bg(p.bg_app)
        .flex()
        .flex_col()
        .gap_4()
        .overflow_hidden()
        .children(mock_banner.then(|| {
            div()
                .px_3()
                .py_1p5()
                .rounded(px(radius::SM))
                .bg(p.bg_floating)
                .border_1()
                .border_color(p.warning)
                .text_xs()
                .text_color(p.warning)
                .child("Mock ADB backend active — devices shown are synthetic development fixtures.")
        }))
        .child(
            // Split Welcome Hero + Recent Projects card (Screen 1)
            div()
                .flex_1()
                .flex()
                .flex_row()
                .gap_6()
                .items_center()
                .overflow_hidden()
                .child(
                    // Left Hero Column
                    div()
                        .flex_1()
                        .flex()
                        .flex_col()
                        .gap_4()
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap_3()
                                .child(
                                    div()
                                        .w(px(40.0))
                                        .h(px(40.0))
                                        .rounded(px(radius::MD))
                                        .bg(p.accent)
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .text_lg()
                                        .text_color(p.bg_app)
                                        .child("D"),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap_0p5()
                                        .child(
                                            div()
                                                .text_base()
                                                .text_color(p.text_primary)
                                                .child("DroidForge"),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(p.text_muted)
                                                .child(format!(
                                                    "Native Android & iOS workspace • v{}",
                                                    env!("CARGO_PKG_VERSION")
                                                )),
                                        ),
                                ),
                        )
                        .child(section_kicker("Build. Run. Refine.", p.accent))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .child(
                                    div()
                                        .text_2xl()
                                        .text_color(p.text_primary)
                                        .child("Your mobile workflow,"),
                                )
                                .child(
                                    div()
                                        .text_2xl()
                                        .text_color(p.accent)
                                        .child("forged in one place."),
                                ),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(p.text_secondary)
                                .child("Build APKs and App Bundles with Gradle, inspect iOS/Xcode projects on macOS, connect ADB devices, stream Logcat, and debug with local or cloud AI."),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .gap_2()
                                .child(ide_accent_btn(
                                    "ov-open-proj",
                                    "Open Project...",
                                    p.accent,
                                    p.bg_app,
                                    cx,
                                    |this, cx| this.open_project_dialog(cx),
                                ))
                                .child(ide_btn(
                                    "ov-new-proj",
                                    "Projects / New",
                                    p,
                                    cx,
                                    |this, cx| this.navigate(NavSection::Projects, cx),
                                ))
                                .child(ide_btn("ov-editor", "Open Editor", p, cx, |this, cx| {
                                    this.navigate(NavSection::Inspector, cx);
                                })),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .gap_3()
                                .child(status_badge(
                                    if adb_ok { "ADB Ready" } else { "ADB Missing" },
                                    if adb_ok { p.success } else { p.warning },
                                    p,
                                ))
                                .child(status_badge(
                                    if sdk_ok { "SDK Ready" } else { "SDK Missing" },
                                    if sdk_ok { p.success } else { p.warning },
                                    p,
                                ))
                                .child(status_badge(
                                    format!("{online_count} device(s) online"),
                                    if online_count > 0 {
                                        p.success
                                    } else {
                                        p.text_muted
                                    },
                                    p,
                                )),
                        ),
                )
                .child(
                    // Right Column: Recent Projects + Environment Card
                    div()
                        .w(px(440.0))
                        .flex()
                        .flex_col()
                        .gap_3()
                        .child(
                            div()
                                .p_4()
                                .rounded(px(radius::CARD))
                                .bg(p.bg_panel)
                                .border_1()
                                .border_color(p.border)
                                .flex()
                                .flex_col()
                                .gap_2()
                                .child(
                                    div()
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .justify_between()
                                        .child(
                                            div()
                                                .text_sm()
                                                .text_color(p.text_primary)
                                                .child("Recent projects"),
                                        )
                                        .child(
                                            div()
                                                .id("ov-view-all-proj")
                                                .text_xs()
                                                .text_color(p.accent)
                                                .cursor_pointer()
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.navigate(NavSection::Projects, cx);
                                                }))
                                                .child("View all →"),
                                        ),
                                )
                                .children(if app.projects.is_empty() {
                                    vec![
                                        div()
                                            .py_3()
                                            .text_xs()
                                            .text_color(p.text_muted)
                                            .child("No projects registered yet. Click Open Project... to inspect a Gradle or Xcode directory.")
                                            .into_any_element(),
                                    ]
                                } else {
                                    app.projects
                                        .iter()
                                        .take(5)
                                        .map(|proj| {
                                            let id = proj.id;
                                            let initial = proj
                                                .name
                                                .chars()
                                                .next()
                                                .unwrap_or('P')
                                                .to_ascii_uppercase()
                                                .to_string();
                                            div()
                                                .id(SharedString::from(format!("ov-proj-{id}")))
                                                .p_2()
                                                .rounded(px(radius::SM))
                                                .bg(p.bg_floating)
                                                .border_1()
                                                .border_color(p.border_subtle)
                                                .hover(move |s| {
                                                    s.bg(p.bg_hover).border_color(p.accent_secondary)
                                                })
                                                .cursor_pointer()
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.select_project(id, cx);
                                                    this.navigate(NavSection::Inspector, cx);
                                                }))
                                                .flex()
                                                .flex_row()
                                                .items_center()
                                                .gap_2p5()
                                                .child(
                                                    div()
                                                        .w(px(28.0))
                                                        .h(px(28.0))
                                                        .rounded(px(radius::SM))
                                                        .bg(p.bg_active)
                                                        .flex()
                                                        .items_center()
                                                        .justify_center()
                                                        .text_xs()
                                                        .text_color(p.accent)
                                                        .child(initial),
                                                )
                                                .child(
                                                    div()
                                                        .flex_1()
                                                        .flex()
                                                        .flex_col()
                                                        .gap_0p5()
                                                        .overflow_hidden()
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
                                                                .child(
                                                                    proj.root_path
                                                                        .display()
                                                                        .to_string(),
                                                                ),
                                                        ),
                                                )
                                                .child(status_badge(
                                                    proj.language.label(),
                                                    p.success,
                                                    p,
                                                ))
                                                .into_any_element()
                                        })
                                        .collect()
                                }),
                        )
                        .child(
                            div()
                                .p_3()
                                .rounded(px(radius::CARD))
                                .bg(p.bg_panel)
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
                                        .pb_1()
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(p.text_primary)
                                                .child("Environment"),
                                        )
                                        .child(
                                            div()
                                                .id("ov-sdk-link")
                                                .text_xs()
                                                .text_color(p.accent)
                                                .cursor_pointer()
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.navigate(NavSection::SdkManager, cx);
                                                }))
                                                .child("SDK & Toolchain →"),
                                        ),
                                )
                                .child(kv_row(
                                    "JDK",
                                    jdk_text,
                                    if jdk_ok { p.success } else { p.warning },
                                    p,
                                ))
                                .child(kv_row(
                                    "Android SDK",
                                    sdk_text,
                                    if sdk_ok { p.success } else { p.warning },
                                    p,
                                ))
                                .child(kv_row(
                                    "ADB",
                                    adb_text,
                                    if adb_ok { p.success } else { p.warning },
                                    p,
                                ))
                                .child(kv_row(
                                    "Persistence",
                                    db_text,
                                    if db_ok { p.success } else { p.danger },
                                    p,
                                )),
                        ),
                ),
        )
}
