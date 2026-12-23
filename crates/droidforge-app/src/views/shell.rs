//! Android Studio / IntelliJ IDEA style desktop IDE shell.
//!
//! Layout:
//! 1. Main Menu Bar: File | Edit | View | Navigate | Code | Build | Run | Tools | Window | Help
//! 2. Compact IDE Toolbar: Project | Run Config | Device | Run | Build | Search | SDK | Settings
//! 3. 3-Pane Split Workspace: Project Explorer | Full-Bleed Editor / Active View | Right Tool Window
//! 4. Bottom Tool Window Dock: Build | Logcat | Terminal | Problems | Event Log
//! 5. Status Bar: Project | Status | Build Target | Encoding | Cursor | ADB | Devices | Version

use droidforge_domain::{DeviceState, NavSection, OutputSeverity, ThemeMode};
use gpui::{
    Context, InteractiveElement, IntoElement, ParentElement, Render, SharedString,
    StatefulInteractiveElement, Styled, Window, div, prelude::FluentBuilder, px,
};

use crate::components::{
    empty_hint, file_type_badge, ide_accent_btn, ide_btn, kv_row, nav_item, section_kicker,
};
use crate::state::{BottomTab, DroidForgeApp, RightTab};
use crate::theme::{Palette, radius};
use crate::views::{
    ai_assistant, build, devices, inspector, live_studio, logcat, overview, projects, sdk,
    settings, setup,
};

impl Render for DroidForgeApp {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.palette();

        div()
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .bg(p.bg_app)
            .text_color(p.text_primary)
            .child(render_menu_bar(self, p, cx))
            .child(render_toolbar(self, p, cx))
            .child(
                div()
                    .flex_1()
                    .flex()
                    .flex_row()
                    .overflow_hidden()
                    .child(render_workspace_sidebar(self, p, cx))
                    .when_some(
                        if self.show_left_explorer && self.active_section == NavSection::Inspector {
                            Some(())
                        } else {
                            None
                        },
                        |this, _| this.child(render_project_explorer(self, p, cx)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .flex()
                            .flex_col()
                            .overflow_hidden()
                            .child(
                                div()
                                    .flex_1()
                                    .bg(p.bg_app)
                                    .overflow_hidden()
                                    .child(render_workspace(self, p, cx)),
                            )
                            .when_some(
                                if self.show_output_panel {
                                    Some(())
                                } else {
                                    None
                                },
                                |this, _| this.child(render_bottom_dock(self, p, cx)),
                            ),
                    )
                    .when_some(
                        if self.show_right_panel {
                            Some(())
                        } else {
                            None
                        },
                        |this, _| this.child(render_right_panel(self, p, cx)),
                    ),
            )
            .child(render_statusbar(self, p))
            .when_some(
                if self.show_command_palette {
                    Some(())
                } else {
                    None
                },
                |this, _| this.child(render_command_palette(self, p, cx)),
            )
    }
}

fn menu_item(
    id: &'static str,
    label: &'static str,
    p: Palette,
    cx: &mut Context<DroidForgeApp>,
    on_click: impl Fn(&mut DroidForgeApp, &mut Context<DroidForgeApp>) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .h(px(24.0))
        .px_2()
        .flex()
        .items_center()
        .rounded_sm()
        .hover(move |s| s.bg(p.bg_hover).text_color(p.text_primary))
        .text_xs()
        .text_color(p.text_secondary)
        .cursor_pointer()
        .on_click(cx.listener(move |this, _, _, cx| on_click(this, cx)))
        .child(label)
}

fn render_menu_bar(
    _app: &DroidForgeApp,
    p: Palette,
    cx: &mut Context<DroidForgeApp>,
) -> impl IntoElement {
    div()
        .h(px(24.0))
        .px_2()
        .flex()
        .flex_row()
        .items_center()
        .gap_0p5()
        .bg(p.bg_card)
        .border_b_1()
        .border_color(p.border)
        .child(
            div()
                .pr_2()
                .flex()
                .flex_row()
                .items_center()
                .gap_1p5()
                .child(
                    div()
                        .w(px(16.0))
                        .h(px(16.0))
                        .rounded_sm()
                        .bg(p.accent)
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_xs()
                        .text_color(p.bg_editor)
                        .child("D"),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(p.text_primary)
                        .child("DroidForge"),
                ),
        )
        .child(menu_item("mn-file", "File", p, cx, |t, cx| {
            t.open_project_dialog(cx);
        }))
        .child(menu_item("mn-edit", "Edit", p, cx, |t, cx| {
            t.navigate(NavSection::Inspector, cx);
        }))
        .child(menu_item("mn-view", "View", p, cx, |t, cx| {
            t.toggle_left_explorer(cx);
        }))
        .child(menu_item("mn-nav", "Navigate", p, cx, |t, cx| {
            t.toggle_command_palette(cx);
        }))
        .child(menu_item("mn-code", "Code", p, cx, |t, cx| {
            t.save_active_tab(cx);
        }))
        .child(menu_item("mn-build", "Build", p, cx, |t, cx| {
            t.navigate(NavSection::BuildManager, cx);
        }))
        .child(menu_item("mn-run", "Run", p, cx, |t, cx| {
            t.build_and_deploy(cx);
        }))
        .child(menu_item("mn-tools", "Tools", p, cx, |t, cx| {
            t.navigate(NavSection::Devices, cx);
        }))
        .child(menu_item("mn-win", "Window", p, cx, |t, cx| {
            t.toggle_right_panel(cx);
        }))
        .child(menu_item("mn-help", "Help", p, cx, |t, cx| {
            t.toggle_setup_view(cx);
        }))
}

