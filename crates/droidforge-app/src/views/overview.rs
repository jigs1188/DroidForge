//! Android Studio-inspired Welcome & Landing Window for DroidForge.
//!
//! Full-bleed Studio Welcome experience with:
//! - Left Studio Rail (Projects, New Project, Customize, Learn & Prompts)
//! - Searchable Recent Projects with deterministic 2-letter monograms & 1-click Open in Editor
//! - Interactive Android Studio "New Project" Wizard wired to `AppCommand::CreateProject`
//! - Live ADB / Android SDK / JDK / scrcpy / SQLite environment readiness telemetry

use droidforge_domain::{DeviceState, NavSection, ThemeMode};
use gpui::{
    Context, FontWeight, InteractiveElement, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, div, px,
};

use crate::components::{
    droid_forge_mark, ide_accent_btn, ide_btn, keycap, project_monogram, status_badge,
    studio_input_box,
};
use crate::state::{DroidForgeApp, FormField, ProjectTemplate, WelcomeTab};
use crate::theme::{Palette, font, radius};

pub fn render(
    app: &DroidForgeApp,
    p: Palette,
    cx: &mut Context<DroidForgeApp>,
) -> impl IntoElement {
    div()
        .size_full()
        .bg(p.bg_app)
        .font_family(font::UI)
        .flex()
        .flex_row()
        .overflow_hidden()
        .child(render_welcome_rail(app, p, cx))
        .child(
            div()
                .flex_1()
                .bg(p.bg_editor)
                .flex()
                .flex_col()
                .overflow_hidden()
                .child(match app.welcome_tab {
                    WelcomeTab::Projects => render_projects_stage(app, p, cx).into_any_element(),
                    WelcomeTab::NewProject => {
                        render_new_project_wizard(app, p, cx).into_any_element()
                    }
                    WelcomeTab::Customize => render_customize_stage(app, p, cx).into_any_element(),
                    WelcomeTab::Learn => render_learn_stage(app, p, cx).into_any_element(),
                }),
        )
}

fn render_welcome_rail(
    app: &DroidForgeApp,
    p: Palette,
    cx: &mut Context<DroidForgeApp>,
) -> impl IntoElement {
    let online_count = app
        .devices
        .iter()
        .filter(|d| d.state == DeviceState::Online)
        .count();
    let (adb_ok, sdk_ok) = match &app.readiness {
        Some(r) => (r.adb.available, r.sdk.sdk_root.is_some()),
        None => (false, false),
    };

    div()
        .w(px(248.0))
        .h_full()
        .p_4()
        .bg(p.bg_sidebar)
        .border_r_1()
        .border_color(p.border)
        .flex()
        .flex_col()
        .justify_between()
        .child(
            div()
                .flex()
                .flex_col()
                .gap_4()
                .child(
                    div()
                        .pb_3()
                        .border_b_1()
                        .border_color(p.border_subtle)
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_2p5()
                        .child(droid_forge_mark(34.0, p))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .child(
                                    div()
                                        .font_weight(FontWeight::BOLD)
                                        .text_sm()
                                        .text_color(p.text_primary)
                                        .child("DroidForge"),
                                )
                                .child(
                                    div()
                                        .font_family(font::MONO)
                                        .text_size(px(10.5))
                                        .text_color(p.text_muted)
                                        .child(format!(
                                            "Android IDE · v{}",
                                            env!("CARGO_PKG_VERSION")
                                        )),
                                ),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(rail_nav_item(
                            "wl-nav-projects",
                            "PR",
                            "Projects",
                            Some(format!("{}", app.projects.len())),
                            app.welcome_tab == WelcomeTab::Projects,
                            p.accent,
                            p,
                            cx,
                            |this, cx| this.set_welcome_tab(WelcomeTab::Projects, cx),
                        ))
                        .child(rail_nav_item(
                            "wl-nav-new",
                            "NP",
                            "New Project",
                            None,
                            app.welcome_tab == WelcomeTab::NewProject,
                            p.android,
                            p,
                            cx,
                            |this, cx| this.open_new_project_wizard(cx),
                        ))
                        .child(rail_nav_item(
                            "wl-nav-custom",
                            "TH",
                            "Customize",
                            None,
                            app.welcome_tab == WelcomeTab::Customize,
                            p.purple,
                            p,
                            cx,
                            |this, cx| this.set_welcome_tab(WelcomeTab::Customize, cx),
                        ))
                        .child(rail_nav_item(
                            "wl-nav-learn",
                            "AI",
                            "Learn & Prompts",
                            None,
                            app.welcome_tab == WelcomeTab::Learn,
                            p.cyan,
                            p,
                            cx,
                            |this, cx| this.set_welcome_tab(WelcomeTab::Learn, cx),
                        )),
                )
                .child(
                    div()
                        .pt_2()
                        .border_t_1()
                        .border_color(p.border_subtle)
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(rail_action_link(
                            "wl-go-sdk",
                            "SDK & AVD Manager",
                            p,
                            cx,
                            |this, cx| this.navigate(NavSection::SdkManager, cx),
                        ))
                        .child(rail_action_link(
                            "wl-go-dev",
                            "Device Manager",
                            p,
                            cx,
                            |this, cx| this.navigate(NavSection::Devices, cx),
                        ))
                        .child(rail_action_link(
                            "wl-go-ai",
                            "AI Assistant Studio",
                            p,
                            cx,
                            |this, cx| this.navigate(NavSection::AiAssistant, cx),
                        )),
                ),
        )
        .child(
            div()
                .p_3()
                .rounded(px(radius::MD))
                .bg(p.bg_panel)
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
                        .child("Environment Health"),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(health_line(
                            "ADB Bridge",
                            if adb_ok { "Ready" } else { "Missing" },
                            adb_ok,
                            p,
                        ))
                        .child(health_line(
                            "Android SDK",
                            if sdk_ok { "Detected" } else { "Not set" },
                            sdk_ok,
                            p,
                        ))
                        .child(health_line(
                            "Devices Online",
                            &format!("{online_count}"),
                            online_count > 0,
                            p,
                        )),
                )
                .child(
                    div()
                        .pt_1()
                        .flex()
                        .flex_col()
                        .gap_1p5()
                        .child(ide_btn(
                            "wl-setup-check",
                            "Run Setup Diagnostics",
                            p,
                            cx,
                            |this, cx| this.toggle_setup_view(cx),
                        ))
                        .child(ide_accent_btn(
                            "wl-enter-ide",
                            "Open IDE Workspace",
                            p.accent,
                            p.bg_editor,
                            cx,
                            |this, cx| this.navigate(NavSection::Inspector, cx),
                        )),
                ),
        )
}

