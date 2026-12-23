//! First-launch environment setup & dependency check screen.
//!
//! Never downloads or installs SDK components silently; surfaces detected paths,
//! versions, and actionable installation instructions for missing dependencies.

use droidforge_domain::NavSection;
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
    let rows = match &app.readiness {
        Some(r) => vec![
            dep_row(
                "Android SDK",
                r.sdk.sdk_root.is_some(),
                r.sdk
                    .sdk_root
                    .as_ref()
                    .map(|d| d.display().to_string())
                    .unwrap_or_else(|| {
                        "Not found — set ANDROID_SDK_ROOT or ANDROID_HOME".to_string()
                    }),
                p,
            ),
            dep_row(
                "ADB (platform-tools)",
                r.adb.available,
                r.adb
                    .version
                    .clone()
                    .unwrap_or_else(|| "Not found — install platform-tools".to_string()),
                p,
            ),
            dep_row(
                "Java / JDK",
                r.sdk.java_version.is_some() || r.sdk.java_home.is_some(),
                r.sdk.java_version.clone().unwrap_or_else(|| {
                    "Not found — install Temurin JDK 17+ and set JAVA_HOME".to_string()
                }),
                p,
            ),
            dep_row(
                "Gradle (global optional)",
                r.sdk.gradle_version.is_some(),
                r.sdk
                    .gradle_version
                    .clone()
                    .unwrap_or_else(|| "Optional — projects use gradlew / gradlew.bat".to_string()),
                p,
            ),
            dep_row(
                "Build Tools",
                r.sdk.has_build_tools,
                if r.sdk.build_tools_versions.is_empty() {
                    "Not found — run sdkmanager \"build-tools;35.0.0\"".to_string()
                } else {
                    r.sdk.build_tools_versions.join(", ")
                },
                p,
            ),
            dep_row(
                "Emulator & AVDs",
                r.sdk.has_emulator,
                if r.sdk.has_emulator {
                    format!("{} AVD(s) discovered", r.avds.len())
                } else {
                    "Not found — optional for physical USB development".to_string()
                },
                p,
            ),
            dep_row(
                "scrcpy (Live Studio)",
                r.scrcpy_available,
                if r.scrcpy_available {
                    "Available on PATH".to_string()
                } else {
                    "Optional — install https://github.com/Genymobile/scrcpy".to_string()
                },
                p,
            ),
        ],
        None => vec![
            div()
                .text_xs()
                .text_color(p.text_muted)
                .child("Probing local Android development environment...")
                .into_any_element(),
        ],
    };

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
                        .child(div().text_lg().child("First-Launch Setup Check"))
                        .child(
                            div()
                                .text_xs()
                                .text_color(p.text_muted)
                                .child("DroidForge checks local tooling without downloading anything automatically."),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .gap_2()
                        .child(
                            div()
                                .id("setup-recheck")
                                .px_3()
                                .py_1p5()
                                .rounded_sm()
                                .bg(p.bg_card)
                                .border_1()
                                .border_color(p.border)
                                .text_xs()
                                .cursor_pointer()
                                .on_click(cx.listener(|this, _, _, cx| this.refresh_sdk(cx)))
                                .child("Re-check Environment"),
                        )
                        .child(
                            div()
                                .id("setup-continue")
                                .px_3()
                                .py_1p5()
                                .rounded_sm()
                                .bg(p.accent)
                                .text_xs()
                                .text_color(p.bg_panel)
                                .cursor_pointer()
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.navigate(NavSection::Overview, cx);
                                }))
                                .child("Go to Overview"),
                        ),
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
                .children(rows),
        )
}

fn dep_row(name: &'static str, ok: bool, detail: String, p: Palette) -> gpui::AnyElement {
    let color = if ok { p.success } else { p.warning };
    let status = if ok { "OK" } else { "Missing / Optional" };
    div()
        .py_2()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .border_b_1()
        .border_color(p.border)
        .child(
            div()
                .flex()
                .flex_col()
                .gap_0p5()
                .child(div().text_sm().child(name))
                .child(div().text_xs().text_color(p.text_muted).child(detail)),
        )
        .child(
            div()
                .px_2()
                .py_1()
                .rounded_sm()
                .bg(p.bg_panel)
                .border_1()
                .border_color(color)
                .text_xs()
                .text_color(color)
                .child(status),
        )
        .into_any_element()
}