fn flat_tb_item(
    id: &'static str,
    label: impl Into<String>,
    p: Palette,
    cx: &mut Context<DroidForgeApp>,
    on_click: impl Fn(&mut DroidForgeApp, &mut Context<DroidForgeApp>) + 'static,
) -> impl IntoElement {
    let label = label.into();
    div()
        .id(id)
        .h(px(24.0))
        .px_2()
        .flex()
        .items_center()
        .rounded_sm()
        .bg(p.bg_floating)
        .border_1()
        .border_color(p.border_subtle)
        .hover(move |s| s.bg(p.bg_hover).border_color(p.border))
        .text_xs()
        .text_color(p.text_primary)
        .cursor_pointer()
        .on_click(cx.listener(move |this, _, _, cx| on_click(this, cx)))
        .child(label)
}

fn render_toolbar(
    app: &DroidForgeApp,
    p: Palette,
    cx: &mut Context<DroidForgeApp>,
) -> impl IntoElement {
    let project_label = app
        .active_project()
        .map(|pr| pr.name.clone())
        .unwrap_or_else(|| "Open Project...".to_string());
    let device_label = app
        .selected_device_serial
        .as_deref()
        .and_then(|s| app.devices.iter().find(|d| d.serial == s))
        .map(|d| d.display_name())
        .or_else(|| app.devices.first().map(|d| d.display_name()))
        .unwrap_or_else(|| "No Device".to_string());
    let target_label = app.selected_build_target.label();
    let theme_label = match app.theme_mode {
        ThemeMode::Dark => "Light",
        ThemeMode::Light => "Dark",
    };

    div()
        .h(px(36.0))
        .px_2()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .bg(p.bg_toolbar)
        .border_b_1()
        .border_color(p.border)
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_1p5()
                .child(flat_tb_item("tb-proj", project_label, p, cx, |this, cx| {
                    this.navigate(NavSection::Projects, cx);
                }))
                .child(div().text_xs().text_color(p.border).child("/"))
                .child(flat_tb_item(
                    "tb-target",
                    target_label,
                    p,
                    cx,
                    |this, cx| {
                        this.cycle_build_target(cx);
                    },
                ))
                .child(div().text_xs().text_color(p.border).child("/"))
                .child(flat_tb_item(
                    "tb-device",
                    device_label,
                    p,
                    cx,
                    |this, cx| {
                        this.navigate(NavSection::Devices, cx);
                    },
                ))
                .child(ide_accent_btn(
                    "tb-run",
                    "Run",
                    p.success,
                    p.bg_app,
                    cx,
                    |this, cx| this.build_and_deploy(cx),
                ))
                .child(flat_tb_item("tb-build", "Build", p, cx, |this, cx| {
                    this.start_build(cx);
                }))
                .child(flat_tb_item("tb-mirror", "Mirror", p, cx, |this, cx| {
                    this.navigate(NavSection::LiveStudio, cx);
                })),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_1()
                .child(flat_tb_item("tb-editor", "Editor", p, cx, |this, cx| {
                    this.navigate(NavSection::Inspector, cx);
                }))
                .child(flat_tb_item("tb-search", "Search", p, cx, |this, cx| {
                    this.toggle_command_palette(cx);
                }))
                .child(flat_tb_item("tb-sdk", "SDK", p, cx, |this, cx| {
                    this.navigate(NavSection::SdkManager, cx);
                }))
                .child(flat_tb_item(
                    "tb-settings",
                    "Settings",
                    p,
                    cx,
                    |this, cx| {
                        this.navigate(NavSection::Settings, cx);
                    },
                ))
                .child(flat_tb_item("tb-theme", theme_label, p, cx, |this, cx| {
                    this.toggle_theme(cx);
                })),
        )
}