#[allow(clippy::too_many_arguments)]
fn rail_nav_item(
    id: &'static str,
    code: &'static str,
    label: &'static str,
    badge: Option<String>,
    active: bool,
    tint: gpui::Hsla,
    p: Palette,
    cx: &mut Context<DroidForgeApp>,
    on_click: impl Fn(&mut DroidForgeApp, &mut Context<DroidForgeApp>) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .h(px(34.0))
        .px_2p5()
        .rounded(px(radius::SM))
        .bg(if active { p.bg_active } else { p.bg_sidebar })
        .border_1()
        .border_color(if active { p.accent } else { p.bg_sidebar })
        .hover(move |s| s.bg(if active { p.bg_active } else { p.bg_hover }))
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .cursor_pointer()
        .on_click(cx.listener(move |this, _, _, cx| on_click(this, cx)))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .w(px(20.0))
                        .h(px(20.0))
                        .rounded(px(4.0))
                        .bg(p.bg_floating)
                        .flex()
                        .items_center()
                        .justify_center()
                        .font_family(font::MONO)
                        .text_size(px(9.5))
                        .text_color(if active { tint } else { p.text_secondary })
                        .child(code),
                )
                .child(
                    div()
                        .font_weight(if active {
                            FontWeight::SEMIBOLD
                        } else {
                            FontWeight::MEDIUM
                        })
                        .text_xs()
                        .text_color(if active {
                            p.text_primary
                        } else {
                            p.text_secondary
                        })
                        .child(label),
                ),
        )
        .children(badge.map(|b| {
            div()
                .px_1p5()
                .py_0p5()
                .rounded_full()
                .bg(p.bg_floating)
                .font_family(font::MONO)
                .text_size(px(10.0))
                .text_color(p.text_muted)
                .child(b)
        }))
}

fn rail_action_link(
    id: &'static str,
    label: &'static str,
    p: Palette,
    cx: &mut Context<DroidForgeApp>,
    on_click: impl Fn(&mut DroidForgeApp, &mut Context<DroidForgeApp>) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .h(px(28.0))
        .px_2p5()
        .rounded(px(radius::SM))
        .hover(move |s| s.bg(p.bg_hover).text_color(p.text_primary))
        .flex()
        .items_center()
        .text_xs()
        .text_color(p.text_secondary)
        .cursor_pointer()
        .on_click(cx.listener(move |this, _, _, cx| on_click(this, cx)))
        .child(label)
}

fn health_line(label: &'static str, val: &str, ok: bool, p: Palette) -> impl IntoElement {
    div()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .text_xs()
        .child(div().text_color(p.text_secondary).child(label))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_1()
                .child(div().w(px(6.0)).h(px(6.0)).rounded_full().bg(if ok {
                    p.android
                } else {
                    p.warning
                }))
                .child(
                    div()
                        .font_family(font::MONO)
                        .text_size(px(10.5))
                        .text_color(if ok { p.text_primary } else { p.warning })
                        .child(val.to_string()),
                ),
        )
}

