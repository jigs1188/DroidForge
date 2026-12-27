//! First-launch environment setup & dependency check screen.
//!
//! Never downloads or installs SDK components silently; surfaces detected paths,
//! versions, and actionable installation instructions for missing dependencies.

use droidforge_domain::NavSection;
use gpui::{Context, FontWeight, IntoElement, ParentElement, Styled, div, px};

use crate::components::{ide_accent_btn, ide_icon_btn, status_badge};
use crate::icons;
use crate::state::DroidForgeApp;
use crate::theme::{Palette, font, radius};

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
        .min_w_0()
        .min_h_0()
        .flex()
        .flex_col()
        .gap_3()
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap_3()
                .child(
                    div()
                        .min_w_0()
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
                                .child(icons::icon(icons::CHECK_SHIELD, 16.0, p.android)),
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
                                        .child("Setup & Environment Check"),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(p.text_muted)
                                        .child("DroidForge inspects local Android tooling without downloading anything silently."),
                                ),
                        ),
                )
                .child(
                    div()
                        .flex_none()
                        .flex()
                        .flex_row()
                        .gap_1p5()
                        .child(ide_icon_btn(
                            "setup-recheck",
                            icons::REFRESH,
                            p.text_secondary,
                            "Re-check Environment",
                            p,
                            cx,
                            |this, cx| this.refresh_sdk(cx),
                        ))
                        .child(ide_accent_btn(
                            "setup-continue",
                            "Back to Welcome",
                            p.accent,
                            p.bg_editor,
                            cx,
                            |this, cx| this.navigate(NavSection::Overview, cx),
                        )),
                ),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .min_h_0()
                .p_4()
                .rounded(px(radius::CARD))
                .bg(p.bg_sidebar)
                .border_1()
                .border_color(p.border)
                .flex()
                .flex_col()
                .gap_1()
                .overflow_hidden()
                .children(rows),
        )
}

fn dep_row(name: &'static str, ok: bool, detail: String, p: Palette) -> gpui::AnyElement {
    let color = if ok { p.android } else { p.warning };
    let status = if ok { "OK" } else { "Missing / Optional" };
    div()
        .py_2()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_3()
        .border_b_1()
        .border_color(p.border_subtle)
        .child(
            div()
                .min_w_0()
                .flex()
                .flex_col()
                .gap_0p5()
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_xs()
                        .text_color(p.text_primary)
                        .child(name),
                )
                .child(
                    div()
                        .font_family(font::MONO)
                        .text_size(px(11.0))
                        .text_color(p.text_muted)
                        .child(detail),
                ),
        )
        .child(status_badge(status, color, p))
        .into_any_element()
}
