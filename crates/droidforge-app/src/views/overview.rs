//! IntelliJ IDEA / Android Studio New UI Welcome Window for DroidForge.
//!
//! Designed with strict Taffy/GPUI flex bounds (`min_w_0` / `min_h_0`), crisp vector SVG
//! icons, interactive Android template cards, searchable recent projects, and live
//! environment readiness telemetry — zero clipping down to `880x580`.

use droidforge_domain::{DeviceState, NavSection, ThemeMode};
use gpui::{
    Context, FontWeight, InteractiveElement, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, div, px,
};

use crate::components::{
    droid_forge_mark, ide_accent_btn, ide_accent_icon_btn, ide_btn, ide_icon_btn, keycap,
    project_monogram, status_badge, studio_input_box,
};
use crate::icons;
use crate::state::{DroidForgeApp, FormField, ProjectTemplate, WelcomeTab};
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
        .p_2()
        .bg(p.bg_app)
        .font_family(font::UI)
        .flex()
        .flex_row()
        .gap_2()
        .overflow_hidden()
        .child(render_welcome_rail(app, p, cx))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .min_h_0()
                .rounded(px(radius::CARD))
                .bg(p.bg_editor)
                .border_1()
                .border_color(p.border)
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
        .w(px(214.0))
        .flex_none()
        .h_full()
        .min_h_0()
        .p_3()
        .rounded(px(radius::CARD))
        .bg(p.bg_sidebar)
        .border_1()
        .border_color(p.border)
        .flex()
        .flex_col()
        .justify_between()
        .overflow_hidden()
        .child(
            div()
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .pb_2p5()
                        .border_b_1()
                        .border_color(p.border_subtle)
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(droid_forge_mark(30.0, p))
                        .child(
                            div()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .child(
                                    div()
                                        .font_weight(FontWeight::BOLD)
                                        .text_xs()
                                        .text_color(p.text_primary)
                                        .child("DroidForge"),
                                )
                                .child(
                                    div()
                                        .font_family(font::MONO)
                                        .text_size(px(10.0))
                                        .text_color(p.text_muted)
                                        .child(format!("Studio · v{}", env!("CARGO_PKG_VERSION"))),
                                ),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_0p5()
                        .child(rail_nav_item(
                            "wl-nav-projects",
                            icons::FOLDER,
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
                            icons::FOLDER_PLUS,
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
                            icons::PALETTE,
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
                            icons::BOOK,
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
                        .gap_0p5()
                        .child(rail_action_link(
                            "wl-go-sdk",
                            icons::LAYERS,
                            "SDK & AVDs",
                            p,
                            cx,
                            |this, cx| this.navigate(NavSection::SdkManager, cx),
                        ))
                        .child(rail_action_link(
                            "wl-go-dev",
                            icons::SMARTPHONE,
                            "Devices",
                            p,
                            cx,
                            |this, cx| this.navigate(NavSection::Devices, cx),
                        ))
                        .child(rail_action_link(
                            "wl-go-ai",
                            icons::SPARKLES,
                            "AI Studio",
                            p,
                            cx,
                            |this, cx| this.navigate(NavSection::AiAssistant, cx),
                        )),
                ),
        )
        .child(
            div()
                .p_2p5()
                .rounded(px(radius::MD))
                .bg(p.bg_panel)
                .border_1()
                .border_color(p.border)
                .flex()
                .flex_col()
                .gap_1p5()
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
                                .gap_1p5()
                                .child(icons::icon(icons::CHECK_SHIELD, 12.0, p.android))
                                .child(
                                    div()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_size(px(11.0))
                                        .text_color(p.text_primary)
                                        .child("Environment"),
                                ),
                        )
                        .child(
                            div()
                                .id("wl-setup-check")
                                .text_size(px(10.5))
                                .text_color(p.accent)
                                .cursor_pointer()
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.toggle_setup_view(cx);
                                }))
                                .child("Diagnose"),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_0p5()
                        .child(health_line(
                            "ADB",
                            if adb_ok { "Ready" } else { "Missing" },
                            adb_ok,
                            p,
                        ))
                        .child(health_line(
                            "SDK",
                            if sdk_ok { "Detected" } else { "Not set" },
                            sdk_ok,
                            p,
                        ))
                        .child(health_line(
                            "Online",
                            &format!("{online_count} device(s)"),
                            online_count > 0,
                            p,
                        )),
                )
                .child(ide_accent_icon_btn(
                    "wl-enter-ide",
                    icons::CODE,
                    "Open IDE Workspace",
                    p.accent,
                    p.bg_editor,
                    cx,
                    |this, cx| this.navigate(NavSection::Inspector, cx),
                )),
        )
}