fn render_projects_stage(
    app: &DroidForgeApp,
    p: Palette,
    cx: &mut Context<DroidForgeApp>,
) -> impl IntoElement {
    let query = app.project_search_query.trim().to_lowercase();
    let filtered_projects: Vec<_> = app
        .projects
        .iter()
        .filter(|pr| {
            if query.is_empty() {
                true
            } else {
                pr.name.to_lowercase().contains(&query)
                    || pr
                        .application_id
                        .as_deref()
                        .unwrap_or_default()
                        .to_lowercase()
                        .contains(&query)
                    || pr
                        .root_path
                        .display()
                        .to_string()
                        .to_lowercase()
                        .contains(&query)
            }
        })
        .collect();

    let (adb_badge, adb_color, sdk_badge, sdk_color, scrcpy_badge, scrcpy_color, mock_banner) =
        match &app.readiness {
            Some(r) => (
                if r.adb.available {
                    format!("ADB {}", r.adb.version.as_deref().unwrap_or("Ready"))
                } else {
                    "ADB Missing".to_string()
                },
                if r.adb.available {
                    p.android
                } else {
                    p.warning
                },
                if r.sdk.sdk_root.is_some() {
                    format!("{} SDK Platform(s)", r.sdk.installed_platforms.len())
                } else {
                    "SDK Not Set".to_string()
                },
                if r.sdk.sdk_root.is_some() {
                    p.android
                } else {
                    p.warning
                },
                if r.scrcpy_available {
                    "scrcpy Ready".to_string()
                } else {
                    "scrcpy Optional".to_string()
                },
                if r.scrcpy_available {
                    p.cyan
                } else {
                    p.text_muted
                },
                r.using_mock_backend,
            ),
            None => (
                "Probing ADB...".to_string(),
                p.text_muted,
                "Probing SDK...".to_string(),
                p.text_muted,
                "Checking scrcpy...".to_string(),
                p.text_muted,
                false,
            ),
        };

    div()
        .size_full()
        .p_6()
        .flex()
        .flex_col()
        .gap_5()
        .overflow_hidden()
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap_4()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .font_weight(FontWeight::BOLD)
                                .text_size(px(24.0))
                                .text_color(p.text_primary)
                                .child("Welcome to DroidForge"),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(p.text_secondary)
                                .child("Pure-Rust Android Studio — open a Gradle project, scaffold an app, or run directly on USB/AVD devices."),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(ide_accent_btn(
                            "wl-btn-new",
                            "+ New Project",
                            p.android,
                            p.bg_app,
                            cx,
                            |this, cx| this.open_new_project_wizard(cx),
                        ))
                        .child(ide_btn(
                            "wl-btn-open",
                            "Open...",
                            p,
                            cx,
                            |this, cx| this.open_project_dialog(cx),
                        ))
                        .child(ide_btn(
                            "wl-btn-editor",
                            "Open Editor",
                            p,
                            cx,
                            |this, cx| this.navigate(NavSection::Inspector, cx),
                        )),
                ),
        )
        .children(mock_banner.then(|| {
            div()
                .px_3()
                .py_1p5()
                .rounded(px(radius::SM))
                .bg(p.bg_panel)
                .border_1()
                .border_color(p.warning)
                .text_xs()
                .text_color(p.warning)
                .child("Mock ADB backend active — devices shown are synthetic development fixtures.")
        }))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .child(div().flex_1().child(studio_input_box(
                    "wl-search-projects",
                    &app.project_search_query,
                    "Search projects by name, package ID, or directory...",
                    app.active_form_field == Some(FormField::WelcomeProjectSearch),
                    p,
                    cx,
                    FormField::WelcomeProjectSearch,
                )))
                .child(ide_btn("wl-refresh-adb", "Refresh ADB", p, cx, |this, cx| {
                    this.refresh_devices(cx);
                }))
                .child(
                    div()
                        .id("wl-search-everywhere")
                        .h(px(32.0))
                        .px_2p5()
                        .rounded(px(radius::SM))
                        .bg(p.bg_panel)
                        .border_1()
                        .border_color(p.border)
                        .hover(move |s| s.bg(p.bg_hover))
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_1p5()
                        .cursor_pointer()
                        .on_click(cx.listener(|this, _, _, cx| this.toggle_command_palette(cx)))
                        .child(
                            div()
                                .text_xs()
                                .text_color(p.text_secondary)
                                .child("Search Everywhere"),
                        )
                        .child(keycap("Ctrl+K", p)),
                ),
        )
        .child(
            div()
                .flex_1()
                .rounded(px(radius::CARD))
                .bg(p.bg_sidebar)
                .border_1()
                .border_color(p.border)
                .flex()
                .flex_col()
                .overflow_hidden()
                .child(
                    div()
                        .px_4()
                        .py_2p5()
                        .bg(p.bg_panel)
                        .border_b_1()
                        .border_color(p.border)
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_xs()
                                .text_color(p.text_primary)
                                .child(format!("Recent Projects ({})", filtered_projects.len())),
                        )
                        .child(
                            div()
                                .font_family(font::MONO)
                                .text_size(px(10.5))
                                .text_color(p.text_muted)
                                .child("Click any project to open in Editor"),
                        ),
                )
                .child(
                    div()
                        .flex_1()
                        .p_2()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .overflow_hidden()
                        .children(if app.projects.is_empty() {
                            vec![
                                div()
                                    .size_full()
                                    .flex()
                                    .flex_col()
                                    .items_center()
                                    .justify_center()
                                    .gap_3()
                                    .p_6()
                                    .child(droid_forge_mark(48.0, p))
                                    .child(
                                        div()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_base()
                                            .text_color(p.text_primary)
                                            .child("Start a new Android project or open an existing Gradle workspace"),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(p.text_secondary)
                                            .child("Scaffolds settings.gradle.kts, app/build.gradle.kts, AndroidManifest.xml, and MainActivity.kt in milliseconds."),
                                    )
                                    .child(
                                        div()
                                            .pt_1()
                                            .flex()
                                            .flex_row()
                                            .gap_2()
                                            .child(ide_accent_btn(
                                                "wl-empty-new",
                                                "Create Android Project",
                                                p.android,
                                                p.bg_app,
                                                cx,
                                                |this, cx| this.open_new_project_wizard(cx),
                                            ))
                                            .child(ide_btn(
                                                "wl-empty-open",
                                                "Open Existing Folder...",
                                                p,
                                                cx,
                                                |this, cx| this.open_project_dialog(cx),
                                            ))
                                            .child(ide_btn(
                                                "wl-empty-mock",
                                                "Toggle Mock ADB",
                                                p,
                                                cx,
                                                |this, cx| this.toggle_mock_adb(cx),
                                            )),
                                    )
                                    .into_any_element(),
                            ]
                        } else if filtered_projects.is_empty() {
                            vec![
                                div()
                                    .p_6()
                                    .text_xs()
                                    .text_color(p.text_muted)
                                    .child("No projects match your search filter.")
                                    .into_any_element(),
                            ]
                        } else {
                            filtered_projects
                                .into_iter()
                                .take(8)
                                .map(|proj| {
                                    let id = proj.id;
                                    let is_selected = app.selected_project_id == Some(id);
                                    let pkg = proj
                                        .application_id
                                        .clone()
                                        .unwrap_or_else(|| "Android Gradle".to_string());
                                    let api_tag = proj
                                        .target_sdk
                                        .or(proj.compile_sdk)
                                        .map(|v| format!("API {v}"))
                                        .unwrap_or_else(|| "Gradle".to_string());

                                    div()
                                        .id(SharedString::from(format!("wl-proj-{id}")))
                                        .px_3()
                                        .py_2p5()
                                        .rounded(px(radius::SM))
                                        .bg(if is_selected {
                                            p.bg_active
                                        } else {
                                            p.bg_sidebar
                                        })
                                        .border_1()
                                        .border_color(if is_selected {
                                            p.accent
                                        } else {
                                            p.border_subtle
                                        })
                                        .hover(move |s| {
                                            s.bg(if is_selected {
                                                p.bg_active
                                            } else {
                                                p.bg_hover
                                            })
                                        })
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .justify_between()
                                        .gap_3()
                                        .cursor_pointer()
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.open_project_in_editor(id, cx);
                                        }))
                                        .child(
                                            div()
                                                .flex()
                                                .flex_row()
                                                .items_center()
                                                .gap_3()
                                                .child(project_monogram(&proj.name, 34.0, p))
                                                .child(
                                                    div()
                                                        .flex()
                                                        .flex_col()
                                                        .gap_0p5()
                                                        .child(
                                                            div()
                                                                .flex()
                                                                .flex_row()
                                                                .items_center()
                                                                .gap_2()
                                                                .child(
                                                                    div()
                                                                        .font_weight(
                                                                            FontWeight::SEMIBOLD,
                                                                        )
                                                                        .text_xs()
                                                                        .text_color(p.text_primary)
                                                                        .child(proj.name.clone()),
                                                                )
                                                                .child(
                                                                    div()
                                                                        .font_family(font::MONO)
                                                                        .text_size(px(10.5))
                                                                        .text_color(p.cyan)
                                                                        .child(pkg),
                                                                ),
                                                        )
                                                        .child(
                                                            div()
                                                                .font_family(font::MONO)
                                                                .text_size(px(10.5))
                                                                .text_color(p.text_muted)
                                                                .child(
                                                                    proj.root_path
                                                                        .display()
                                                                        .to_string(),
                                                                ),
                                                        ),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .flex()
                                                .flex_row()
                                                .items_center()
                                                .gap_2()
                                                .child(
                                                    div()
                                                        .px_2()
                                                        .py_0p5()
                                                        .rounded(px(4.0))
                                                        .bg(p.bg_floating)
                                                        .font_family(font::MONO)
                                                        .text_size(px(10.0))
                                                        .text_color(p.purple)
                                                        .child(proj.language.label()),
                                                )
                                                .child(
                                                    div()
                                                        .px_2()
                                                        .py_0p5()
                                                        .rounded(px(4.0))
                                                        .bg(p.bg_floating)
                                                        .font_family(font::MONO)
                                                        .text_size(px(10.0))
                                                        .text_color(p.android)
                                                        .child(api_tag),
                                                )
                                                .child(ide_btn(
                                                    SharedString::from(format!("wl-open-{id}")),
                                                    "Open",
                                                    p,
                                                    cx,
                                                    move |this, cx| {
                                                        this.open_project_in_editor(id, cx);
                                                    },
                                                )),
                                        )
                                        .into_any_element()
                                })
                                .collect()
                        }),
                ),
        )
        .child(
            div()
                .pt_2()
                .border_t_1()
                .border_color(p.border_subtle)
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
                        .child(status_badge(adb_badge, adb_color, p))
                        .child(status_badge(sdk_badge, sdk_color, p))
                        .child(status_badge(scrcpy_badge, scrcpy_color, p)),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_1p5()
                        .child(ide_btn("wl-quick-build", "Builds", p, cx, |this, cx| {
                            this.navigate(NavSection::BuildManager, cx);
                        }))
                        .child(ide_btn("wl-quick-logcat", "Logcat", p, cx, |this, cx| {
                            this.navigate(NavSection::Logcat, cx);
                        }))
                        .child(ide_btn(
                            "wl-quick-mirror",
                            "Live Mirror",
                            p,
                            cx,
                            |this, cx| this.navigate(NavSection::LiveStudio, cx),
                        ))
                        .child(ide_btn("wl-quick-ai", "AI Studio", p, cx, |this, cx| {
                            this.navigate(NavSection::AiAssistant, cx);
                        })),
                ),
        )
}