fn render_workspace_sidebar(
    app: &DroidForgeApp,
    p: Palette,
    cx: &mut Context<DroidForgeApp>,
) -> impl IntoElement {
    let active = app.active_section;
    let project_name = app
        .active_project()
        .map(|pr| pr.name.clone())
        .unwrap_or_else(|| "No project".to_string());
    let project_sub = app
        .active_project()
        .map(|pr| format!("{} • {} module(s)", pr.language.label(), pr.modules.len()))
        .unwrap_or_else(|| "Open or create a workspace".to_string());

    div()
        .w(px(212.0))
        .flex()
        .flex_col()
        .justify_between()
        .p_2()
        .bg(p.bg_sidebar)
        .border_r_1()
        .border_color(p.border_subtle)
        .child(
            div()
                .flex()
                .flex_col()
                .gap_0p5()
                .child(
                    div()
                        .px_2()
                        .py_1()
                        .child(section_kicker("Workspace", p.text_muted)),
                )
                .child(nav_item(
                    "nav-overview",
                    "◫",
                    "Overview",
                    active == NavSection::Overview,
                    p,
                    cx,
                    |t, cx| t.navigate(NavSection::Overview, cx),
                ))
                .child(nav_item(
                    "nav-projects",
                    "▤",
                    "Projects",
                    active == NavSection::Projects,
                    p,
                    cx,
                    |t, cx| t.navigate(NavSection::Projects, cx),
                ))
                .child(nav_item(
                    "nav-devices",
                    "▣",
                    "Devices",
                    active == NavSection::Devices,
                    p,
                    cx,
                    |t, cx| t.navigate(NavSection::Devices, cx),
                ))
                .child(nav_item(
                    "nav-logcat",
                    "⌁",
                    "Logcat",
                    active == NavSection::Logcat,
                    p,
                    cx,
                    |t, cx| t.navigate(NavSection::Logcat, cx),
                ))
                .child(nav_item(
                    "nav-builds",
                    "⚒",
                    "Builds",
                    active == NavSection::BuildManager,
                    p,
                    cx,
                    |t, cx| t.navigate(NavSection::BuildManager, cx),
                ))
                .child(nav_item(
                    "nav-ai",
                    "✦",
                    "AI Assistant",
                    active == NavSection::AiAssistant,
                    p,
                    cx,
                    |t, cx| t.navigate(NavSection::AiAssistant, cx),
                ))
                .child(
                    div()
                        .px_2()
                        .pt_3()
                        .pb_1()
                        .child(section_kicker("Project", p.text_muted)),
                )
                .child(nav_item(
                    "nav-editor",
                    "◈",
                    "Code Editor",
                    active == NavSection::Inspector,
                    p,
                    cx,
                    |t, cx| t.navigate(NavSection::Inspector, cx),
                ))
                .child(nav_item(
                    "nav-sdk",
                    "▧",
                    "SDK & Toolchain",
                    active == NavSection::SdkManager,
                    p,
                    cx,
                    |t, cx| t.navigate(NavSection::SdkManager, cx),
                ))
                .child(nav_item(
                    "nav-mirror",
                    "◉",
                    "Live Studio",
                    active == NavSection::LiveStudio,
                    p,
                    cx,
                    |t, cx| t.navigate(NavSection::LiveStudio, cx),
                ))
                .child(nav_item(
                    "nav-terminal",
                    "⌘",
                    "Terminal",
                    false,
                    p,
                    cx,
                    |t, cx| t.set_bottom_tab(BottomTab::Terminal, cx),
                )),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap_1()
                .pt_2()
                .border_t_1()
                .border_color(p.border_subtle)
                .child(
                    div()
                        .p_2()
                        .rounded(px(radius::MD))
                        .bg(p.bg_floating)
                        .border_1()
                        .border_color(p.border)
                        .flex()
                        .flex_col()
                        .gap_0p5()
                        .child(
                            div()
                                .text_xs()
                                .text_color(p.text_primary)
                                .child(project_name),
                        )
                        .child(div().text_xs().text_color(p.text_muted).child(project_sub)),
                )
                .child(nav_item(
                    "nav-settings",
                    "⚙",
                    "Settings",
                    active == NavSection::Settings,
                    p,
                    cx,
                    |t, cx| t.navigate(NavSection::Settings, cx),
                )),
        )
}

