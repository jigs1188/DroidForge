//! Build Manager view: Android (Gradle APK/AAB) and iOS (Xcode / Simulator).

use droidforge_domain::{
    BuildStatus, BuildTarget, DiagnosticSeverity, IosArtifactKind, IosHostCapability, SigningState,
};
use gpui::{
    Context, InteractiveElement, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, div,
};

use crate::components::{icon_chip, ide_accent_btn, ide_btn, kv_row, status_badge};
use crate::state::{BuildPlatformTab, DroidForgeApp};
use crate::theme::Palette;

pub fn render(
    app: &DroidForgeApp,
    p: Palette,
    cx: &mut Context<DroidForgeApp>,
) -> impl IntoElement {
    let tab = app.build_platform_tab;

    div()
        .size_full()
        .p_3()
        .bg(p.bg_editor)
        .flex()
        .flex_col()
        .gap_3()
        .child(
            // Platform switcher bar: Android (Gradle) | iOS (Xcode)
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .border_b_1()
                .border_color(p.border_subtle)
                .pb_2()
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_1p5()
                        .child(platform_tab_btn(
                            "bld-tab-android",
                            "Android (Gradle)",
                            tab == BuildPlatformTab::Android,
                            BuildPlatformTab::Android,
                            p,
                            cx,
                        ))
                        .child(platform_tab_btn(
                            "bld-tab-ios",
                            "iOS (Xcode)",
                            tab == BuildPlatformTab::Ios,
                            BuildPlatformTab::Ios,
                            p,
                            cx,
                        )),
                )
                .child(match tab {
                    BuildPlatformTab::Android => {
                        status_badge("Gradle Engine", p.badge_gradle, p).into_any_element()
                    }
                    BuildPlatformTab::Ios => {
                        let (label, color) = match &app.ios_capability {
                            Some(IosHostCapability::Ready { xcode_version, .. }) => {
                                (format!("Xcode {xcode_version}"), p.success)
                            }
                            Some(IosHostCapability::MissingXcode { .. }) => {
                                ("Xcode Missing".to_string(), p.warning)
                            }
                            Some(IosHostCapability::UnsupportedHost { os_name, .. }) => {
                                (format!("{os_name} Host (No Xcode)"), p.warning)
                            }
                            None => ("Not Probed".to_string(), p.text_muted),
                        };
                        status_badge(label, color, p).into_any_element()
                    }
                }),
        )
        .child(match tab {
            BuildPlatformTab::Android => render_android_panel(app, p, cx).into_any_element(),
            BuildPlatformTab::Ios => render_ios_panel(app, p, cx).into_any_element(),
        })
}

fn platform_tab_btn(
    id: &'static str,
    label: &'static str,
    active: bool,
    target: BuildPlatformTab,
    p: Palette,
    cx: &mut Context<DroidForgeApp>,
) -> impl IntoElement {
    div()
        .id(id)
        .px_3()
        .py_1()
        .rounded_sm()
        .bg(if active { p.bg_active } else { p.bg_panel })
        .border_1()
        .border_color(if active { p.accent } else { p.border })
        .hover(move |s| s.bg(p.bg_hover))
        .text_xs()
        .text_color(if active {
            p.text_primary
        } else {
            p.text_secondary
        })
        .cursor_pointer()
        .on_click(cx.listener(move |this, _, _, cx| {
            this.set_build_platform_tab(target, cx);
        }))
        .child(label)
}