fn render_new_project_wizard(
    app: &DroidForgeApp,
    p: Palette,
    cx: &mut Context<DroidForgeApp>,
) -> impl IntoElement {
    let sdk_levels: [(u32, &'static str); 6] = [
        (24, "API 24 · Nougat"),
        (26, "API 26 · Oreo"),
        (29, "API 29 · Android 10"),
        (31, "API 31 · Android 12"),
        (34, "API 34 · Android 14"),
        (35, "API 35 · Android 15"),
    ];

    div()
        .size_full()
        .p_6()
        .flex()
        .flex_col()
        .gap_4()
        .overflow_hidden()
        .child(
            div()
                .pb_3()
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
                        .child(
                            div()
                                .font_weight(FontWeight::BOLD)
                                .text_size(px(20.0))
                                .text_color(p.text_primary)
                                .child("New Android Project"),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(p.text_secondary)
                                .child("Select a Phone & Tablet template and configure your Gradle application module."),
                        ),
                )
                .child(ide_btn("np-back", "Back to Projects", p, cx, |this, cx| {
                    this.set_welcome_tab(WelcomeTab::Projects, cx);
                })),
        )
        .child(
            div()
                .flex_1()
                .flex()
                .flex_row()
                .gap_5()
                .overflow_hidden()
                .child(
                    div()
                        .w(px(340.0))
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
                                .px_1()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_xs()
                                .text_color(p.text_primary)
                                .child("Phone & Tablet Templates"),
                        )
                        .children(ProjectTemplate::ALL.into_iter().map(|tpl| {
                            let active = app.new_proj_template == tpl;
                            let tid = format!("np-tpl-{tpl:?}");
                            div()
                                .id(SharedString::from(tid))
                                .p_2p5()
                                .rounded(px(radius::SM))
                                .bg(if active { p.bg_active } else { p.bg_panel })
                                .border_1()
                                .border_color(if active { p.accent } else { p.border })
                                .hover(move |s| {
                                    s.bg(if active { p.bg_active } else { p.bg_hover })
                                })
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap_3()
                                .cursor_pointer()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.set_new_proj_template(tpl, cx);
                                }))
                                .child(template_wireframe(tpl, active, p))
                                .child(
                                    div()
                                        .flex_1()
                                        .flex()
                                        .flex_col()
                                        .gap_0p5()
                                        .child(
                                            div()
                                                .flex()
                                                .flex_row()
                                                .items_center()
                                                .justify_between()
                                                .child(
                                                    div()
                                                        .font_weight(FontWeight::SEMIBOLD)
                                                        .text_xs()
                                                        .text_color(p.text_primary)
                                                        .child(tpl.label()),
                                                )
                                                .child(
                                                    div()
                                                        .font_family(font::MONO)
                                                        .text_size(px(9.0))
                                                        .text_color(p.android)
                                                        .child(tpl.badge()),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(11.0))
                                                .text_color(p.text_secondary)
                                                .child(tpl.description()),
                                        ),
                                )
                        })),
                )
                .child(
                    div()
                        .flex_1()
                        .p_4()
                        .rounded(px(radius::CARD))
                        .bg(p.bg_sidebar)
                        .border_1()
                        .border_color(p.border)
                        .flex()
                        .flex_col()
                        .justify_between()
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_3()
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap_1()
                                        .child(field_label("Name", p))
                                        .child(studio_input_box(
                                            "np-name",
                                            &app.new_proj_name,
                                            "MyApplication",
                                            app.active_form_field == Some(FormField::NewProjectName),
                                            p,
                                            cx,
                                            FormField::NewProjectName,
                                        )),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap_1()
                                        .child(field_label("Package name", p))
                                        .child(studio_input_box(
                                            "np-package",
                                            &app.new_proj_package,
                                            "com.example.myapplication",
                                            app.active_form_field
                                                == Some(FormField::NewProjectPackage),
                                            p,
                                            cx,
                                            FormField::NewProjectPackage,
                                        )),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap_1()
                                        .child(field_label("Save location", p))
                                        .child(
                                            div()
                                                .flex()
                                                .flex_row()
                                                .items_center()
                                                .gap_2()
                                                .child(div().flex_1().child(studio_input_box(
                                                    "np-dir",
                                                    &app.new_proj_parent_dir,
                                                    "D:\\Projects",
                                                    app.active_form_field
                                                        == Some(FormField::NewProjectParentDir),
                                                    p,
                                                    cx,
                                                    FormField::NewProjectParentDir,
                                                )))
                                                .child(ide_btn(
                                                    "np-browse",
                                                    "Browse...",
                                                    p,
                                                    cx,
                                                    |this, cx| this.browse_new_project_dir(cx),
                                                )),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .flex_row()
                                        .gap_4()
                                        .child(
                                            div()
                                                .flex()
                                                .flex_col()
                                                .gap_1()
                                                .child(field_label("Language", p))
                                                .child(
                                                    div()
                                                        .flex()
                                                        .flex_row()
                                                        .gap_1p5()
                                                        .child(choice_pill(
                                                            "np-lang-kt",
                                                            "Kotlin",
                                                            app.new_proj_use_kotlin,
                                                            p,
                                                            cx,
                                                            |this, cx| {
                                                                this.set_new_proj_kotlin(true, cx);
                                                            },
                                                        ))
                                                        .child(choice_pill(
                                                            "np-lang-jv",
                                                            "Java",
                                                            !app.new_proj_use_kotlin,
                                                            p,
                                                            cx,
                                                            |this, cx| {
                                                                this.set_new_proj_kotlin(false, cx);
                                                            },
                                                        )),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .flex_1()
                                                .flex()
                                                .flex_col()
                                                .gap_1()
                                                .child(field_label("Build configuration", p))
                                                .child(
                                                    div()
                                                        .h(px(30.0))
                                                        .px_2p5()
                                                        .rounded(px(radius::SM))
                                                        .bg(p.bg_panel)
                                                        .border_1()
                                                        .border_color(p.border_subtle)
                                                        .flex()
                                                        .items_center()
                                                        .font_family(font::MONO)
                                                        .text_size(px(11.0))
                                                        .text_color(p.text_secondary)
                                                        .child("Kotlin DSL (build.gradle.kts)"),
                                                ),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap_1()
                                        .child(field_label("Minimum SDK", p))
                                        .child(
                                            div().flex().flex_row().flex_wrap().gap_1p5().children(
                                                sdk_levels.into_iter().map(|(api, label)| {
                                                    let active = app.new_proj_min_sdk == api;
                                                    let sid = format!("np-sdk-{api}");
                                                    div()
                                                        .id(SharedString::from(sid))
                                                        .px_2()
                                                        .py_1()
                                                        .rounded(px(radius::SM))
                                                        .bg(if active {
                                                            p.bg_active
                                                        } else {
                                                            p.bg_panel
                                                        })
                                                        .border_1()
                                                        .border_color(if active {
                                                            p.accent
                                                        } else {
                                                            p.border
                                                        })
                                                        .font_family(font::MONO)
                                                        .text_size(px(10.5))
                                                        .text_color(if active {
                                                            p.text_primary
                                                        } else {
                                                            p.text_secondary
                                                        })
                                                        .cursor_pointer()
                                                        .on_click(cx.listener(
                                                            move |this, _, _, cx| {
                                                                this.set_new_proj_min_sdk(api, cx);
                                                            },
                                                        ))
                                                        .child(label)
                                                }),
                                            ),
                                        ),
                                ),
                        )
                        .child(
                            div()
                                .pt_3()
                                .border_t_1()
                                .border_color(p.border_subtle)
                                .flex()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .child(
                                    div()
                                        .font_family(font::MONO)
                                        .text_size(px(11.0))
                                        .text_color(p.text_muted)
                                        .child("Target SDK 35 · Java 17 · AndroidX"),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .flex_row()
                                        .gap_2()
                                        .child(ide_btn("np-cancel", "Cancel", p, cx, |this, cx| {
                                            this.set_welcome_tab(WelcomeTab::Projects, cx);
                                        }))
                                        .child(ide_accent_btn(
                                            "np-finish",
                                            if app.new_proj_creating {
                                                "Creating..."
                                            } else {
                                                "Finish & Create"
                                            },
                                            p.android,
                                            p.bg_app,
                                            cx,
                                            |this, cx| this.create_new_project(cx),
                                        )),
                                ),
                        ),
                ),
        )
}