fn render_project_explorer(
    app: &DroidForgeApp,
    p: Palette,
    cx: &mut Context<DroidForgeApp>,
) -> impl IntoElement {
    let project_root = app.active_project().map(|pr| pr.root_path.clone());
    let project_name = app
        .active_project()
        .map(|pr| pr.name.clone())
        .unwrap_or_else(|| "Project".to_string());

    div()
        .w(px(app.sidebar_width))
        .flex()
        .flex_col()
        .bg(p.bg_sidebar)
        .border_r_1()
        .border_color(p.border)
        .child(
            div()
                .h(px(28.0))
                .px_2()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .border_b_1()
                .border_color(p.border)
                .child(div().text_xs().text_color(p.text_primary).child(project_name))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .gap_2()
                        .text_xs()
                        .text_color(p.text_muted)
                        .child(
                            div()
                                .id("exp-open")
                                .cursor_pointer()
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.open_project_dialog(cx);
                                }))
                                .child("Open"),
                        )
                        .child(
                            div()
                                .id("exp-narrow")
                                .cursor_pointer()
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.resize_sidebar(-24.0, cx);
                                }))
                                .child("−"),
                        )
                        .child(
                            div()
                                .id("exp-wide")
                                .cursor_pointer()
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.resize_sidebar(24.0, cx);
                                }))
                                .child("+"),
                        ),
                ),
        )
        .child(
            div()
                .flex_1()
                .p_1()
                .flex()
                .flex_col()
                .gap_0p5()
                .overflow_hidden()
                .children(if app.project_files.is_empty() {
                    vec![
                        empty_hint(
                            "No project loaded. Click Open above to open an Android Gradle directory.",
                            p,
                        )
                        .into_any_element(),
                    ]
                } else {
                    app.project_files
                        .iter()
                        .take(50)
                        .enumerate()
                        .map(|(i, path)| {
                            let (badge, badge_color) = file_type_badge(path, p);
                            let rel = project_root
                                .as_ref()
                                .and_then(|r| path.strip_prefix(r).ok())
                                .unwrap_or(path.as_path())
                                .to_string_lossy()
                                .to_string();
                            let path_owned = path.clone();
                            let is_open = app
                                .editor
                                .active_tab()
                                .map(|t| t.path == *path)
                                .unwrap_or(false);
                            div()
                                .id(SharedString::from(format!("sb-file-{i}")))
                                .px_1p5()
                                .py_0p5()
                                .rounded_sm()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap_1p5()
                                .bg(if is_open { p.bg_active } else { p.bg_sidebar })
                                .text_xs()
                                .cursor_pointer()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.open_project_file(path_owned.clone(), cx);
                                }))
                                .child(div().text_color(badge_color).child(badge))
                                .child(
                                    div()
                                        .text_color(if is_open {
                                            p.text_primary
                                        } else {
                                            p.text_secondary
                                        })
                                        .child(rel),
                                )
                                .into_any_element()
                        })
                        .collect()
                }),
        )
}

fn right_tab_btn(
    id: &'static str,
    label: &'static str,
    active: bool,
    p: Palette,
    cx: &mut Context<DroidForgeApp>,
    tab: RightTab,
) -> impl IntoElement {
    div()
        .id(id)
        .h(px(28.0))
        .px_2()
        .flex()
        .items_center()
        .border_b_1()
        .border_color(if active { p.accent } else { p.bg_card })
        .text_xs()
        .text_color(if active { p.text_primary } else { p.text_muted })
        .cursor_pointer()
        .on_click(cx.listener(move |this, _, _, cx| this.set_right_tab(tab, cx)))
        .child(label)
}