fn render_android_panel(
    app: &DroidForgeApp,
    p: Palette,
    cx: &mut Context<DroidForgeApp>,
) -> impl IntoElement {
    let active_proj = app.active_project();
    let active_name = active_proj
        .map(|pr| pr.name.clone())
        .unwrap_or_else(|| "None selected".to_string());
    let modules: Vec<String> = active_proj.map(|pr| pr.modules.clone()).unwrap_or_default();
    let active_module = app.active_module().unwrap_or_else(|| ":app".to_string());
    let target_serial = app
        .selected_device_serial
        .clone()
        .or_else(|| app.devices.first().map(|d| d.serial.clone()))
        .unwrap_or_else(|| "No device".to_string());

    div()
        .flex_1()
        .flex()
        .flex_col()
        .gap_3()
        .overflow_hidden()
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(icon_chip("GR", p.badge_gradle, p))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_0p5()
                                .child(
                                    div()
                                        .text_sm()
                                        .text_color(p.text_primary)
                                        .child("Android Build Manager"),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(p.text_muted)
                                        .child(format!(
                                            "Project: {active_name} • Module: {active_module} • Device: {target_serial}"
                                        )),
                                ),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .gap_1p5()
                        .child(ide_btn("bld-clean", "Clean", p, cx, |a, cx| a.clean_project(cx)))
                        .child(ide_btn("bld-test", "Tests", p, cx, |a, cx| a.run_unit_tests(cx)))
                        .child(if app.is_building {
                            ide_accent_btn(
                                "bld-cancel",
                                "Cancel Build",
                                p.danger,
                                p.bg_editor,
                                cx,
                                |this, cx| this.cancel_build(cx),
                            )
                            .into_any_element()
                        } else {
                            let target = app.selected_build_target;
                            div()
                                .flex()
                                .flex_row()
                                .gap_1p5()
                                .child(ide_btn("bld-apk", "Build APK", p, cx, |this, cx| {
                                    let t = if this.selected_build_target.is_release() {
                                        BuildTarget::ReleaseApk
                                    } else {
                                        BuildTarget::DebugApk
                                    };
                                    this.start_module_build(t, false, cx);
                                }))
                                .child(ide_btn("bld-aab", "Build AAB", p, cx, |this, cx| {
                                    let t = if this.selected_build_target.is_release() {
                                        BuildTarget::ReleaseAab
                                    } else {
                                        BuildTarget::DebugAab
                                    };
                                    this.start_module_build(t, false, cx);
                                }))
                                .child(ide_accent_btn(
                                    "bld-deploy",
                                    "Build & Deploy",
                                    p.success,
                                    p.bg_editor,
                                    cx,
                                    move |this, cx| this.start_module_build(target, true, cx),
                                ))
                                .into_any_element()
                        }),
                ),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap_3()
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_1p5()
                        .children(BuildTarget::ALL.iter().copied().map(|target| {
                            let active = app.selected_build_target == target;
                            let bid = format!("target-{}", target.gradle_task());
                            div()
                                .id(SharedString::from(bid))
                                .px_2()
                                .py_1()
                                .rounded_sm()
                                .bg(if active { p.bg_active } else { p.bg_panel })
                                .border_1()
                                .border_color(if active { p.accent } else { p.border })
                                .hover(move |s| s.bg(p.bg_hover))
                                .text_xs()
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
                        })),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_1()
                        .child(div().text_xs().text_color(p.text_muted).child("Module:"))
                        .children(if modules.is_empty() {
                            vec![
                                div()
                                    .text_xs()
                                    .text_color(p.text_secondary)
                                    .child(":app")
                                    .into_any_element(),
                            ]
                        } else {
                            modules
                                .into_iter()
                                .map(|m| {
                                    let is_sel = m == active_module;
                                    let m_click = m.clone();
                                    let mid = format!("bld-mod-{m}");
                                    div()
                                        .id(SharedString::from(mid))
                                        .px_2()
                                        .py_0p5()
                                        .rounded_sm()
                                        .bg(if is_sel { p.bg_active } else { p.bg_panel })
                                        .border_1()
                                        .border_color(if is_sel {
                                            p.badge_gradle
                                        } else {
                                            p.border
                                        })
                                        .text_xs()
                                        .text_color(if is_sel {
                                            p.text_primary
                                        } else {
                                            p.text_secondary
                                        })
                                        .cursor_pointer()
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.set_selected_module(m_click.clone(), cx);
                                        }))
                                        .child(m)
                                        .into_any_element()
                                })
                                .collect()
                        }),
                ),
        )
        .child(if let Some(art) = &app.last_build_artifact {
            let size_mb = (art.size_bytes as f64) / (1024.0 * 1024.0);
            let kind_label = if art.is_aab {
                "AAB Bundle"
            } else {
                "APK Package"
            };
            let sign_color = match art.signing_state {
                SigningState::DebugSigned | SigningState::ReleaseConfigured => p.success,
                SigningState::ReleaseMissing => p.warning,
                SigningState::Unknown => p.text_muted,
            };
            div()
                .p_3()
                .rounded_md()
                .bg(p.bg_panel)
                .border_1()
                .border_color(p.success)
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
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap_2()
                                .child(status_badge(kind_label, p.success, p))
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(p.text_primary)
                                        .child(art.filename.clone()),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .gap_1p5()
                                .child(ide_btn("art-open", "Open Folder", p, cx, |a, cx| {
                                    a.open_artifact_folder(cx);
                                }))
                                .child(ide_btn("art-copy", "Copy Path", p, cx, |a, cx| {
                                    a.copy_artifact_path(cx);
                                }))
                                .child(if art.is_aab {
                                    div()
                                        .px_2()
                                        .py_1()
                                        .rounded_sm()
                                        .bg(p.bg_floating)
                                        .text_xs()
                                        .text_color(p.warning)
                                        .child("Use bundletool to install AAB")
                                        .into_any_element()
                                } else {
                                    ide_accent_btn(
                                        "art-install",
                                        "Install APK",
                                        p.accent,
                                        p.bg_editor,
                                        cx,
                                        |a, cx| a.install_last_artifact(cx),
                                    )
                                    .into_any_element()
                                })
                                .child(ide_btn("art-rebuild", "Build Again", p, cx, |a, cx| {
                                    let t = a.selected_build_target;
                                    a.start_module_build(t, false, cx);
                                })),
                        ),
                )
                .child(kv_row(
                    "Output Path",
                    art.path.display().to_string(),
                    p.text_secondary,
                    p,
                ))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .gap_4()
                        .text_xs()
                        .text_color(p.text_muted)
                        .child(format!("Module: {}", art.module))
                        .child(format!("Variant: {}", art.variant))
                        .child(format!("Size: {size_mb:.2} MB ({} bytes)", art.size_bytes))
                        .child(format!("Duration: {:.1}s", art.duration_ms as f64 / 1000.0))
                        .child(div().text_color(sign_color).child(art.signing_state.label())),
                )
                .into_any_element()
        } else {
            div().into_any_element()
        })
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
                        .bg(p.bg_panel)
                        .border_1()
                        .border_color(p.border)
                        .flex()
                        .flex_col()
                        .gap_2()
                        .overflow_hidden()
                        .child(
                            div()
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
                                .take(24)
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
                        .bg(p.bg_panel)
                        .border_1()
                        .border_color(p.border)
                        .flex()
                        .flex_col()
                        .gap_2()
                        .overflow_hidden()
                        .child(
                            div()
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
                                .take(12)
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
                                        .bg(p.bg_card)
                                        .border_1()
                                        .border_color(p.border_subtle)
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .justify_between()
                                        .text_xs()
                                        .child(format!(
                                            "{} • {}",
                                            b.project_name,
                                            b.target.label()
                                        ))
                                        .child(status_badge(b.status.label(), status_color, p))
                                        .into_any_element()
                                })
                                .collect()
                        }),
                ),
        )
}