#[allow(clippy::too_many_arguments)]
fn rail_nav_item(
    id: &'static str,
    svg_data: &'static [u8],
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
        .h(px(30.0))
        .px_2()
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
                .child(icons::icon(
                    svg_data,
                    14.0,
                    if active { tint } else { p.text_secondary },
                ))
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
    svg_data: &'static [u8],
    label: &'static str,
    p: Palette,
    cx: &mut Context<DroidForgeApp>,
    on_click: impl Fn(&mut DroidForgeApp, &mut Context<DroidForgeApp>) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .h(px(26.0))
        .px_2()
        .rounded(px(radius::SM))
        .hover(move |s| s.bg(p.bg_hover).text_color(p.text_primary))
        .flex()
        .flex_row()
        .items_center()
        .gap_2()
        .text_xs()
        .text_color(p.text_secondary)
        .cursor_pointer()
        .on_click(cx.listener(move |this, _, _, cx| on_click(this, cx)))
        .child(icons::icon(svg_data, 13.0, p.text_muted))
        .child(label)
}

fn health_line(label: &'static str, val: &str, ok: bool, p: Palette) -> impl IntoElement {
    div()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .text_size(px(11.0))
        .child(div().text_color(p.text_secondary).child(label))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_1()
                .child(div().w(px(5.5)).h(px(5.5)).rounded_full().bg(if ok {
                    p.android
                } else {
                    p.warning
                }))
                .child(
                    div()
                        .font_family(font::MONO)
                        .text_size(px(10.0))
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
                    "ADB Ready".to_string()
                } else {
                    "ADB Missing".to_string()
                },
                if r.adb.available {
                    p.android
                } else {
                    p.warning
                },
                if r.sdk.sdk_root.is_some() {
                    format!("{} SDK", r.sdk.installed_platforms.len())
                } else {
                    "SDK Not Set".to_string()
                },
                if r.sdk.sdk_root.is_some() {
                    p.android
                } else {
                    p.warning
                },
                if r.scrcpy_available {
                    "scrcpy".to_string()
                } else {
                    "No scrcpy".to_string()
                },
                if r.scrcpy_available {
                    p.cyan
                } else {
                    p.text_muted
                },
                r.using_mock_backend,
            ),
            None => (
                "ADB...".to_string(),
                p.text_muted,
                "SDK...".to_string(),
                p.text_muted,
                "scrcpy...".to_string(),
                p.text_muted,
                false,
            ),
        };

    div()
        .size_full()
        .min_w_0()
        .min_h_0()
        .p_4()
        .flex()
        .flex_col()
        .gap_3()
        .overflow_hidden()
        .child(
            div()
                .w_full()
                .min_w_0()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap_3()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap_0p5()
                        .child(
                            div()
                                .font_weight(FontWeight::BOLD)
                                .text_size(px(20.0))
                                .text_color(p.text_primary)
                                .child("Welcome to DroidForge"),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(p.text_secondary)
                                .child("Pure-Rust Android Studio — Gradle, ADB, Logcat & AI."),
                        ),
                )
                .child(
                    div()
                        .flex_none()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_1p5()
                        .child(ide_accent_icon_btn(
                            "wl-btn-new",
                            icons::FOLDER_PLUS,
                            "New Project",
                            p.android,
                            p.bg_app,
                            cx,
                            |this, cx| this.open_new_project_wizard(cx),
                        ))
                        .child(ide_icon_btn(
                            "wl-btn-open",
                            icons::FOLDER,
                            p.accent,
                            "Open...",
                            p,
                            cx,
                            |this, cx| this.open_project_dialog(cx),
                        ))
                        .child(ide_icon_btn(
                            "wl-btn-editor",
                            icons::CODE,
                            p.text_secondary,
                            "Editor",
                            p,
                            cx,
                            |this, cx| this.navigate(NavSection::Inspector, cx),
                        )),
                ),
        )
        .children(mock_banner.then(|| {
            div()
                .px_3()
                .py_1()
                .rounded(px(radius::SM))
                .bg(p.bg_panel)
                .border_1()
                .border_color(p.warning)
                .text_xs()
                .text_color(p.warning)
                .child(
                    "Mock ADB backend active — devices shown are synthetic development fixtures.",
                )
        }))
        .child(
            div()
                .w_full()
                .min_w_0()
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .child(div().flex_1().min_w_0().child(studio_input_box(
                    "wl-search-projects",
                    &app.project_search_query,
                    "Search projects by name, package ID, or path...",
                    app.active_form_field == Some(FormField::WelcomeProjectSearch),
                    p,
                    cx,
                    FormField::WelcomeProjectSearch,
                )))
                .child(ide_icon_btn(
                    "wl-refresh-adb",
                    icons::REFRESH,
                    p.text_secondary,
                    "Refresh",
                    p,
                    cx,
                    |this, cx| this.refresh_devices(cx),
                ))
                .child(
                    div()
                        .id("wl-search-everywhere")
                        .h(px(30.0))
                        .px_2()
                        .flex_none()
                        .rounded(px(radius::SM))
                        .bg(p.bg_panel)
                        .border_1()
                        .border_color(p.border)
                        .hover(move |s| s.bg(p.bg_hover).border_color(p.accent))
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_1p5()
                        .cursor_pointer()
                        .on_click(cx.listener(|this, _, _, cx| this.toggle_command_palette(cx)))
                        .child(icons::icon(icons::SEARCH, 12.5, p.text_muted))
                        .child(keycap("Ctrl+K", p)),
                ),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .min_h_0()
                .rounded(px(radius::CARD))
                .bg(p.bg_sidebar)
                .border_1()
                .border_color(p.border)
                .flex()
                .flex_col()
                .overflow_hidden()
                .child(
                    div()
                        .px_3p5()
                        .py_2()
                        .flex_none()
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
                                .child(if app.projects.is_empty() {
                                    "Quick Start — Android Studio Templates".to_string()
                                } else {
                                    format!("Recent Projects ({})", filtered_projects.len())
                                }),
                        )
                        .child(
                            div()
                                .font_family(font::MONO)
                                .text_size(px(10.0))
                                .text_color(p.text_muted)
                                .child(if app.projects.is_empty() {
                                    "Kotlin DSL · API 35"
                                } else {
                                    "Click to open in Editor"
                                }),
                        ),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .min_h_0()
                        .p_2p5()
                        .flex()
                        .flex_col()
                        .gap_1p5()
                        .overflow_hidden()
                        .children(if app.projects.is_empty() {
                            vec![render_empty_quick_start(p, cx).into_any_element()]
                        } else if filtered_projects.is_empty() {
                            vec![
                                div()
                                    .p_4()
                                    .text_xs()
                                    .text_color(p.text_muted)
                                    .child("No projects match your search filter.")
                                    .into_any_element(),
                            ]
                        } else {
                            filtered_projects
                                .into_iter()
                                .take(6)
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
                                        .px_2p5()
                                        .py_2()
                                        .rounded(px(radius::SM))
                                        .bg(if is_selected { p.bg_active } else { p.bg_panel })
                                        .border_1()
                                        .border_color(if is_selected {
                                            p.accent
                                        } else {
                                            p.border_subtle
                                        })
                                        .hover(move |s| {
                                            s.bg(if is_selected { p.bg_active } else { p.bg_hover })
                                        })
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .justify_between()
                                        .gap_2()
                                        .cursor_pointer()
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.open_project_in_editor(id, cx);
                                        }))
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w_0()
                                                .flex()
                                                .flex_row()
                                                .items_center()
                                                .gap_2p5()
                                                .child(project_monogram(&proj.name, 30.0, p))
                                                .child(
                                                    div()
                                                        .min_w_0()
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
                                                                        .text_size(px(10.0))
                                                                        .text_color(p.cyan)
                                                                        .child(pkg),
                                                                ),
                                                        )
                                                        .child(
                                                            div()
                                                                .font_family(font::MONO)
                                                                .text_size(px(10.0))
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
                                                .flex_none()
                                                .flex()
                                                .flex_row()
                                                .items_center()
                                                .gap_1p5()
                                                .child(
                                                    div()
                                                        .px_1p5()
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
                                                        .px_1p5()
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
                .flex_none()
                .border_t_1()
                .border_color(p.border_subtle)
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    div()
                        .min_w_0()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_1p5()
                        .child(status_badge(adb_badge, adb_color, p))
                        .child(status_badge(sdk_badge, sdk_color, p))
                        .child(status_badge(scrcpy_badge, scrcpy_color, p)),
                )
                .child(
                    div()
                        .flex_none()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_1()
                        .child(ide_icon_btn(
                            "wl-quick-build",
                            icons::HAMMER,
                            p.warning,
                            "Builds",
                            p,
                            cx,
                            |this, cx| this.navigate(NavSection::BuildManager, cx),
                        ))
                        .child(ide_icon_btn(
                            "wl-quick-logcat",
                            icons::LOGCAT,
                            p.cyan,
                            "Logcat",
                            p,
                            cx,
                            |this, cx| this.navigate(NavSection::Logcat, cx),
                        ))
                        .child(ide_icon_btn(
                            "wl-quick-mirror",
                            icons::CAST,
                            p.android,
                            "Mirror",
                            p,
                            cx,
                            |this, cx| this.navigate(NavSection::LiveStudio, cx),
                        ))
                        .child(ide_icon_btn(
                            "wl-quick-ai",
                            icons::SPARKLES,
                            p.purple,
                            "AI",
                            p,
                            cx,
                            |this, cx| this.navigate(NavSection::AiAssistant, cx),
                        )),
                ),
        )
}