fn render_right_panel(
    app: &DroidForgeApp,
    p: Palette,
    cx: &mut Context<DroidForgeApp>,
) -> impl IntoElement {
    let rtab = app.right_tab;
    let online = app
        .devices
        .iter()
        .filter(|d| d.state == DeviceState::Online)
        .count();

    div()
        .w(px(256.0))
        .flex()
        .flex_col()
        .bg(p.bg_sidebar)
        .border_l_1()
        .border_color(p.border)
        .child(
            div()
                .h(px(28.0))
                .px_1()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .bg(p.bg_card)
                .border_b_1()
                .border_color(p.border)
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .gap_0p5()
                        .child(right_tab_btn(
                            "rt-gradle",
                            "Gradle",
                            rtab == RightTab::Gradle,
                            p,
                            cx,
                            RightTab::Gradle,
                        ))
                        .child(right_tab_btn(
                            "rt-device",
                            "Device",
                            rtab == RightTab::Device,
                            p,
                            cx,
                            RightTab::Device,
                        ))
                        .child(right_tab_btn(
                            "rt-ai",
                            "AI",
                            rtab == RightTab::Ai,
                            p,
                            cx,
                            RightTab::Ai,
                        )),
                )
                .child(
                    div()
                        .id("rt-close")
                        .px_1()
                        .text_xs()
                        .text_color(p.text_muted)
                        .cursor_pointer()
                        .on_click(cx.listener(|this, _, _, cx| this.toggle_right_panel(cx)))
                        .child("×"),
                ),
        )
        .child(
            div()
                .flex_1()
                .p_2()
                .flex()
                .flex_col()
                .gap_2()
                .overflow_hidden()
                .children(match rtab {
                    RightTab::Gradle => vec![
                        div()
                            .flex()
                            .flex_row()
                            .gap_1()
                            .child(ide_btn("rp-build", "Build", p, cx, |t, cx| {
                                t.start_build(cx)
                            }))
                            .child(ide_btn("rp-clean", "Clean", p, cx, |t, cx| {
                                t.clean_project(cx)
                            }))
                            .child(ide_btn("rp-test", "Test", p, cx, |t, cx| {
                                t.run_unit_tests(cx)
                            }))
                            .into_any_element(),
                        kv_row("Variant", app.selected_build_target.label(), p.accent, p)
                            .into_any_element(),
                        kv_row(
                            "Diagnostics",
                            format!("{}", app.build_diagnostics.len()),
                            if app.build_diagnostics.is_empty() {
                                p.text_secondary
                            } else {
                                p.warning
                            },
                            p,
                        )
                        .into_any_element(),
                        kv_row(
                            "Builds",
                            format!("{}", app.recent_builds.len()),
                            p.text_secondary,
                            p,
                        )
                        .into_any_element(),
                    ],
                    RightTab::Device => vec![
                        div()
                            .flex()
                            .flex_row()
                            .gap_1()
                            .child(ide_btn("rp-dev-ref", "Refresh", p, cx, |t, cx| {
                                t.refresh_devices(cx);
                            }))
                            .child(ide_btn("rp-live", "Live Studio", p, cx, |t, cx| {
                                t.navigate(NavSection::LiveStudio, cx);
                            }))
                            .into_any_element(),
                        kv_row(
                            "Connected",
                            format!("{}", app.devices.len()),
                            p.text_primary,
                            p,
                        )
                        .into_any_element(),
                        kv_row("Online", format!("{online}"), p.success, p).into_any_element(),
                        kv_row(
                            "Backend",
                            if app.settings.use_mock_adb_when_unavailable {
                                "Mock (Settings)"
                            } else {
                                "Real ADB"
                            },
                            if app.settings.use_mock_adb_when_unavailable {
                                p.warning
                            } else {
                                p.success
                            },
                            p,
                        )
                        .into_any_element(),
                    ],
                    RightTab::Ai => {
                        let active = app.active_ai_status();
                        let provider_name = active
                            .map(|s| s.config.name.clone())
                            .unwrap_or_else(|| app.ai_provider.label().to_string());
                        let model_name = active
                            .map(|s| s.config.default_model.clone())
                            .unwrap_or_else(|| app.ai_provider.default_model().to_string());
                        let key_status = match active {
                            Some(s) if s.config.kind.is_local() => ("Local", p.success),
                            Some(s) if s.has_api_key => ("Key configured", p.success),
                            _ => ("Key missing", p.warning),
                        };
                        vec![
                            kv_row("Provider", provider_name, p.accent, p).into_any_element(),
                            kv_row("Model", model_name, p.text_primary, p).into_any_element(),
                            kv_row("Credential", key_status.0, key_status.1, p).into_any_element(),
                            kv_row(
                                "Remote Consent",
                                if app.ai_remote_consent {
                                    "Granted"
                                } else {
                                    "Off"
                                },
                                if app.ai_remote_consent {
                                    p.success
                                } else {
                                    p.text_muted
                                },
                                p,
                            )
                            .into_any_element(),
                            div()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .child(ide_btn(
                                    "rp-ai-cfg",
                                    "Configure Providers",
                                    p,
                                    cx,
                                    |t, cx| {
                                        t.open_ai_provider_settings(cx);
                                    },
                                ))
                                .child(ide_btn(
                                    "rp-ai-err",
                                    "Explain Build Errors",
                                    p,
                                    cx,
                                    |t, cx| {
                                        t.navigate(NavSection::AiAssistant, cx);
                                        t.explain_build_errors(cx);
                                    },
                                ))
                                .child(ide_btn("rp-ai-cr", "Analyze Crash", p, cx, |t, cx| {
                                    t.navigate(NavSection::AiAssistant, cx);
                                    t.analyze_logcat_crash(cx);
                                }))
                                .into_any_element(),
                        ]
                    }
                }),
        )
}