fn render_ios_panel(
    app: &DroidForgeApp,
    p: Palette,
    cx: &mut Context<DroidForgeApp>,
) -> impl IntoElement {
    let can_build = app
        .ios_capability
        .as_ref()
        .is_some_and(|c| c.can_build_locally());
    let capability_banner = match &app.ios_capability {
        Some(IosHostCapability::Ready {
            xcode_version,
            developer_dir,
            simulator_runtimes,
        }) => Some((
            p.success,
            format!(
                "Xcode {xcode_version} ready ({}) • {} simulator runtime(s) available",
                developer_dir.as_deref().unwrap_or("default developer dir"),
                simulator_runtimes.len()
            ),
        )),
        Some(IosHostCapability::MissingXcode { reason }) => Some((
            p.warning,
            format!(
                "Xcode toolchain not found on this Mac: {reason}. Install Xcode from the App Store and run `xcode-select --install`."
            ),
        )),
        Some(IosHostCapability::UnsupportedHost { os_name, reason }) => Some((
            p.warning,
            format!(
                "Native iOS builds and simulators require macOS with Xcode. Current host: {os_name} ({reason}). Gradle cannot build iOS apps."
            ),
        )),
        None => Some((
            p.text_muted,
            "Click Refresh / Detect to probe Xcode, simulator runtimes, and iOS schemes."
                .to_string(),
        )),
    };

    let selected_scheme = app
        .ios_selected_scheme
        .clone()
        .or_else(|| {
            app.ios_project
                .as_ref()
                .and_then(|pr| pr.schemes.first().cloned())
        })
        .unwrap_or_else(|| "None".to_string());
    let selected_config = app.ios_selected_config.clone();

    div()
        .flex_1()
        .flex()
        .flex_col()
        .gap_3()
        .overflow_hidden()
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(icon_chip("XC", p.accent, p))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_0p5()
                                .child(
                                    div()
                                        .text_sm()
                                        .text_color(p.text_primary)
                                        .child("iOS Build Manager (Xcode)"),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(p.text_muted)
                                        .child(format!(
                                            "Scheme: {selected_scheme} • Config: {selected_config}"
                                        )),
                                ),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .gap_1p5()
                        .child(ide_btn(
                            "ios-refresh",
                            "Refresh / Detect",
                            p,
                            cx,
                            |a, cx| a.inspect_ios_environment(cx),
                        ))
                        .child(if can_build {
                            ide_btn("ios-boot-sim", "Boot Simulator", p, cx, |a, cx| {
                                a.boot_ios_simulator(cx);
                            })
                            .into_any_element()
                        } else {
                            div()
                                .id("ios-boot-sim-disabled")
                                .px_2()
                                .py_1()
                                .rounded_sm()
                                .bg(p.bg_floating)
                                .border_1()
                                .border_color(p.border_subtle)
                                .text_xs()
                                .text_color(p.text_muted)
                                .child("Boot Simulator (macOS)")
                                .into_any_element()
                        })
                        .child(if app.is_building {
                            ide_accent_btn(
                                "ios-cancel-build",
                                "Cancel Build",
                                p.danger,
                                p.bg_editor,
                                cx,
                                |a, cx| a.cancel_build(cx),
                            )
                            .into_any_element()
                        } else if can_build {
                            div()
                                .flex()
                                .flex_row()
                                .gap_1p5()
                                .child(ide_btn("ios-archive", "Build Archive", p, cx, |a, cx| {
                                    a.start_ios_archive(cx);
                                }))
                                .child(ide_accent_btn(
                                    "ios-sim-build",
                                    "Build for Simulator",
                                    p.accent,
                                    p.bg_editor,
                                    cx,
                                    |a, cx| a.start_ios_sim_build(cx),
                                ))
                                .into_any_element()
                        } else {
                            div()
                                .flex()
                                .flex_row()
                                .gap_1p5()
                                .child(
                                    div()
                                        .id("ios-archive-disabled")
                                        .px_2()
                                        .py_1()
                                        .rounded_sm()
                                        .bg(p.bg_floating)
                                        .border_1()
                                        .border_color(p.border_subtle)
                                        .text_xs()
                                        .text_color(p.text_muted)
                                        .child("Build Archive (macOS)"),
                                )
                                .child(
                                    div()
                                        .id("ios-sim-build-disabled")
                                        .px_2()
                                        .py_1()
                                        .rounded_sm()
                                        .bg(p.bg_floating)
                                        .border_1()
                                        .border_color(p.border_subtle)
                                        .text_xs()
                                        .text_color(p.text_muted)
                                        .child("Build for Simulator (macOS)"),
                                )
                                .into_any_element()
                        }),
                ),
        )
        .child(if let Some((color, msg)) = capability_banner {
            div()
                .p_2()
                .rounded_sm()
                .bg(p.bg_panel)
                .border_1()
                .border_color(color)
                .text_xs()
                .text_color(color)
                .child(msg)
                .into_any_element()
        } else {
            div().into_any_element()
        })
        .child(
            // Project metadata + Config pills
            div()
                .flex()
                .flex_row()
                .gap_3()
                .child(
                    div()
                        .flex_1()
                        .p_3()
                        .rounded_md()
                        .bg(p.bg_panel)
                        .border_1()
                        .border_color(p.border)
                        .flex()
                        .flex_col()
                        .gap_1p5()
                        .child(
                            div()
                                .text_xs()
                                .text_color(p.text_primary)
                                .child("Detected iOS Project"),
                        )
                        .child(if let Some(proj) = &app.ios_project {
                            div()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .child(kv_row(
                                    "Workspace",
                                    proj.workspace_path
                                        .as_ref()
                                        .map(|w| w.display().to_string())
                                        .unwrap_or_else(|| "None".to_string()),
                                    p.text_secondary,
                                    p,
                                ))
                                .child(kv_row(
                                    "Project",
                                    proj.project_path
                                        .as_ref()
                                        .map(|w| w.display().to_string())
                                        .unwrap_or_else(|| "None".to_string()),
                                    p.text_secondary,
                                    p,
                                ))
                                .child(kv_row(
                                    "Package.swift",
                                    proj.package_swift_path
                                        .as_ref()
                                        .map(|w| w.display().to_string())
                                        .unwrap_or_else(|| "None".to_string()),
                                    p.text_secondary,
                                    p,
                                ))
                                .into_any_element()
                        } else {
                            div()
                                .text_xs()
                                .text_color(p.text_muted)
                                .child("No .xcworkspace, .xcodeproj, or Package.swift detected in the active project directory.")
                                .into_any_element()
                        }),
                )
                .child(
                    div()
                        .flex_1()
                        .p_3()
                        .rounded_md()
                        .bg(p.bg_panel)
                        .border_1()
                        .border_color(p.border)
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(
                            div()
                                .text_xs()
                                .text_color(p.text_primary)
                                .child("Scheme & Configuration"),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap_1p5()
                                .child(div().text_xs().text_color(p.text_muted).child("Config:"))
                                .children(["Debug", "Release"].into_iter().map(|cfg| {
                                    let active = app.ios_selected_config == cfg;
                                    let cfg_s = cfg.to_string();
                                    let cid = format!("ios-cfg-{cfg}");
                                    div()
                                        .id(SharedString::from(cid))
                                        .px_2()
                                        .py_0p5()
                                        .rounded_sm()
                                        .bg(if active { p.bg_active } else { p.bg_card })
                                        .border_1()
                                        .border_color(if active { p.accent } else { p.border })
                                        .text_xs()
                                        .text_color(if active {
                                            p.text_primary
                                        } else {
                                            p.text_secondary
                                        })
                                        .cursor_pointer()
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.select_ios_config(cfg_s.clone(), cx);
                                        }))
                                        .child(cfg)
                                })),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .flex_wrap()
                                .items_center()
                                .gap_1p5()
                                .child(div().text_xs().text_color(p.text_muted).child("Scheme:"))
                                .children(
                                    app.ios_project
                                        .as_ref()
                                        .map(|pr| pr.schemes.clone())
                                        .unwrap_or_default()
                                        .into_iter()
                                        .map(|scheme| {
                                            let is_sel = Some(&scheme) == app.ios_selected_scheme.as_ref();
                                            let s_click = scheme.clone();
                                            let sid = format!("ios-scheme-{scheme}");
                                            div()
                                                .id(SharedString::from(sid))
                                                .px_2()
                                                .py_0p5()
                                                .rounded_sm()
                                                .bg(if is_sel { p.bg_active } else { p.bg_card })
                                                .border_1()
                                                .border_color(if is_sel { p.accent } else { p.border })
                                                .text_xs()
                                                .text_color(if is_sel {
                                                    p.text_primary
                                                } else {
                                                    p.text_secondary
                                                })
                                                .cursor_pointer()
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.select_ios_scheme(s_click.clone(), cx);
                                                }))
                                                .child(scheme)
                                                .into_any_element()
                                        }),
                                ),
                        ),
                ),
        )
        .child(if let Some(art) = &app.ios_last_artifact {
            let size_mb = (art.size_bytes as f64) / (1024.0 * 1024.0);
            let is_sim_app = art.kind == IosArtifactKind::SimulatorApp;
            div()
                .p_3()
                .rounded_md()
                .bg(p.bg_panel)
                .border_1()
                .border_color(p.success)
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
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap_2()
                                .child(status_badge(art.kind.label(), p.success, p))
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(p.text_primary)
                                        .child(art.filename.clone()),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .gap_1p5()
                                .child(ide_btn("ios-art-open", "Open Folder", p, cx, |a, cx| {
                                    a.open_ios_artifact_folder(cx);
                                }))
                                .child(ide_btn("ios-art-copy", "Copy Path", p, cx, |a, cx| {
                                    a.copy_ios_artifact_path(cx);
                                }))
                                .child(if is_sim_app {
                                    ide_accent_btn(
                                        "ios-art-install",
                                        "Install on Simulator",
                                        p.accent,
                                        p.bg_editor,
                                        cx,
                                        |a, cx| a.install_ios_sim_app(cx),
                                    )
                                    .into_any_element()
                                } else {
                                    div().into_any_element()
                                }),
                        ),
                )
                .child(kv_row(
                    "Output Path",
                    art.path.display().to_string(),
                    p.text_secondary,
                    p,
                ))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .gap_4()
                        .text_xs()
                        .text_color(p.text_muted)
                        .child(format!("Scheme: {}", art.scheme))
                        .child(format!("Config: {}", art.configuration))
                        .child(format!("Size: {size_mb:.2} MB ({} bytes)", art.size_bytes))
                        .child(format!("Duration: {:.1}s", art.duration_ms as f64 / 1000.0)),
                )
                .into_any_element()
        } else {
            div().into_any_element()
        })
        .child(
            // Simulator list
            div()
                .flex_1()
                .p_3()
                .rounded_md()
                .bg(p.bg_panel)
                .border_1()
                .border_color(p.border)
                .flex()
                .flex_col()
                .gap_2()
                .overflow_hidden()
                .child(
                    div()
                        .text_xs()
                        .text_color(p.text_primary)
                        .child(format!("iOS Simulators ({})", app.ios_simulators.len())),
                )
                .children(if app.ios_simulators.is_empty() {
                    vec![
                        div()
                            .text_xs()
                            .text_color(p.text_muted)
                            .child(if can_build {
                                "No iOS simulators reported by xcrun simctl."
                            } else {
                                "Simulator discovery is available on macOS with Xcode installed."
                            })
                            .into_any_element(),
                    ]
                } else {
                    app.ios_simulators
                        .iter()
                        .take(16)
                        .map(|sim| {
                            let is_sel = Some(&sim.udid) == app.ios_selected_sim_udid.as_ref();
                            let udid = sim.udid.clone();
                            let sid = format!("ios-sim-{}", sim.udid);
                            let badge_color = if sim.is_booted() {
                                p.success
                            } else if sim.is_available {
                                p.text_secondary
                            } else {
                                p.text_muted
                            };
                            div()
                                .id(SharedString::from(sid))
                                .p_2()
                                .rounded_sm()
                                .bg(if is_sel { p.bg_active } else { p.bg_card })
                                .border_1()
                                .border_color(if is_sel { p.accent } else { p.border_subtle })
                                .cursor_pointer()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.select_ios_simulator(udid.clone(), cx);
                                }))
                                .flex()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .text_xs()
                                .child(format!("{} • {}", sim.name, sim.runtime))
                                .child(status_badge(sim.state.clone(), badge_color, p))
                                .into_any_element()
                        })
                        .collect()
                }),
        )
}