fn template_wireframe(tpl: ProjectTemplate, active: bool, p: Palette) -> impl IntoElement {
    let accent = if active { p.android } else { p.text_muted };
    div()
        .w(px(36.0))
        .h(px(54.0))
        .p_1()
        .rounded(px(5.0))
        .bg(p.bg_editor)
        .border_1()
        .border_color(if active { p.accent } else { p.border })
        .flex()
        .flex_col()
        .justify_between()
        .child(div().h(px(6.0)).rounded(px(2.0)).bg(accent))
        .child(match tpl {
            ProjectTemplate::EmptyActivity => div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .child(div().w(px(16.0)).h(px(4.0)).rounded(px(2.0)).bg(p.accent))
                .into_any_element(),
            ProjectTemplate::EmptyViewsActivity => div()
                .flex_1()
                .flex()
                .flex_col()
                .justify_center()
                .gap_1()
                .child(div().h(px(4.0)).rounded(px(1.0)).bg(p.border))
                .child(div().w(px(18.0)).h(px(4.0)).rounded(px(1.0)).bg(p.purple))
                .into_any_element(),
            ProjectTemplate::BottomNavigationViews => div()
                .flex_1()
                .flex()
                .flex_col()
                .justify_end()
                .child(
                    div()
                        .h(px(7.0))
                        .rounded(px(2.0))
                        .bg(p.bg_floating)
                        .border_t_1()
                        .border_color(accent),
                )
                .into_any_element(),
            ProjectTemplate::NoActivity => div().flex_1().into_any_element(),
        })
}

