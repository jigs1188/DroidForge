//! SDK Manager, JDK/Gradle validation, and Emulator/AVD launcher view.

use gpui::{Context, FontWeight, IntoElement, ParentElement, SharedString, Styled, div, px};

use crate::components::{ide_accent_icon_btn, ide_btn, kv_row};
use crate::icons;
use crate::state::DroidForgeApp;
use crate::theme::{Palette, font, radius};

pub fn render(
    app: &DroidForgeApp,
    p: Palette,
    cx: &mut Context<DroidForgeApp>,
) -> impl IntoElement {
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
                                .child(icons::icon(icons::LAYERS, 16.0, p.android)),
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
                                        .child("SDK Manager & Environment"),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(p.text_muted)
                                        .child("Live discovery of Android SDK, JDK, Gradle, emulator, and AVDs."),
                                ),
                        ),
                )
                .child(ide_accent_icon_btn(
                    "sdk-refresh",
                    icons::REFRESH,
                    "Re-validate Environment",
                    p.accent,
                    p.bg_editor,
                    cx,
                    |this, cx| this.refresh_sdk(cx),
                )),
        )
        .children(match &app.readiness {
            None => vec![
                div()
                    .text_xs()
                    .text_color(p.text_muted)
                    .child("Probing environment...")
                    .into_any_element(),
            ],
            Some(r) => {
                let sdk = &r.sdk;
                vec![
                    div()
                        .flex()
                        .flex_row()
                        .gap_3()
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .p_3()
                                .rounded(px(radius::CARD))
                                .bg(p.bg_sidebar)
                                .border_1()
                                .border_color(p.border)
                                .flex()
                                .flex_col()
                                .gap_1()
                                .child(
                                    div()
                                        .pb_1()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_xs()
                                        .text_color(p.text_primary)
                                        .child("Detected Tooling"),
                                )
                                .child(kv_row(
                                    "SDK Root",
                                    sdk.sdk_root
                                        .as_ref()
                                        .map(|d| d.display().to_string())
                                        .unwrap_or_else(|| "Not found".to_string()),
                                    if sdk.sdk_root.is_some() {
                                        p.android
                                    } else {
                                        p.warning
                                    },
                                    p,
                                ))
                                .child(kv_row(
                                    "JDK",
                                    sdk.java_version
                                        .clone()
                                        .unwrap_or_else(|| "Not detected".to_string()),
                                    p.text_primary,
                                    p,
                                ))
                                .child(kv_row(
                                    "Global Gradle",
                                    sdk.gradle_version
                                        .clone()
                                        .unwrap_or_else(|| "Using project wrapper".to_string()),
                                    p.text_secondary,
                                    p,
                                ))
                                .child(kv_row(
                                    "Platforms",
                                    if sdk.installed_platforms.is_empty() {
                                        "None".to_string()
                                    } else {
                                        sdk.installed_platforms.join(", ")
                                    },
                                    p.text_primary,
                                    p,
                                ))
                                .child(kv_row(
                                    "Build Tools",
                                    if sdk.build_tools_versions.is_empty() {
                                        "None".to_string()
                                    } else {
                                        sdk.build_tools_versions.join(", ")
                                    },
                                    p.text_primary,
                                    p,
                                )),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .p_3()
                                .rounded(px(radius::CARD))
                                .bg(p.bg_sidebar)
                                .border_1()
                                .border_color(p.border)
                                .flex()
                                .flex_col()
                                .gap_2()
                                .child(
                                    div()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_xs()
                                        .text_color(p.text_primary)
                                        .child(format!("Android Emulators / AVDs ({})", r.avds.len())),
                                )
                                .children(if r.avds.is_empty() {
                                    vec![
                                        div()
                                            .text_xs()
                                            .text_color(p.text_muted)
                                            .child("No AVDs discovered via `emulator -list-avds`.")
                                            .into_any_element(),
                                    ]
                                } else {
                                    r.avds
                                        .iter()
                                        .map(|avd| {
                                            let avd_name = avd.clone();
                                            let aid = format!("launch-avd-{avd}");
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
                                                .child(
                                                    div()
                                                        .font_family(font::MONO)
                                                        .text_xs()
                                                        .text_color(p.text_primary)
                                                        .child(avd.clone()),
                                                )
                                                .child(ide_btn(
                                                    SharedString::from(aid),
                                                    "Launch",
                                                    p,
                                                    cx,
                                                    move |this, cx| {
                                                        this.launch_emulator(avd_name.clone(), cx);
                                                    },
                                                ))
                                                .into_any_element()
                                        })
                                        .collect()
                                }),
                        )
                        .into_any_element(),
                    div()
                        .p_3()
                        .rounded(px(radius::CARD))
                        .bg(p.bg_sidebar)
                        .border_1()
                        .border_color(p.border)
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(
                            div()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_xs()
                                .text_color(p.text_primary)
                                .child(format!("Validation Issues ({})", sdk.issues.len())),
                        )
                        .children(if sdk.issues.is_empty() {
                            vec![
                                div()
                                    .text_xs()
                                    .text_color(p.android)
                                    .child("All required SDK and JDK checks passed.")
                                    .into_any_element(),
                            ]
                        } else {
                            sdk.issues
                                .iter()
                                .map(|issue| {
                                    div()
                                        .p_2()
                                        .rounded(px(radius::SM))
                                        .bg(p.bg_panel)
                                        .border_1()
                                        .border_color(p.warning)
                                        .flex()
                                        .flex_col()
                                        .gap_0p5()
                                        .child(
                                            div()
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_xs()
                                                .text_color(p.warning)
                                                .child(format!(
                                                    "{}: {}",
                                                    issue.component, issue.message
                                                )),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(p.text_secondary)
                                                .child(issue.remediation.clone()),
                                        )
                                        .into_any_element()
                                })
                                .collect()
                        })
                        .into_any_element(),
                ]
            }
        })
}
