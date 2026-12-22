//! SDK Manager, JDK/Gradle validation, and Emulator/AVD launcher view.

use gpui::{
    Context, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement, Styled,
    div,
};

use crate::state::DroidForgeApp;
use crate::theme::Palette;

pub fn render(app: &DroidForgeApp, p: Palette, cx: &mut Context<DroidForgeApp>) -> impl IntoElement {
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
                        .child(div().text_lg().child("SDK Manager & Environment"))
                        .child(
                            div()
                                .text_xs()
                                .text_color(p.text_muted)
                                .child("Live discovery of Android SDK, JDK, Gradle, emulator, and AVDs."),
                        ),
                )
                .child(
                    div()
                        .id("sdk-refresh")
                        .px_3()
                        .py_1p5()
                        .rounded_sm()
                        .bg(p.accent)
                        .text_xs()
                        .text_color(p.bg_panel)
                        .cursor_pointer()
                        .on_click(cx.listener(|this, _, _, cx| this.refresh_sdk(cx)))
                        .child("Re-validate Environment"),
                ),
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
                                .p_3()
                                .rounded_md()
                                .bg(p.bg_card)
                                .border_1()
                                .border_color(p.border)
                                .flex()
                                .flex_col()
                                .gap_1p5()
                                .child(div().text_sm().child("Detected Tooling"))
                                .child(kv(
                                    "SDK Root",
                                    sdk.sdk_root
                                        .as_ref()
                                        .map(|d| d.display().to_string())
                                        .unwrap_or_else(|| "Not found".to_string()),
                                    p,
                                ))
                                .child(kv(
                                    "JDK",
                                    sdk.java_version
                                        .clone()
                                        .unwrap_or_else(|| "Not detected".to_string()),
                                    p,
                                ))
                                .child(kv(
                                    "Global Gradle",
                                    sdk.gradle_version
                                        .clone()
                                        .unwrap_or_else(|| "Using project wrapper".to_string()),
                                    p,
                                ))
                                .child(kv(
                                    "Platforms",
                                    if sdk.installed_platforms.is_empty() {
                                        "None".to_string()
                                    } else {
                                        sdk.installed_platforms.join(", ")
                                    },
                                    p,
                                ))
                                .child(kv(
                                    "Build Tools",
                                    if sdk.build_tools_versions.is_empty() {
                                        "None".to_string()
                                    } else {
                                        sdk.build_tools_versions.join(", ")
                                    },
                                    p,
                                )),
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
                                .child(div().text_sm().child(format!(
                                    "Android Emulators / AVDs ({})",
                                    r.avds.len()
                                )))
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
                                                .rounded_sm()
                                                .bg(p.bg_panel)
                                                .border_1()
                                                .border_color(p.border)
                                                .flex()
                                                .flex_row()
                                                .items_center()
                                                .justify_between()
                                                .child(div().text_xs().child(avd.clone()))
                                                .child(
                                                    div()
                                                        .id(gpui::SharedString::from(aid))
                                                        .px_2()
                                                        .py_1()
                                                        .rounded_sm()
                                                        .bg(p.accent)
                                                        .text_xs()
                                                        .text_color(p.bg_panel)
                                                        .cursor_pointer()
                                                        .on_click(cx.listener(move |this, _, _, cx| {
                                                            this.launch_emulator(
                                                                avd_name.clone(),
                                                                cx,
                                                            );
                                                        }))
                                                        .child("Launch"),
                                                )
                                                .into_any_element()
                                        })
                                        .collect()
                                }),
                        )
                        .into_any_element(),
                    div()
                        .p_3()
                        .rounded_md()
                        .bg(p.bg_card)
                        .border_1()
                        .border_color(p.border)
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(div().text_sm().child(format!(
                            "Validation Issues ({})",
                            sdk.issues.len()
                        )))
                        .children(if sdk.issues.is_empty() {
                            vec![
                                div()
                                    .text_xs()
                                    .text_color(p.success)
                                    .child("All required SDK and JDK checks passed.")
                                    .into_any_element(),
                            ]
                        } else {
                            sdk.issues
                                .iter()
                                .map(|issue| {
                                    div()
                                        .p_2()
                                        .rounded_sm()
                                        .bg(p.bg_panel)
                                        .border_1()
                                        .border_color(p.warning)
                                        .flex()
                                        .flex_col()
                                        .gap_0p5()
                                        .child(
                                            div()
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

fn kv(label: &'static str, value: String, p: Palette) -> impl IntoElement {
    div()
        .py_1()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .border_b_1()
        .border_color(p.border)
        .text_xs()
        .child(div().text_color(p.text_secondary).child(label))
        .child(div().text_color(p.text_primary).child(value))
}