fn field_label(text: &'static str, p: Palette) -> impl IntoElement {
    div()
        .font_weight(FontWeight::SEMIBOLD)
        .text_xs()
        .text_color(p.text_secondary)
        .child(text)
}

fn choice_pill(
    id: &'static str,
    label: &'static str,
    active: bool,
    p: Palette,
    cx: &mut Context<DroidForgeApp>,
    on_click: impl Fn(&mut DroidForgeApp, &mut Context<DroidForgeApp>) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .h(px(30.0))
        .px_3()
        .rounded(px(radius::SM))
        .bg(if active { p.bg_active } else { p.bg_panel })
        .border_1()
        .border_color(if active { p.accent } else { p.border })
        .flex()
        .items_center()
        .font_weight(FontWeight::MEDIUM)
        .text_xs()
        .text_color(if active {
            p.text_primary
        } else {
            p.text_secondary
        })
        .cursor_pointer()
        .on_click(cx.listener(move |this, _, _, cx| on_click(this, cx)))
        .child(label)
}

fn render_customize_stage(
    app: &DroidForgeApp,
    p: Palette,
    cx: &mut Context<DroidForgeApp>,
) -> impl IntoElement {
    let is_dark = app.theme_mode == ThemeMode::Dark;
    div()
        .size_full()
        .p_6()
        .flex()
        .flex_col()
        .gap_5()
        .child(
            div()
                .pb_3()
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
                        .child(
                            div()
                                .font_weight(FontWeight::BOLD)
                                .text_size(px(20.0))
                                .text_color(p.text_primary)
                                .child("Customize DroidForge"),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(p.text_secondary)
                                .child("Color theme, embedded typography specimen, and workspace density."),
                        ),
                )
                .child(ide_btn("cu-all-set", "All Settings...", p, cx, |this, cx| {
                    this.navigate(NavSection::Settings, cx);
                })),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .gap_4()
                .child(
                    div()
                        .flex_1()
                        .p_4()
                        .rounded(px(radius::CARD))
                        .bg(p.bg_sidebar)
                        .border_1()
                        .border_color(p.border)
                        .flex()
                        .flex_col()
                        .gap_3()
                        .child(
                            div()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_sm()
                                .text_color(p.text_primary)
                                .child("Studio Color Theme"),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .gap_2()
                                .child(choice_pill(
                                    "cu-theme-dark",
                                    "Obsidian Forge (Dark)",
                                    is_dark,
                                    p,
                                    cx,
                                    |this, cx| {
                                        if this.theme_mode != ThemeMode::Dark {
                                            this.toggle_theme(cx);
                                        }
                                    },
                                ))
                                .child(choice_pill(
                                    "cu-theme-light",
                                    "Studio Daylight (Light)",
                                    !is_dark,
                                    p,
                                    cx,
                                    |this, cx| {
                                        if this.theme_mode != ThemeMode::Light {
                                            this.toggle_theme(cx);
                                        }
                                    },
                                )),
                        )
                        .child(
                            div()
                                .pt_2()
                                .flex()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(p.text_secondary)
                                        .child(format!(
                                            "Editor Font Size: {}px  •  Density: {}",
                                            app.settings.editor_font_size,
                                            if app.settings.ui_compact {
                                                "Compact"
                                            } else {
                                                "Comfortable"
                                            }
                                        )),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .flex_row()
                                        .gap_1p5()
                                        .child(ide_btn("cu-fdec", "A−", p, cx, |t, cx| {
                                            t.adjust_editor_font_size(-1, cx);
                                        }))
                                        .child(ide_btn("cu-finc", "A+", p, cx, |t, cx| {
                                            t.adjust_editor_font_size(1, cx);
                                        }))
                                        .child(ide_btn(
                                            "cu-density",
                                            "Toggle Density",
                                            p,
                                            cx,
                                            |t, cx| t.toggle_ui_compact(cx),
                                        )),
                                ),
                        ),
                )
                .child(
                    div()
                        .flex_1()
                        .p_4()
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
                                .text_sm()
                                .text_color(p.text_primary)
                                .child("Bundled Studio Typography"),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(p.text_secondary)
                                .child("UI Font: Manrope (400 / 500 / 600 / 700)  •  Code Font: JetBrains Mono"),
                        )
                        .child(
                            div()
                                .p_3()
                                .rounded(px(radius::SM))
                                .bg(p.bg_editor)
                                .border_1()
                                .border_color(p.border_subtle)
                                .font_family(font::MONO)
                                .text_size(px(app.settings.editor_font_size as f32))
                                .text_color(p.text_primary)
                                .child("override fun onCreate(savedInstanceState: Bundle?) { setContent { ForgeTheme() } }"),
                        ),
                ),
        )
}