fn render_empty_quick_start(p: Palette, cx: &mut Context<DroidForgeApp>) -> impl IntoElement {
    let starter_cards = [
        (
            "qs-tpl-compose",
            ProjectTemplate::EmptyActivity,
            "Compose + Material 3",
        ),
        (
            "qs-tpl-views",
            ProjectTemplate::EmptyViewsActivity,
            "AppCompat + XML",
        ),
        (
            "qs-tpl-nav",
            ProjectTemplate::BottomNavigationViews,
            "Bottom Nav Tabs",
        ),
    ];

    let quick_prompts = [
        (
            "qs-ai-compose",
            "Compose M3 Screen",
            "Generate a Material 3 Jetpack Compose screen with ViewModel state hoisting and @Preview.",
        ),
        (
            "qs-ai-gradle",
            "Fix Gradle Sync",
            "Diagnose Gradle Kotlin DSL dependency conflicts and suggest minimal build.gradle.kts fixes.",
        ),
        (
            "qs-ai-crash",
            "Logcat Crash Audit",
            "Inspect an Android exception stacktrace and provide a lifecycle-safe Kotlin fix.",
        ),
        (
            "qs-ai-perf",
            "Startup Profiler",
            "Audit Android Application.onCreate() and MainActivity rendering for cold-start bottlenecks.",
        ),
    ];

    div()
        .size_full()
        .min_w_0()
        .min_h_0()
        .flex()
        .flex_col()
        .justify_start()
        .gap_3()
        .child(
            // Row 1: 2 crisp Template Cards (never overflows narrow screens)
            div()
                .w_full()
                .min_w_0()
                .flex()
                .flex_row()
                .gap_2p5()
                .children(starter_cards.into_iter().map(|(id, tpl, subtitle)| {
                    div()
                        .id(id)
                        .flex_1()
                        .min_w_0()
                        .p_2p5()
                        .rounded(px(radius::MD))
                        .bg(p.bg_panel)
                        .border_1()
                        .border_color(p.border)
                        .hover(move |s| s.bg(p.bg_hover).border_color(p.accent))
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_2p5()
                        .cursor_pointer()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.set_new_proj_template(tpl, cx);
                            this.open_new_project_wizard(cx);
                        }))
                        .child(template_wireframe(tpl, true, p))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .gap_0p5()
                                .child(
                                    div()
                                        .font_family(font::MONO)
                                        .text_size(px(9.5))
                                        .text_color(p.android)
                                        .child(tpl.badge()),
                                )
                                .child(
                                    div()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_xs()
                                        .text_color(p.text_primary)
                                        .child(tpl.label()),
                                )
                                .child(
                                    div()
                                        .text_size(px(11.0))
                                        .text_color(p.text_secondary)
                                        .child(subtitle),
                                ),
                        )
                })),
        )
        .child(
            // Row 2: Open Gradle repo / Mock ADB
            div()
                .w_full()
                .min_w_0()
                .p_2p5()
                .rounded(px(radius::MD))
                .bg(p.bg_panel)
                .border_1()
                .border_color(p.border_subtle)
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap_2p5()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap_0p5()
                        .child(
                            div()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_xs()
                                .text_color(p.text_primary)
                                .child("Open an existing Android Gradle repository"),
                        )
                        .child(
                            div()
                                .text_size(px(11.0))
                                .text_color(p.text_secondary)
                                .child(
                                    "Inspect Gradle modules, edit Kotlin/XML, or enable Mock ADB.",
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
                            "qs-open-folder",
                            icons::FOLDER,
                            p.accent,
                            "Open Folder...",
                            p,
                            cx,
                            |this, cx| this.open_project_dialog(cx),
                        ))
                        .child(ide_btn("qs-mock-adb", "Mock ADB", p, cx, |this, cx| {
                            this.toggle_mock_adb(cx)
                        })),
                ),
        )
        .child(
            // Row 3: Quick AI Studio Prompt Starters (compact wrapping chips)
            div()
                .w_full()
                .min_w_0()
                .p_2p5()
                .rounded(px(radius::MD))
                .bg(p.bg_panel)
                .border_1()
                .border_color(p.border_subtle)
                .flex()
                .flex_col()
                .gap_1p5()
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_1p5()
                        .child(icons::icon(icons::SPARKLES, 12.5, p.purple))
                        .child(
                            div()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_xs()
                                .text_color(p.text_primary)
                                .child("Android Studio AI Prompts"),
                        ),
                )
                .child(div().flex().flex_row().flex_wrap().gap_1p5().children(
                    quick_prompts.into_iter().map(|(id, title, prompt)| {
                        div()
                            .id(id)
                            .px_2p5()
                            .py_1()
                            .rounded(px(radius::SM))
                            .bg(p.bg_card)
                            .border_1()
                            .border_color(p.border)
                            .hover(move |s| s.bg(p.bg_hover).border_color(p.purple))
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_1p5()
                            .cursor_pointer()
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.open_ai_with_prompt(prompt, cx);
                            }))
                            .child(icons::icon(icons::SPARKLES, 11.0, p.purple))
                            .child(
                                div()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_xs()
                                    .text_color(p.text_primary)
                                    .child(title),
                            )
                    }),
                )),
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
        .min_w_0()
        .min_h_0()
        .p_4()
        .flex()
        .flex_col()
        .gap_3()
        .overflow_hidden()
        .child(
            div()
                .pb_2p5()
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
                                .text_size(px(18.0))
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
                .min_w_0()
                .min_h_0()
                .flex()
                .flex_row()
                .gap_3()
                .overflow_hidden()
                .child(
                    div()
                        .w(px(280.0))
                        .flex_none()
                        .p_2p5()
                        .rounded(px(radius::CARD))
                        .bg(p.bg_sidebar)
                        .border_1()
                        .border_color(p.border)
                        .flex()
                        .flex_col()
                        .gap_1p5()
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
                                .p_2()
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
                                .gap_2()
                                .cursor_pointer()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.set_new_proj_template(tpl, cx);
                                }))
                                .child(template_wireframe(tpl, active, p))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .flex()
                                        .flex_col()
                                        .gap_0p5()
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
                                                .text_size(px(9.5))
                                                .text_color(p.android)
                                                .child(tpl.badge()),
                                        ),
                                )
                        })),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .p_3p5()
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
                                .gap_2()
                                .child(
                                    div()
                                        .px_2p5()
                                        .py_1p5()
                                        .rounded(px(radius::SM))
                                        .bg(p.bg_panel)
                                        .border_1()
                                        .border_color(p.border_subtle)
                                        .text_size(px(11.0))
                                        .text_color(p.text_secondary)
                                        .child(app.new_proj_template.description()),
                                )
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
                                                .child(div().flex_1().min_w_0().child(
                                                    studio_input_box(
                                                        "np-dir",
                                                        &app.new_proj_parent_dir,
                                                        "D:\\Projects",
                                                        app.active_form_field
                                                            == Some(FormField::NewProjectParentDir),
                                                        p,
                                                        cx,
                                                        FormField::NewProjectParentDir,
                                                    ),
                                                ))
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
                                        .gap_3()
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
                                                .min_w_0()
                                                .flex()
                                                .flex_col()
                                                .gap_1()
                                                .child(field_label("Build script", p))
                                                .child(
                                                    div()
                                                        .h(px(28.0))
                                                        .px_2p5()
                                                        .rounded(px(radius::SM))
                                                        .bg(p.bg_panel)
                                                        .border_1()
                                                        .border_color(p.border_subtle)
                                                        .flex()
                                                        .items_center()
                                                        .font_family(font::MONO)
                                                        .text_size(px(10.5))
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
                                            div().flex().flex_row().flex_wrap().gap_1().children(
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
                                                        .text_size(px(10.0))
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
                                .pt_2p5()
                                .border_t_1()
                                .border_color(p.border_subtle)
                                .flex()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .child(
                                    div()
                                        .font_family(font::MONO)
                                        .text_size(px(10.5))
                                        .text_color(p.text_muted)
                                        .child("Target SDK 35 · Java 17"),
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
        .w(px(34.0))
        .h(px(48.0))
        .flex_none()
        .p_1()
        .rounded(px(5.0))
        .bg(p.bg_editor)
        .border_1()
        .border_color(if active { p.accent } else { p.border })
        .flex()
        .flex_col()
        .justify_between()
        .child(div().h(px(5.0)).rounded(px(2.0)).bg(accent))
        .child(match tpl {
            ProjectTemplate::EmptyActivity => div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .child(div().w(px(14.0)).h(px(4.0)).rounded(px(2.0)).bg(p.accent))
                .into_any_element(),
            ProjectTemplate::EmptyViewsActivity => div()
                .flex_1()
                .flex()
                .flex_col()
                .justify_center()
                .gap_1()
                .child(div().h(px(3.5)).rounded(px(1.0)).bg(p.border))
                .child(div().w(px(16.0)).h(px(3.5)).rounded(px(1.0)).bg(p.purple))
                .into_any_element(),
            ProjectTemplate::BottomNavigationViews => div()
                .flex_1()
                .flex()
                .flex_col()
                .justify_end()
                .child(
                    div()
                        .h(px(6.0))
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
        .h(px(28.0))
        .px_2p5()
        .flex_none()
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
        .min_w_0()
        .p_4()
        .flex()
        .flex_col()
        .gap_3p5()
        .child(
            div()
                .pb_2p5()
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
                                .text_size(px(18.0))
                                .text_color(p.text_primary)
                                .child("Customize DroidForge"),
                        )
                        .child(div().text_xs().text_color(p.text_secondary).child(
                            "Color theme, embedded typography specimen, and workspace density.",
                        )),
                )
                .child(ide_btn(
                    "cu-all-set",
                    "All Settings...",
                    p,
                    cx,
                    |this, cx| {
                        this.navigate(NavSection::Settings, cx);
                    },
                )),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .gap_3()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .p_3p5()
                        .rounded(px(radius::CARD))
                        .bg(p.bg_sidebar)
                        .border_1()
                        .border_color(p.border)
                        .flex()
                        .flex_col()
                        .gap_2p5()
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
                                .flex_wrap()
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
                                .pt_1()
                                .flex()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .gap_2()
                                .child(div().text_xs().text_color(p.text_secondary).child(format!(
                                    "Font {}px • {}",
                                    app.settings.editor_font_size,
                                    if app.settings.ui_compact {
                                        "Compact"
                                    } else {
                                        "Comfortable"
                                    }
                                )))
                                .child(
                                    div()
                                        .flex_none()
                                        .flex()
                                        .flex_row()
                                        .gap_1()
                                        .child(ide_btn("cu-fdec", "A−", p, cx, |t, cx| {
                                            t.adjust_editor_font_size(-1, cx);
                                        }))
                                        .child(ide_btn("cu-finc", "A+", p, cx, |t, cx| {
                                            t.adjust_editor_font_size(1, cx);
                                        }))
                                        .child(ide_btn("cu-density", "Density", p, cx, |t, cx| {
                                            t.toggle_ui_compact(cx);
                                        })),
                                ),
                        ),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .p_3p5()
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
                                .child("Manrope UI  •  JetBrains Mono Code"),
                        )
                        .child(
                            div()
                                .p_2p5()
                                .rounded(px(radius::SM))
                                .bg(p.bg_editor)
                                .border_1()
                                .border_color(p.border_subtle)
                                .font_family(font::MONO)
                                .text_size(px(11.5))
                                .text_color(p.text_primary)
                                .child("fun MainActivity.onCreate() = setContent { ForgeTheme() }"),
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
        ("Ctrl+K", "Search Everywhere (views & project files)"),
        ("Ctrl+S", "Save active source file"),
        ("Ctrl+Z / Y", "Undo and redo in Code Editor"),
        ("Ctrl+A/C/V", "Select, copy, and paste"),
    ];
    let starter_prompts = [
        (
            "lp-compose",
            "Jetpack Compose Screen",
            "Generate a Material 3 Jetpack Compose screen with ViewModel state hoisting and @Preview.",
        ),
        (
            "lp-gradle",
            "Fix Gradle & AGP Sync",
            "Diagnose Gradle Kotlin DSL dependency conflicts and suggest minimal build.gradle.kts fixes.",
        ),
        (
            "lp-crash",
            "Analyze Logcat Exception",
            "Inspect an Android NullPointerException / ANR stacktrace and provide a Kotlin fix.",
        ),
        (
            "lp-perf",
            "Optimize App Startup",
            "Audit Application.onCreate() and MainActivity rendering for cold-start bottlenecks.",
        ),
    ];

    div()
        .size_full()
        .min_w_0()
        .p_4()
        .flex()
        .flex_col()
        .gap_3p5()
        .child(
            div()
                .pb_2p5()
                .border_b_1()
                .border_color(p.border)
                .flex()
                .flex_col()
                .gap_0p5()
                .child(
                    div()
                        .font_weight(FontWeight::BOLD)
                        .text_size(px(18.0))
                        .text_color(p.text_primary)
                        .child("Shortcuts & Android Studio AI Prompts"),
                )
                .child(div().text_xs().text_color(p.text_secondary).child(
                    "Essential studio keybindings and curated Android engineering prompts.",
                )),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .gap_3()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .p_3p5()
                        .rounded(px(radius::CARD))
                        .bg(p.bg_sidebar)
                        .border_1()
                        .border_color(p.border)
                        .flex()
                        .flex_col()
                        .gap_1p5()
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
                                .gap_2()
                                .child(div().text_xs().text_color(p.text_secondary).child(desc))
                                .child(keycap(keys, p))
                        })),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .p_3p5()
                        .rounded(px(radius::CARD))
                        .bg(p.bg_sidebar)
                        .border_1()
                        .border_color(p.border)
                        .flex()
                        .flex_col()
                        .gap_1p5()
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
                                .p_2()
                                .rounded(px(radius::SM))
                                .bg(p.bg_panel)
                                .border_1()
                                .border_color(p.border)
                                .hover(move |s| s.bg(p.bg_hover).border_color(p.accent))
                                .flex()
                                .flex_col()
                                .gap_0p5()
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