fn render_workspace(
    app: &DroidForgeApp,
    p: Palette,
    cx: &mut Context<DroidForgeApp>,
) -> impl IntoElement {
    if app.show_setup {
        return div()
            .size_full()
            .p_3()
            .child(setup::render(app, p, cx))
            .into_any_element();
    }
    match app.active_section {
        NavSection::Inspector => inspector::render(app, p, cx).into_any_element(),
        NavSection::Overview => div()
            .size_full()
            .p_3()
            .child(overview::render(app, p, cx))
            .into_any_element(),
        NavSection::Projects => div()
            .size_full()
            .p_3()
            .child(projects::render(app, p, cx))
            .into_any_element(),
        NavSection::Devices => div()
            .size_full()
            .p_3()
            .child(devices::render(app, p, cx))
            .into_any_element(),
        NavSection::BuildManager => div()
            .size_full()
            .p_3()
            .child(build::render(app, p, cx))
            .into_any_element(),
        NavSection::Logcat => div()
            .size_full()
            .p_3()
            .child(logcat::render(app, p, cx))
            .into_any_element(),
        NavSection::LiveStudio => div()
            .size_full()
            .p_3()
            .child(live_studio::render(app, p, cx))
            .into_any_element(),
        NavSection::AiAssistant => div()
            .size_full()
            .p_3()
            .child(ai_assistant::render(app, p, cx))
            .into_any_element(),
        NavSection::SdkManager => div()
            .size_full()
            .p_3()
            .child(sdk::render(app, p, cx))
            .into_any_element(),
        NavSection::Settings => div()
            .size_full()
            .p_3()
            .child(settings::render(app, p, cx))
            .into_any_element(),
    }
}

fn dock_tab(
    id: &'static str,
    label: impl Into<String>,
    active: bool,
    p: Palette,
    cx: &mut Context<DroidForgeApp>,
    tab: BottomTab,
) -> impl IntoElement {
    let label = label.into();
    div()
        .id(id)
        .h(px(26.0))
        .px_2p5()
        .flex()
        .items_center()
        .border_b_1()
        .border_color(if active { p.accent } else { p.bg_card })
        .text_xs()
        .text_color(if active { p.text_primary } else { p.text_muted })
        .cursor_pointer()
        .on_click(cx.listener(move |this, _, _, cx| this.set_bottom_tab(tab, cx)))
        .child(label)
}