fn render_learn_stage(
    _app: &DroidForgeApp,
    p: Palette,
    cx: &mut Context<DroidForgeApp>,
) -> impl IntoElement {
    let shortcuts = [
        (
            "Ctrl+K",
            "Search Everywhere (views, actions, project files)",
        ),
        ("Ctrl+S", "Save active Kotlin / Java / XML / Gradle file"),
        ("Ctrl+Z / Ctrl+Y", "Undo and redo in the Code Editor"),
        (
            "Ctrl+A / C / X / V",
            "Select all, copy, cut, and paste in Editor & Forms",
        ),
    ];
    let starter_prompts = [
        (
            "lp-compose",
            "Jetpack Compose Screen",
            "Generate a Material 3 Jetpack Compose screen with ViewModel state hoisting, loading/error states, and Preview annotations.",
        ),
        (
            "lp-gradle",
            "Fix Gradle & AGP Sync",
            "Diagnose Gradle Kotlin DSL dependency conflicts, compileSdk mismatches, and suggest minimal build.gradle.kts fixes.",
        ),
        (
            "lp-crash",
            "Analyze Logcat Exception",
            "Inspect an Android NullPointerException / ANR stacktrace and provide the exact lifecycle-safe Kotlin fix.",
        ),
        (
            "lp-perf",
            "Optimize App Startup",
            "Audit Android Application.onCreate() and MainActivity rendering for cold-start bottlenecks and strict-mode issues.",
        ),
    ];

    div()
        .size_full()
        .p_6()
        .flex()
        .flex_col()
        .gap_5()
        .child(
            div()
                .pb_3()
                .border_b_1()
                .border_color(p.border)
                .flex()
                .flex_col()
                .gap_0p5()
                .child(
                    div()
                        .font_weight(FontWeight::BOLD)
                        .text_size(px(20.0))
                        .text_color(p.text_primary)
                        .child("Shortcuts & Android Studio AI Prompts"),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(p.text_secondary)
                        .child("Essential studio keybindings and curated Android engineering prompts ready to launch in AI Studio."),
                ),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .gap_4()
                .child(
                    div()
                        .flex_1()
                        .p_4()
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
                                .text_sm()
                                .text_color(p.text_primary)
                                .child("Keyboard Shortcuts"),
                        )
                        .children(shortcuts.into_iter().map(|(keys, desc)| {
                            div()
                                .py_1p5()
                                .border_b_1()
                                .border_color(p.border_subtle)
                                .flex()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .gap_3()
                                .child(div().text_xs().text_color(p.text_secondary).child(desc))
                                .child(keycap(keys, p))
                        })),
                )
                .child(
                    div()
                        .flex_1()
                        .p_4()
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
                                .text_sm()
                                .text_color(p.text_primary)
                                .child("Android Studio Prompt Starters"),
                        )
                        .children(starter_prompts.into_iter().map(|(id, title, prompt)| {
                            div()
                                .id(id)
                                .p_2p5()
                                .rounded(px(radius::SM))
                                .bg(p.bg_panel)
                                .border_1()
                                .border_color(p.border)
                                .hover(move |s| s.bg(p.bg_hover).border_color(p.accent))
                                .flex()
                                .flex_col()
                                .gap_1()
                                .cursor_pointer()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.open_ai_with_prompt(prompt, cx);
                                }))
                                .child(
                                    div()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_xs()
                                        .text_color(p.accent)
                                        .child(title),
                                )
                                .child(
                                    div()
                                        .text_size(px(11.0))
                                        .text_color(p.text_secondary)
                                        .child(prompt),
                                )
                        })),
                ),
        )
}