fn render_bottom_dock(
    app: &DroidForgeApp,
    p: Palette,
    cx: &mut Context<DroidForgeApp>,
) -> impl IntoElement {
    let tab = app.bottom_tab;
    let mut output_lines: Vec<_> = app.output_lines.iter().rev().take(25).cloned().collect();
    output_lines.reverse();
    let mut terminal_lines: Vec<String> = app
        .terminal_output
        .lines()
        .rev()
        .take(25)
        .map(ToString::to_string)
        .collect();
    terminal_lines.reverse();
    let mut log_lines: Vec<_> = app.logcat_entries.iter().rev().take(25).cloned().collect();
    log_lines.reverse();
    let problems = app
        .build_diagnostics
        .iter()
        .take(25)
        .cloned()
        .collect::<Vec<_>>();
    let terminal_active = app.terminal_active;

    div()
        .h(px(app.output_height))
        .flex()
        .flex_col()
        .bg(p.bg_panel)
        .border_t_1()
        .border_color(p.border)
        .child(
            div()
                .h(px(26.0))
                .px_2()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .bg(p.bg_card)
                .border_b_1()
                .border_color(p.border)
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .gap_0p5()
                        .child(dock_tab(
                            "dock-out",
                            "Build",
                            tab == BottomTab::Output,
                            p,
                            cx,
                            BottomTab::Output,
                        ))
                        .child(dock_tab(
                            "dock-lc",
                            "Logcat",
                            tab == BottomTab::Logcat,
                            p,
                            cx,
                            BottomTab::Logcat,
                        ))
                        .child(dock_tab(
                            "dock-term",
                            "Terminal",
                            tab == BottomTab::Terminal,
                            p,
                            cx,
                            BottomTab::Terminal,
                        ))
                        .child(dock_tab(
                            "dock-prob",
                            format!("Problems ({})", app.build_diagnostics.len()),
                            tab == BottomTab::Problems,
                            p,
                            cx,
                            BottomTab::Problems,
                        ))
                        .child(dock_tab(
                            "dock-evt",
                            "Event Log",
                            tab == BottomTab::EventLog,
                            p,
                            cx,
                            BottomTab::EventLog,
                        )),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .gap_2()
                        .text_xs()
                        .text_color(p.text_muted)
                        .children(if tab == BottomTab::Terminal {
                            let toggle = if terminal_active {
                                div()
                                    .id("term-stop")
                                    .cursor_pointer()
                                    .text_color(p.danger)
                                    .on_click(cx.listener(|this, _, _, cx| this.stop_terminal(cx)))
                                    .child("Stop")
                                    .into_any_element()
                            } else {
                                div()
                                    .id("term-start")
                                    .cursor_pointer()
                                    .text_color(p.success)
                                    .on_click(cx.listener(|this, _, _, cx| this.start_terminal(cx)))
                                    .child("Start")
                                    .into_any_element()
                            };
                            vec![
                                toggle,
                                div()
                                    .id("term-adb")
                                    .cursor_pointer()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.send_terminal_input("adb devices\n", cx);
                                    }))
                                    .child("adb devices")
                                    .into_any_element(),
                                div()
                                    .id("term-clr")
                                    .cursor_pointer()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.clear_terminal_output(cx);
                                    }))
                                    .child("Clear")
                                    .into_any_element(),
                            ]
                        } else {
                            vec![
                                div()
                                    .id("dock-clr")
                                    .cursor_pointer()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.clear_output(cx);
                                    }))
                                    .child("Clear")
                                    .into_any_element(),
                            ]
                        })
                        .child(
                            div()
                                .id("dock-shorter")
                                .cursor_pointer()
                                .on_click(
                                    cx.listener(|this, _, _, cx| this.resize_output(-30.0, cx)),
                                )
                                .child("−"),
                        )
                        .child(
                            div()
                                .id("dock-taller")
                                .cursor_pointer()
                                .on_click(
                                    cx.listener(|this, _, _, cx| this.resize_output(30.0, cx)),
                                )
                                .child("+"),
                        )
                        .child(
                            div()
                                .id("dock-hide")
                                .cursor_pointer()
                                .on_click(
                                    cx.listener(|this, _, _, cx| this.toggle_output_panel(cx)),
                                )
                                .child("×"),
                        ),
                ),
        )
        .child(
            div()
                .flex_1()
                .p_2()
                .flex()
                .flex_col()
                .gap_0p5()
                .overflow_hidden()
                .children(match tab {
                    BottomTab::Output | BottomTab::EventLog => output_lines
                        .into_iter()
                        .map(|entry| {
                            let color = match entry.severity {
                                OutputSeverity::Info => p.text_secondary,
                                OutputSeverity::Success => p.success,
                                OutputSeverity::Warn => p.warning,
                                OutputSeverity::Error => p.danger,
                            };
                            div()
                                .text_xs()
                                .text_color(color)
                                .child(format!(
                                    "[{}] [{}] {}",
                                    entry.timestamp.format("%H:%M:%S"),
                                    entry.source,
                                    entry.message
                                ))
                                .into_any_element()
                        })
                        .collect(),
                    BottomTab::Logcat => {
                        if log_lines.is_empty() {
                            vec![
                                empty_hint("No Logcat entries yet. Start streaming in Logcat.", p)
                                    .into_any_element(),
                            ]
                        } else {
                            log_lines
                                .into_iter()
                                .map(|e| {
                                    div()
                                        .text_xs()
                                        .text_color(if e.is_crash || e.is_anr {
                                            p.danger
                                        } else {
                                            p.text_secondary
                                        })
                                        .child(format!(
                                            "{} {} {}: {}",
                                            e.timestamp_raw,
                                            e.level.short(),
                                            e.tag,
                                            e.message
                                        ))
                                        .into_any_element()
                                })
                                .collect()
                        }
                    }
                    BottomTab::Terminal => {
                        if terminal_lines.is_empty() {
                            vec![
                                empty_hint(
                                    if terminal_active {
                                        "PTY shell running. Use quick actions or send input."
                                    } else {
                                        "Click Start to open the integrated PTY shell."
                                    },
                                    p,
                                )
                                .into_any_element(),
                            ]
                        } else {
                            terminal_lines
                                .into_iter()
                                .map(|line| {
                                    div()
                                        .text_xs()
                                        .text_color(p.text_primary)
                                        .child(line)
                                        .into_any_element()
                                })
                                .collect()
                        }
                    }
                    BottomTab::Problems => {
                        if problems.is_empty() {
                            vec![empty_hint("No build diagnostics reported.", p).into_any_element()]
                        } else {
                            problems
                                .into_iter()
                                .map(|d| {
                                    div()
                                        .text_xs()
                                        .text_color(p.warning)
                                        .child(format!("{:?}: {}", d.severity, d.message))
                                        .into_any_element()
                                })
                                .collect()
                        }
                    }
                }),
        )
}

fn render_statusbar(app: &DroidForgeApp, p: Palette) -> impl IntoElement {
    let adb_label = match &app.readiness {
        Some(r) if r.using_mock_backend => "ADB: Mock (Settings)",
        Some(r) if r.adb.available => "ADB: Ready",
        Some(_) => "ADB: Missing",
        None => "ADB: Probing",
    };
    let editor_info = app
        .editor
        .active_tab()
        .map(|t| {
            let (ln, col) = t.cursor_line_col();
            format!("{}  Ln {ln}, Col {col}  UTF-8", t.language.label())
        })
        .unwrap_or_else(|| "UTF-8".to_string());

    div()
        .h(px(22.0))
        .px_2()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .bg(p.bg_statusbar)
        .border_t_1()
        .border_color(p.border)
        .text_xs()
        .text_color(p.text_secondary)
        .child(app.status_message.clone())
        .child(
            div()
                .flex()
                .flex_row()
                .gap_3()
                .child(editor_info)
                .child(adb_label)
                .child(format!("Devices: {}", app.devices.len()))
                .child(format!("v{}", env!("CARGO_PKG_VERSION"))),
        )
}

fn render_command_palette(
    _app: &DroidForgeApp,
    p: Palette,
    cx: &mut Context<DroidForgeApp>,
) -> impl IntoElement {
    let quick_actions: Vec<(&'static str, &'static str, &'static str, &'static str)> = vec![
        ("pal-act-apk", "⚒", "Build Debug APK", "Enter"),
        (
            "pal-act-aab",
            "▤",
            "Open Build Manager (APK / AAB / iOS)",
            "Ctrl+Shift+B",
        ),
        (
            "pal-act-run",
            "▶",
            "Build & Deploy to Selected Device",
            "Ctrl+R",
        ),
        ("pal-act-dev", "▣", "Open Device Manager", "Ctrl+D"),
        ("pal-act-lc", "⌁", "Open Logcat", "Ctrl+L"),
        ("pal-act-ai", "✦", "Open AI Assistant", "Ctrl+I"),
    ];

    div()
        .absolute()
        .top(px(0.0))
        .left(px(0.0))
        .size_full()
        .flex()
        .items_center()
        .justify_center()
        .child(
            div()
                .w(px(620.0))
                .rounded(px(radius::CARD))
                .bg(p.bg_panel)
                .border_1()
                .border_color(p.accent)
                .flex()
                .flex_col()
                .overflow_hidden()
                .child(
                    div()
                        .h(px(44.0))
                        .px_4()
                        .bg(p.bg_sidebar)
                        .border_b_1()
                        .border_color(p.border)
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_sm()
                                .text_color(p.text_primary)
                                .child("Command Palette"),
                        )
                        .child(
                            div()
                                .id("palette-close")
                                .px_2()
                                .py_0p5()
                                .rounded(px(radius::SM))
                                .bg(p.bg_floating)
                                .text_xs()
                                .text_color(p.text_muted)
                                .cursor_pointer()
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.toggle_command_palette(cx);
                                }))
                                .child("ESC"),
                        ),
                )
                .child(
                    div()
                        .p_3()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .px_2()
                                .child(section_kicker("Build & Run", p.text_muted)),
                        )
                        .children(
                            quick_actions
                                .into_iter()
                                .map(|(id, glyph, label, shortcut)| {
                                    div()
                                        .id(id)
                                        .h(px(32.0))
                                        .px_2p5()
                                        .rounded(px(radius::CONTROL))
                                        .hover(move |s| s.bg(p.bg_active))
                                        .cursor_pointer()
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.show_command_palette = false;
                                            match id {
                                                "pal-act-apk" => this.start_build(cx),
                                                "pal-act-aab" => {
                                                    this.navigate(NavSection::BuildManager, cx)
                                                }
                                                "pal-act-run" => this.build_and_deploy(cx),
                                                "pal-act-dev" => {
                                                    this.navigate(NavSection::Devices, cx)
                                                }
                                                "pal-act-lc" => {
                                                    this.navigate(NavSection::Logcat, cx)
                                                }
                                                "pal-act-ai" => {
                                                    this.navigate(NavSection::AiAssistant, cx)
                                                }
                                                _ => {}
                                            }
                                        }))
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .justify_between()
                                        .text_xs()
                                        .child(
                                            div()
                                                .flex()
                                                .flex_row()
                                                .items_center()
                                                .gap_2()
                                                .child(div().text_color(p.accent).child(glyph))
                                                .child(
                                                    div().text_color(p.text_primary).child(label),
                                                ),
                                        )
                                        .child(div().text_color(p.text_muted).child(shortcut))
                                }),
                        )
                        .child(
                            div()
                                .px_2()
                                .pt_2()
                                .child(section_kicker("Navigate", p.text_muted)),
                        )
                        .children(NavSection::ALL.into_iter().map(|section| {
                            let pid =
                                format!("pal-{}", section.label().to_lowercase().replace(' ', "-"));
                            div()
                                .id(SharedString::from(pid))
                                .h(px(26.0))
                                .px_2p5()
                                .rounded(px(radius::SM))
                                .hover(move |s| s.bg(p.bg_active))
                                .text_xs()
                                .text_color(p.text_secondary)
                                .cursor_pointer()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.navigate(section, cx);
                                }))
                                .flex()
                                .items_center()
                                .child(section.label())
                        })),
                ),
        )
}
