//! IntelliJ IDEA / Android Studio New UI "Islands" desktop IDE shell.
//!
//! Two cohesive modes:
//! 1. Welcome / Landing Mode (`NavSection::Overview`): clean IntelliJ Welcome Window
//!    with a slim top utility bar, left Studio rail, and quick-start/recent stage.
//! 2. Full IDE Workspace Mode:
//!    - Unified JetBrains New UI Toolbar (Project Pill, Grouped Run Widget, Search Ctrl+K)
//!    - Left & Right Tool-Window Stripes with crisp SVG icons
//!    - Rounded 10px Floating Islands (`Project Explorer`, `Editor`, `Bottom Dock`, `Right Tool`)
//!    - Bottom Status Bar & Interactive Search Everywhere overlay

use droidforge_domain::{DeviceState, NavSection, OutputSeverity, ThemeMode};
use gpui::{
    Context, FontWeight, InteractiveElement, IntoElement, ParentElement, Render, SharedString,
    StatefulInteractiveElement, Styled, Window, div, prelude::FluentBuilder, px,
};

use crate::components::{
    droid_forge_mark, empty_hint, file_type_badge, keycap, kv_row, project_monogram,
    studio_input_box,
};
use crate::editor::build_explorer_tree_rows;
use crate::icons;
use crate::state::{BottomTab, DroidForgeApp, FormField, RightTab};
use crate::theme::{Palette, font, radius};
use crate::views::{
    ai_assistant, build, devices, inspector, live_studio, logcat, overview, projects, sdk,
    settings, setup,
};

impl Render for DroidForgeApp {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.palette();
        let is_welcome = self.active_section == NavSection::Overview && !self.show_setup;

        div()
            .relative()
            .size_full()
            .min_w_0()
            .min_h_0()
            .flex()
            .flex_col()
            .bg(p.bg_app)
            .font_family(font::UI)
            .text_color(p.text_primary)
            .track_focus(&self.form_focus_handle)
            .on_key_down(cx.listener(|this, event, _window, cx| {
                this.handle_form_key_down(event, cx);
            }))
            .child(if is_welcome {
                render_welcome_topbar(self, p, cx).into_any_element()
            } else {
                render_ide_header(self, p, cx).into_any_element()
            })
            .child(if is_welcome {
                div()
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .overflow_hidden()
                    .child(overview::render(self, p, cx))
                    .into_any_element()
            } else {
                div()
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .px_1p5()
                    .py_1p5()
                    .flex()
                    .flex_row()
                    .gap_1p5()
                    .overflow_hidden()
                    .child(render_left_tool_stripe(self, p, cx))
                    .when(self.show_left_explorer, |this| {
                        this.child(render_project_explorer(self, p, cx))
                    })
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .min_h_0()
                            .flex()
                            .flex_col()
                            .gap_1p5()
                            .overflow_hidden()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .min_h_0()
                                    .rounded(px(radius::CARD))
                                    .bg(p.bg_editor)
                                    .border_1()
                                    .border_color(p.border)
                                    .overflow_hidden()
                                    .child(render_workspace(self, p, cx)),
                            )
                            .when(self.show_output_panel, |this| {
                                this.child(render_bottom_dock(self, p, cx))
                            }),
                    )
                    .when(self.show_right_panel, |this| {
                        this.child(render_right_panel(self, p, cx))
                    })
                    .child(render_right_tool_stripe(self, p, cx))
                    .into_any_element()
            })
            .child(render_statusbar(self, p))
            .when(self.show_command_palette, |this| {
                this.child(render_command_palette(self, p, cx))
            })
    }
}

fn render_welcome_topbar(
    app: &DroidForgeApp,
    p: Palette,
    cx: &mut Context<DroidForgeApp>,
) -> impl IntoElement {
    let theme_icon = match app.theme_mode {
        ThemeMode::Dark => icons::SUN,
        ThemeMode::Light => icons::MOON,
    };
    let theme_label = match app.theme_mode {
        ThemeMode::Dark => "Daylight",
        ThemeMode::Light => "Obsidian",
    };

    div()
        .h(px(34.0))
        .w_full()
        .min_w_0()
        .px_3()
        .flex_none()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_2()
        .overflow_hidden()
        .bg(p.bg_toolbar)
        .border_b_1()
        .border_color(p.border)
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .child(droid_forge_mark(18.0, p))
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_xs()
                        .text_color(p.text_primary)
                        .child("DroidForge"),
                )
                .child(
                    div()
                        .font_family(font::MONO)
                        .text_size(px(10.0))
                        .text_color(p.text_muted)
                        .child("Android Studio · Rust"),
                ),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_1p5()
                .child(
                    div()
                        .id("wtb-search")
                        .h(px(24.0))
                        .px_2()
                        .rounded(px(radius::SM))
                        .bg(p.bg_floating)
                        .border_1()
                        .border_color(p.border_subtle)
                        .hover(move |s| s.border_color(p.accent))
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_1p5()
                        .cursor_pointer()
                        .on_click(cx.listener(|t, _, _, cx| t.toggle_command_palette(cx)))
                        .child(icons::icon(icons::SEARCH, 12.0, p.text_muted))
                        .child(
                            div()
                                .text_size(px(11.0))
                                .text_color(p.text_secondary)
                                .child("Search Everywhere"),
                        )
                        .child(keycap("Ctrl+K", p)),
                )
                .child(header_icon_pill(
                    "wtb-theme",
                    theme_icon,
                    theme_label,
                    p.text_secondary,
                    p,
                    cx,
                    |t, cx| t.toggle_theme(cx),
                ))
                .child(header_icon_pill(
                    "wtb-settings",
                    icons::SETTINGS,
                    "Settings",
                    p.text_secondary,
                    p,
                    cx,
                    |t, cx| t.navigate(NavSection::Settings, cx),
                )),
        )
}

#[allow(clippy::too_many_arguments)]
fn header_icon_pill(
    id: &'static str,
    svg_data: &'static [u8],
    label: impl Into<String>,
    icon_color: gpui::Hsla,
    p: Palette,
    cx: &mut Context<DroidForgeApp>,
    on_click: impl Fn(&mut DroidForgeApp, &mut Context<DroidForgeApp>) + 'static,
) -> impl IntoElement {
    let label = label.into();
    div()
        .id(id)
        .h(px(26.0))
        .px_2()
        .flex_none()
        .rounded(px(radius::SM))
        .bg(p.bg_floating)
        .border_1()
        .border_color(p.border_subtle)
        .hover(move |s| s.bg(p.bg_hover).border_color(p.border))
        .flex()
        .flex_row()
        .items_center()
        .gap_1p5()
        .font_weight(FontWeight::MEDIUM)
        .text_xs()
        .text_color(p.text_primary)
        .cursor_pointer()
        .on_click(cx.listener(move |this, _, _, cx| on_click(this, cx)))
        .child(icons::icon(svg_data, 13.0, icon_color))
        .child(label)
}

fn render_ide_header(
    app: &DroidForgeApp,
    p: Palette,
    cx: &mut Context<DroidForgeApp>,
) -> impl IntoElement {
    let active_proj = app.active_project();
    let project_label = active_proj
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
    let theme_icon = match app.theme_mode {
        ThemeMode::Dark => icons::SUN,
        ThemeMode::Light => icons::MOON,
    };

    div()
        .h(px(42.0))
        .w_full()
        .min_w_0()
        .px_2p5()
        .flex_none()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_2()
        .overflow_hidden()
        .bg(p.bg_toolbar)
        .border_b_1()
        .border_color(p.border)
        .child(
            // Left: Brand Home + Project Switcher Pill
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .id("hdr-home")
                        .w(px(28.0))
                        .h(px(28.0))
                        .rounded(px(radius::SM))
                        .hover(move |s| s.bg(p.bg_hover))
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor_pointer()
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.navigate(NavSection::Overview, cx);
                        }))
                        .child(droid_forge_mark(22.0, p)),
                )
                .child(
                    div()
                        .id("tb-proj")
                        .h(px(28.0))
                        .px_2p5()
                        .rounded(px(radius::SM))
                        .bg(p.bg_floating)
                        .border_1()
                        .border_color(p.border_subtle)
                        .hover(move |s| s.bg(p.bg_hover).border_color(p.border))
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_1p5()
                        .cursor_pointer()
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.navigate(NavSection::Projects, cx);
                        }))
                        .children(active_proj.map(|pr| project_monogram(&pr.name, 18.0, p)))
                        .child(
                            div()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_xs()
                                .text_color(p.text_primary)
                                .child(project_label),
                        ),
                ),
        )
        .child(
            // Center: Unified JetBrains / Android Studio Run Widget Pill
            div()
                .h(px(30.0))
                .px_1p5()
                .rounded(px(radius::MD))
                .bg(p.bg_panel)
                .border_1()
                .border_color(p.border)
                .flex()
                .flex_row()
                .items_center()
                .gap_1()
                .child(
                    div()
                        .id("tb-target")
                        .h(px(24.0))
                        .px_2()
                        .rounded(px(4.0))
                        .hover(move |s| s.bg(p.bg_hover))
                        .flex()
                        .items_center()
                        .font_family(font::MONO)
                        .text_size(px(11.0))
                        .text_color(p.text_primary)
                        .cursor_pointer()
                        .on_click(cx.listener(|this, _, _, cx| this.cycle_build_target(cx)))
                        .child(target_label),
                )
                .child(div().w(px(1.0)).h(px(16.0)).bg(p.border))
                .child(
                    div()
                        .id("tb-device")
                        .h(px(24.0))
                        .px_2()
                        .rounded(px(4.0))
                        .hover(move |s| s.bg(p.bg_hover))
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_1()
                        .text_xs()
                        .text_color(p.text_secondary)
                        .cursor_pointer()
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.navigate(NavSection::Devices, cx);
                        }))
                        .child(icons::icon(icons::SMARTPHONE, 12.5, p.android))
                        .child(device_label),
                )
                .child(
                    div()
                        .id("tb-run")
                        .h(px(24.0))
                        .px_2p5()
                        .rounded(px(4.0))
                        .bg(p.android)
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_1()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_xs()
                        .text_color(p.bg_app)
                        .cursor_pointer()
                        .on_click(cx.listener(|this, _, _, cx| this.build_and_deploy(cx)))
                        .child(icons::icon(icons::PLAY, 11.0, p.bg_app))
                        .child(if app.is_building { "Running" } else { "Run" }),
                )
                .child(
                    div()
                        .id("tb-build")
                        .w(px(26.0))
                        .h(px(24.0))
                        .rounded(px(4.0))
                        .hover(move |s| s.bg(p.bg_hover))
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor_pointer()
                        .on_click(cx.listener(|this, _, _, cx| this.start_build(cx)))
                        .child(icons::icon(icons::HAMMER, 13.5, p.warning)),
                )
                .child(
                    div()
                        .id("tb-mirror")
                        .w(px(26.0))
                        .h(px(24.0))
                        .rounded(px(4.0))
                        .hover(move |s| s.bg(p.bg_hover))
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor_pointer()
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.navigate(NavSection::LiveStudio, cx);
                        }))
                        .child(icons::icon(icons::CAST, 13.5, p.cyan)),
                ),
        )
        .child(
            // Right: Search Everywhere + AI Studio + Setup + Settings + Theme
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_1p5()
                .child(
                    div()
                        .id("tb-search")
                        .h(px(26.0))
                        .px_2()
                        .rounded(px(radius::SM))
                        .bg(p.bg_floating)
                        .border_1()
                        .border_color(p.border_subtle)
                        .hover(move |s| s.border_color(p.accent))
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_1p5()
                        .cursor_pointer()
                        .on_click(cx.listener(|this, _, _, cx| this.toggle_command_palette(cx)))
                        .child(icons::icon(icons::SEARCH, 12.5, p.text_muted))
                        .child(keycap("Ctrl+K", p)),
                )
                .child(header_icon_pill(
                    "tb-ai",
                    icons::SPARKLES,
                    "AI",
                    p.purple,
                    p,
                    cx,
                    |this, cx| this.navigate(NavSection::AiAssistant, cx),
                ))
                .child(header_icon_pill(
                    "tb-setup",
                    icons::CHECK_SHIELD,
                    "Setup",
                    p.android,
                    p,
                    cx,
                    |this, cx| this.toggle_setup_view(cx),
                ))
                .child(
                    div()
                        .id("tb-theme")
                        .w(px(26.0))
                        .h(px(26.0))
                        .rounded(px(radius::SM))
                        .bg(p.bg_floating)
                        .border_1()
                        .border_color(p.border_subtle)
                        .hover(move |s| s.bg(p.bg_hover))
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor_pointer()
                        .on_click(cx.listener(|this, _, _, cx| this.toggle_theme(cx)))
                        .child(icons::icon(theme_icon, 13.5, p.text_secondary)),
                ),
        )
}

#[allow(clippy::too_many_arguments)]
fn stripe_icon_btn(
    id: &'static str,
    svg_data: &'static [u8],
    active: bool,
    tint: gpui::Hsla,
    p: Palette,
    cx: &mut Context<DroidForgeApp>,
    on_click: impl Fn(&mut DroidForgeApp, &mut Context<DroidForgeApp>) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .w(px(32.0))
        .h(px(32.0))
        .rounded(px(radius::SM))
        .bg(if active { p.bg_active } else { p.bg_sidebar })
        .border_1()
        .border_color(if active { p.accent } else { p.bg_sidebar })
        .hover(move |s| s.bg(if active { p.bg_active } else { p.bg_hover }))
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .on_click(cx.listener(move |this, _, _, cx| on_click(this, cx)))
        .child(icons::icon(
            svg_data,
            16.0,
            if active { tint } else { p.text_secondary },
        ))
}

fn render_left_tool_stripe(
    app: &DroidForgeApp,
    p: Palette,
    cx: &mut Context<DroidForgeApp>,
) -> impl IntoElement {
    div()
        .w(px(42.0))
        .flex_none()
        .py_2()
        .rounded(px(radius::CARD))
        .bg(p.bg_sidebar)
        .border_1()
        .border_color(p.border)
        .flex()
        .flex_col()
        .items_center()
        .justify_between()
        .child(
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap_1()
                .child(stripe_icon_btn(
                    "st-explorer",
                    icons::FOLDER,
                    app.show_left_explorer,
                    p.accent,
                    p,
                    cx,
                    |this, cx| this.toggle_left_explorer(cx),
                ))
                .child(stripe_icon_btn(
                    "st-editor",
                    icons::CODE,
                    app.active_section == NavSection::Inspector && !app.show_setup,
                    p.accent,
                    p,
                    cx,
                    |this, cx| this.navigate(NavSection::Inspector, cx),
                ))
                .child(stripe_icon_btn(
                    "st-devices",
                    icons::SMARTPHONE,
                    app.active_section == NavSection::Devices,
                    p.android,
                    p,
                    cx,
                    |this, cx| this.navigate(NavSection::Devices, cx),
                ))
                .child(stripe_icon_btn(
                    "st-build",
                    icons::HAMMER,
                    app.active_section == NavSection::BuildManager,
                    p.warning,
                    p,
                    cx,
                    |this, cx| this.navigate(NavSection::BuildManager, cx),
                ))
                .child(stripe_icon_btn(
                    "st-logcat",
                    icons::LOGCAT,
                    app.active_section == NavSection::Logcat,
                    p.cyan,
                    p,
                    cx,
                    |this, cx| this.navigate(NavSection::Logcat, cx),
                ))
                .child(stripe_icon_btn(
                    "st-mirror",
                    icons::CAST,
                    app.active_section == NavSection::LiveStudio,
                    p.cyan,
                    p,
                    cx,
                    |this, cx| this.navigate(NavSection::LiveStudio, cx),
                )),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap_1()
                .child(stripe_icon_btn(
                    "st-sdk",
                    icons::LAYERS,
                    app.active_section == NavSection::SdkManager,
                    p.android,
                    p,
                    cx,
                    |this, cx| this.navigate(NavSection::SdkManager, cx),
                ))
                .child(stripe_icon_btn(
                    "st-welcome",
                    icons::HOME,
                    false,
                    p.android,
                    p,
                    cx,
                    |this, cx| this.navigate(NavSection::Overview, cx),
                ))
                .child(stripe_icon_btn(
                    "st-settings",
                    icons::SETTINGS,
                    app.active_section == NavSection::Settings,
                    p.text_primary,
                    p,
                    cx,
                    |this, cx| this.navigate(NavSection::Settings, cx),
                )),
        )
}

fn render_right_tool_stripe(
    app: &DroidForgeApp,
    p: Palette,
    cx: &mut Context<DroidForgeApp>,
) -> impl IntoElement {
    div()
        .w(px(42.0))
        .flex_none()
        .py_2()
        .rounded(px(radius::CARD))
        .bg(p.bg_sidebar)
        .border_1()
        .border_color(p.border)
        .flex()
        .flex_col()
        .items_center()
        .justify_between()
        .child(
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap_1()
                .child(stripe_icon_btn(
                    "rt-st-gradle",
                    icons::GRADLE_ELEPHANT,
                    app.show_right_panel && app.right_tab == RightTab::Gradle,
                    p.android,
                    p,
                    cx,
                    |this, cx| {
                        if this.show_right_panel && this.right_tab == RightTab::Gradle {
                            this.toggle_right_panel(cx);
                        } else {
                            this.set_right_tab(RightTab::Gradle, cx);
                        }
                    },
                ))
                .child(stripe_icon_btn(
                    "rt-st-device",
                    icons::SMARTPHONE,
                    app.show_right_panel && app.right_tab == RightTab::Device,
                    p.accent,
                    p,
                    cx,
                    |this, cx| {
                        if this.show_right_panel && this.right_tab == RightTab::Device {
                            this.toggle_right_panel(cx);
                        } else {
                            this.set_right_tab(RightTab::Device, cx);
                        }
                    },
                ))
                .child(stripe_icon_btn(
                    "rt-st-ai",
                    icons::SPARKLES,
                    app.show_right_panel && app.right_tab == RightTab::Ai,
                    p.purple,
                    p,
                    cx,
                    |this, cx| {
                        if this.show_right_panel && this.right_tab == RightTab::Ai {
                            this.toggle_right_panel(cx);
                        } else {
                            this.set_right_tab(RightTab::Ai, cx);
                        }
                    },
                )),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap_1()
                .child(stripe_icon_btn(
                    "rt-st-term",
                    icons::TERMINAL,
                    app.show_output_panel && app.bottom_tab == BottomTab::Terminal,
                    p.android,
                    p,
                    cx,
                    |this, cx| {
                        if this.show_output_panel && this.bottom_tab == BottomTab::Terminal {
                            this.toggle_output_panel(cx);
                        } else {
                            this.set_bottom_tab(BottomTab::Terminal, cx);
                        }
                    },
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
        .flex_none()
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
                .h(px(32.0))
                .px_3()
                .flex_none()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .bg(p.bg_panel)
                .border_b_1()
                .border_color(p.border)
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_xs()
                        .text_color(p.text_primary)
                        .child(project_name),
                )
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
                                .hover(move |s| s.text_color(p.text_primary))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.open_project_dialog(cx);
                                }))
                                .child("Open"),
                        )
                        .child(
                            div()
                                .id("exp-fold")
                                .cursor_pointer()
                                .hover(move |s| s.text_color(p.text_primary))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.collapse_all_explorer_dirs(cx);
                                }))
                                .child("Collapse"),
                        )
                        .child(
                            div()
                                .id("exp-narrow")
                                .cursor_pointer()
                                .hover(move |s| s.text_color(p.text_primary))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.resize_sidebar(-24.0, cx);
                                }))
                                .child("−"),
                        )
                        .child(
                            div()
                                .id("exp-wide")
                                .cursor_pointer()
                                .hover(move |s| s.text_color(p.text_primary))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.resize_sidebar(24.0, cx);
                                }))
                                .child("+"),
                        ),
                ),
        )
        .child(
            div()
                .px_2()
                .py_1p5()
                .flex_none()
                .border_b_1()
                .border_color(p.border_subtle)
                .child(studio_input_box(
                    "exp-filter-input",
                    &app.explorer_filter,
                    "Filter files (e.g. Main, .jsx, gradle)...",
                    app.active_form_field == Some(FormField::ExplorerFilter),
                    p,
                    cx,
                    FormField::ExplorerFilter,
                )),
        )
        .child(
            div()
                .id("explorer-scroll")
                .flex_1()
                .min_h_0()
                .p_1p5()
                .flex()
                .flex_col()
                .gap_0p5()
                .overflow_y_scroll()
                .children({
                    let rows = build_explorer_tree_rows(
                        project_root.as_deref(),
                        &app.project_files,
                        &app.explorer_expanded_dirs,
                        &app.explorer_filter,
                    );
                    if rows.is_empty() {
                        vec![
                            empty_hint(
                                if app.project_files.is_empty() {
                                    "No project loaded. Open a Gradle directory or create one from Welcome."
                                } else {
                                    "No files match current filter."
                                },
                                p,
                            )
                            .into_any_element(),
                        ]
                    } else {
                        rows.into_iter()
                            .enumerate()
                            .map(|(i, row)| {
                                let indent_guides = (0..row.depth).map(|_| {
                                    div()
                                        .w(px(12.0))
                                        .h_full()
                                        .flex_none()
                                        .border_l_1()
                                        .border_color(p.border_subtle)
                                });

                                if row.is_dir {
                                    let rel_owned = row.rel_path.clone();
                                    let chevron_icon = if row.expanded {
                                        icons::CHEVRON_DOWN
                                    } else {
                                        icons::CHEVRON_RIGHT
                                    };
                                    let folder_icon = if row.expanded {
                                        icons::FOLDER_OPEN
                                    } else {
                                        icons::FOLDER
                                    };
                                    let folder_tint = match row.name.as_str() {
                                        "app" | "android" | "client" => p.accent,
                                        "gradle" | "res" => p.warning,
                                        _ => p.text_secondary,
                                    };
                                    div()
                                        .id(SharedString::from(format!("sb-dir-{i}")))
                                        .h(px(24.0))
                                        .px_1p5()
                                        .flex_none()
                                        .rounded(px(4.0))
                                        .overflow_hidden()
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .justify_between()
                                        .gap_1p5()
                                        .bg(p.bg_sidebar)
                                        .hover(move |s| s.bg(p.bg_hover))
                                        .cursor_pointer()
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.toggle_explorer_dir(rel_owned.clone(), cx);
                                        }))
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w_0()
                                                .h_full()
                                                .overflow_hidden()
                                                .flex()
                                                .flex_row()
                                                .items_center()
                                                .gap_1()
                                                .children(indent_guides)
                                                .child(icons::icon(
                                                    chevron_icon,
                                                    11.0,
                                                    p.text_muted,
                                                ))
                                                .child(icons::icon(
                                                    folder_icon,
                                                    13.0,
                                                    folder_tint,
                                                ))
                                                .child(
                                                    div()
                                                        .min_w_0()
                                                        .whitespace_nowrap()
                                                        .text_ellipsis()
                                                        .font_family(font::UI)
                                                        .font_weight(FontWeight::MEDIUM)
                                                        .text_size(px(11.5))
                                                        .text_color(p.text_primary)
                                                        .child(row.name),
                                                ),
                                        )
                                        .when(!row.expanded, |el| {
                                            el.child(
                                                div()
                                                    .flex_none()
                                                    .font_family(font::MONO)
                                                    .text_size(px(9.5))
                                                    .text_color(p.text_muted)
                                                    .child(format!("{}", row.file_count)),
                                            )
                                        })
                                        .into_any_element()
                                } else {
                                    let (badge, badge_color) =
                                        file_type_badge(&row.full_path, p);
                                    let path_owned = row.full_path.clone();
                                    let open_tab =
                                        app.editor.tabs.iter().find(|t| t.path == row.full_path);
                                    let is_active = app
                                        .editor
                                        .active_tab()
                                        .is_some_and(|t| t.path == row.full_path);
                                    let is_dirty = open_tab.is_some_and(|t| t.is_dirty);

                                    div()
                                        .id(SharedString::from(format!("sb-file-{i}")))
                                        .h(px(24.0))
                                        .px_1p5()
                                        .flex_none()
                                        .rounded(px(4.0))
                                        .overflow_hidden()
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .justify_between()
                                        .gap_1p5()
                                        .bg(if is_active {
                                            p.bg_active
                                        } else {
                                            p.bg_sidebar
                                        })
                                        .hover(move |s| {
                                            s.bg(if is_active {
                                                p.bg_active
                                            } else {
                                                p.bg_hover
                                            })
                                        })
                                        .cursor_pointer()
                                        .on_click(cx.listener(move |this, _, window, cx| {
                                            this.open_project_file_in_window(
                                                path_owned.clone(),
                                                window,
                                                cx,
                                            );
                                        }))
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w_0()
                                                .h_full()
                                                .overflow_hidden()
                                                .flex()
                                                .flex_row()
                                                .items_center()
                                                .gap_1()
                                                .children(indent_guides)
                                                .child(div().w(px(11.0)).flex_none())
                                                .child(
                                                    div()
                                                        .w(px(20.0))
                                                        .flex_none()
                                                        .font_family(font::MONO)
                                                        .text_size(px(9.5))
                                                        .text_color(badge_color)
                                                        .child(badge),
                                                )
                                                .child(
                                                    div()
                                                        .min_w_0()
                                                        .whitespace_nowrap()
                                                        .text_ellipsis()
                                                        .font_family(font::MONO)
                                                        .text_size(px(11.0))
                                                        .text_color(if is_active {
                                                            p.text_primary
                                                        } else {
                                                            p.text_secondary
                                                        })
                                                        .child(row.name),
                                                ),
                                        )
                                        .when(is_dirty, |el| {
                                            el.child(
                                                div()
                                                    .w(px(6.0))
                                                    .h(px(6.0))
                                                    .flex_none()
                                                    .rounded_full()
                                                    .bg(p.accent),
                                            )
                                        })
                                        .into_any_element()
                                }
                            })
                            .collect()
                    }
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
        .h(px(30.0))
        .px_2p5()
        .flex()
        .items_center()
        .border_b_1()
        .border_color(if active { p.accent } else { p.bg_panel })
        .font_weight(if active {
            FontWeight::SEMIBOLD
        } else {
            FontWeight::MEDIUM
        })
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
        .w(px(252.0))
        .flex_none()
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
                .h(px(32.0))
                .px_2()
                .flex_none()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .bg(p.bg_panel)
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
                        .px_1p5()
                        .text_xs()
                        .text_color(p.text_muted)
                        .hover(move |s| s.text_color(p.text_primary))
                        .cursor_pointer()
                        .on_click(cx.listener(|this, _, _, cx| this.toggle_right_panel(cx)))
                        .child("×"),
                ),
        )
        .child(
            div()
                .id("right-panel-scroll")
                .flex_1()
                .min_h_0()
                .p_3()
                .flex()
                .flex_col()
                .gap_2()
                .overflow_y_scroll()
                .children(match rtab {
                    RightTab::Gradle => vec![
                        div()
                            .flex()
                            .flex_row()
                            .gap_1()
                            .child(crate::components::ide_btn(
                                "rp-build",
                                "Build",
                                p,
                                cx,
                                |t, cx| t.start_build(cx),
                            ))
                            .child(crate::components::ide_btn(
                                "rp-clean",
                                "Clean",
                                p,
                                cx,
                                |t, cx| t.clean_project(cx),
                            ))
                            .child(crate::components::ide_btn(
                                "rp-test",
                                "Test",
                                p,
                                cx,
                                |t, cx| t.run_unit_tests(cx),
                            ))
                            .into_any_element(),
                        crate::components::ide_btn(
                            "rp-sync-gradle",
                            if app.gradle_sync_status.phase.is_busy() {
                                "Cancel Gradle Sync"
                            } else if app.gradle_sync_stale {
                                "Sync Project with Gradle *"
                            } else {
                                "Sync Project with Gradle"
                            },
                            p,
                            cx,
                            |t, cx| {
                                if t.gradle_sync_status.phase.is_busy() {
                                    t.cancel_gradle_sync(cx);
                                } else {
                                    t.sync_gradle_project(cx);
                                }
                            },
                        )
                        .into_any_element(),
                        kv_row(
                            "Sync",
                            app.gradle_sync_status.phase.label(),
                            match app.gradle_sync_status.phase {
                                droidforge_domain::GradleSyncPhase::Succeeded => p.android,
                                droidforge_domain::GradleSyncPhase::Failed => p.danger,
                                droidforge_domain::GradleSyncPhase::Idle
                                | droidforge_domain::GradleSyncPhase::Cancelled => p.text_muted,
                                _ => p.warning,
                            },
                            p,
                        )
                        .into_any_element(),
                        kv_row(
                            "Kotlin LSP",
                            app.lsp_status.short_label(),
                            if app.lsp_status.is_ready() {
                                p.android
                            } else {
                                p.text_secondary
                            },
                            p,
                        )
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
                        kv_row(
                            "Gradle / AGP",
                            format!(
                                "{} / {}",
                                app.gradle_sync_status
                                    .gradle_version
                                    .as_deref()
                                    .unwrap_or("—"),
                                app.gradle_sync_status.agp_version.as_deref().unwrap_or("—")
                            ),
                            p.text_secondary,
                            p,
                        )
                        .into_any_element(),
                        kv_row(
                            "App Modules",
                            if app.gradle_sync_status.android_app_modules.is_empty() {
                                "—".to_string()
                            } else {
                                app.gradle_sync_status.android_app_modules.join(", ")
                            },
                            p.text_secondary,
                            p,
                        )
                        .into_any_element(),
                        app.gradle_sync_status
                            .error
                            .as_ref()
                            .map(|err| {
                                div()
                                    .p_2()
                                    .rounded_sm()
                                    .bg(p.bg_card)
                                    .border_1()
                                    .border_color(p.danger)
                                    .text_size(px(10.5))
                                    .text_color(p.danger)
                                    .child(err.clone())
                                    .into_any_element()
                            })
                            .unwrap_or_else(|| {
                                div()
                                    .text_size(px(10.5))
                                    .text_color(p.text_muted)
                                    .child(app.gradle_sync_status.message.clone())
                                    .into_any_element()
                            }),
                    ],
                    RightTab::Device => vec![
                        div()
                            .flex()
                            .flex_row()
                            .gap_1()
                            .child(crate::components::ide_btn(
                                "rp-dev-ref",
                                "Refresh",
                                p,
                                cx,
                                |t, cx| t.refresh_devices(cx),
                            ))
                            .child(crate::components::ide_btn(
                                "rp-live",
                                "Mirror",
                                p,
                                cx,
                                |t, cx| t.navigate(NavSection::LiveStudio, cx),
                            ))
                            .into_any_element(),
                        kv_row(
                            "Connected",
                            format!("{}", app.devices.len()),
                            p.text_primary,
                            p,
                        )
                        .into_any_element(),
                        kv_row("Online", format!("{online}"), p.android, p).into_any_element(),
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
                                p.android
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
                            Some(s) if s.config.kind.is_local() => ("Local", p.android),
                            Some(s) if s.has_api_key => ("Key configured", p.android),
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
                                    p.android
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
                                .child(crate::components::ide_btn(
                                    "rp-ai-cfg",
                                    "Configure Providers",
                                    p,
                                    cx,
                                    |t, cx| t.open_ai_provider_settings(cx),
                                ))
                                .child(crate::components::ide_btn(
                                    "rp-ai-err",
                                    "Explain Build Errors",
                                    p,
                                    cx,
                                    |t, cx| {
                                        t.navigate(NavSection::AiAssistant, cx);
                                        t.explain_build_errors(cx);
                                    },
                                ))
                                .child(crate::components::ide_btn(
                                    "rp-ai-cr",
                                    "Analyze Crash",
                                    p,
                                    cx,
                                    |t, cx| {
                                        t.navigate(NavSection::AiAssistant, cx);
                                        t.analyze_logcat_crash(cx);
                                    },
                                ))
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
            .min_w_0()
            .min_h_0()
            .p_4()
            .child(setup::render(app, p, cx))
            .into_any_element();
    }
    match app.active_section {
        NavSection::Inspector => inspector::render(app, p, cx).into_any_element(),
        NavSection::Overview => overview::render(app, p, cx).into_any_element(),
        NavSection::Projects => div()
            .size_full()
            .min_w_0()
            .min_h_0()
            .p_4()
            .child(projects::render(app, p, cx))
            .into_any_element(),
        NavSection::Devices => div()
            .size_full()
            .min_w_0()
            .min_h_0()
            .p_4()
            .child(devices::render(app, p, cx))
            .into_any_element(),
        NavSection::BuildManager => div()
            .size_full()
            .min_w_0()
            .min_h_0()
            .p_4()
            .child(build::render(app, p, cx))
            .into_any_element(),
        NavSection::Logcat => div()
            .size_full()
            .min_w_0()
            .min_h_0()
            .p_4()
            .child(logcat::render(app, p, cx))
            .into_any_element(),
        NavSection::LiveStudio => div()
            .size_full()
            .min_w_0()
            .min_h_0()
            .p_4()
            .child(live_studio::render(app, p, cx))
            .into_any_element(),
        NavSection::AiAssistant => div()
            .size_full()
            .min_w_0()
            .min_h_0()
            .p_4()
            .child(ai_assistant::render(app, p, cx))
            .into_any_element(),
        NavSection::SdkManager => div()
            .size_full()
            .min_w_0()
            .min_h_0()
            .p_4()
            .child(sdk::render(app, p, cx))
            .into_any_element(),
        NavSection::Settings => div()
            .size_full()
            .min_w_0()
            .min_h_0()
            .p_4()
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
        .h(px(30.0))
        .px_2p5()
        .flex()
        .items_center()
        .border_b_1()
        .border_color(if active { p.accent } else { p.bg_panel })
        .font_weight(if active {
            FontWeight::SEMIBOLD
        } else {
            FontWeight::MEDIUM
        })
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
    let mut output_lines: Vec<_> = app.output_lines.iter().rev().take(200).cloned().collect();
    output_lines.reverse();
    let mut terminal_lines: Vec<String> = app
        .terminal_output
        .lines()
        .rev()
        .take(200)
        .map(ToString::to_string)
        .collect();
    terminal_lines.reverse();
    let mut log_lines: Vec<_> = app.logcat_entries.iter().rev().take(200).cloned().collect();
    log_lines.reverse();
    let problems = app
        .build_diagnostics
        .iter()
        .take(200)
        .cloned()
        .collect::<Vec<_>>();
    let terminal_active = app.terminal_active;

    div()
        .h(px(app.output_height))
        .flex_none()
        .rounded(px(radius::CARD))
        .bg(p.bg_sidebar)
        .border_1()
        .border_color(p.border)
        .flex()
        .flex_col()
        .overflow_hidden()
        .child(
            div()
                .h(px(30.0))
                .px_2p5()
                .flex_none()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .bg(p.bg_panel)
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
                            format!(
                                "Problems ({})",
                                app.build_diagnostics.len() + app.total_lsp_diagnostics()
                            ),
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
                                    .text_color(p.android)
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
                .id("bottom-dock-scroll")
                .flex_1()
                .min_h_0()
                .p_2p5()
                .font_family(font::MONO)
                .flex()
                .flex_col()
                .gap_0p5()
                .overflow_y_scroll()
                .children(match tab {
                    BottomTab::Output | BottomTab::EventLog => output_lines
                        .into_iter()
                        .map(|entry| {
                            let color = match entry.severity {
                                OutputSeverity::Info => p.text_secondary,
                                OutputSeverity::Success => p.android,
                                OutputSeverity::Warn => p.warning,
                                OutputSeverity::Error => p.danger,
                            };
                            div()
                                .text_size(px(11.0))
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
                                        .text_size(px(11.0))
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
                                        .text_size(px(11.0))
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
                                        .text_size(px(11.0))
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
        Some(r) if r.using_mock_backend => "ADB: Mock",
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
        .h(px(24.0))
        .w_full()
        .min_w_0()
        .px_3()
        .flex_none()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_2()
        .overflow_hidden()
        .bg(p.bg_statusbar)
        .border_t_1()
        .border_color(p.border)
        .font_family(font::MONO)
        .text_size(px(10.5))
        .text_color(p.text_secondary)
        .child(
            div()
                .min_w_0()
                .overflow_hidden()
                .child(app.status_message.clone()),
        )
        .child(
            div()
                .flex_none()
                .flex()
                .flex_row()
                .gap_3()
                .child(app.lsp_status.short_label())
                .child(format!("Gradle: {}", app.gradle_sync_status.phase.label()))
                .child(editor_info)
                .child(adb_label)
                .child(format!("Devices: {}", app.devices.len()))
                .child(format!("v{}", env!("CARGO_PKG_VERSION"))),
        )
}

fn render_command_palette(
    app: &DroidForgeApp,
    p: Palette,
    cx: &mut Context<DroidForgeApp>,
) -> impl IntoElement {
    let q = app.palette_query.trim().to_lowercase();
    let matching_sections: Vec<_> = NavSection::ALL
        .into_iter()
        .filter(|s| q.is_empty() || s.label().to_lowercase().contains(&q))
        .collect();
    let matching_files: Vec<_> = app
        .project_files
        .iter()
        .filter(|path| {
            q.is_empty()
                || path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or_default()
                    .to_lowercase()
                    .contains(&q)
        })
        .take(6)
        .cloned()
        .collect();

    div()
        .absolute()
        .top(px(48.0))
        .left(px(320.0))
        .w(px(460.0))
        .p_3()
        .rounded(px(radius::CARD))
        .bg(p.bg_card)
        .border_1()
        .border_color(p.accent)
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
                        .gap_1p5()
                        .child(icons::icon(icons::SEARCH, 13.0, p.accent))
                        .child(
                            div()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_xs()
                                .text_color(p.text_primary)
                                .child("Search Everywhere"),
                        ),
                )
                .child(
                    div()
                        .id("palette-close")
                        .text_xs()
                        .text_color(p.text_muted)
                        .hover(move |s| s.text_color(p.text_primary))
                        .cursor_pointer()
                        .on_click(cx.listener(|this, _, _, cx| this.toggle_command_palette(cx)))
                        .child("Esc to close"),
                ),
        )
        .child(studio_input_box(
            "pal-search-input",
            &app.palette_query,
            "Type to jump to any IDE view or project file...",
            app.active_form_field == Some(FormField::CommandPaletteSearch),
            p,
            cx,
            FormField::CommandPaletteSearch,
        ))
        .child(
            div()
                .text_size(px(10.0))
                .text_color(p.text_muted)
                .child("IDE Views & Actions"),
        )
        .children(matching_sections.into_iter().map(|section| {
            let pid = format!("pal-{}", section.label().to_lowercase().replace(' ', "-"));
            div()
                .id(SharedString::from(pid))
                .px_2p5()
                .py_1p5()
                .rounded(px(radius::SM))
                .bg(p.bg_sidebar)
                .hover(move |s| s.bg(p.bg_hover))
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .text_xs()
                .text_color(p.text_primary)
                .cursor_pointer()
                .on_click(cx.listener(move |this, _, _, cx| this.navigate(section, cx)))
                .child(section.label())
                .child(
                    div()
                        .font_family(font::MONO)
                        .text_size(px(10.0))
                        .text_color(p.text_muted)
                        .child(section.status_tag()),
                )
        }))
        .when(!matching_files.is_empty(), |this| {
            this.child(
                div()
                    .pt_1()
                    .text_size(px(10.0))
                    .text_color(p.text_muted)
                    .child("Project Files"),
            )
            .children(matching_files.into_iter().enumerate().map(|(i, path)| {
                let (badge, badge_color) = file_type_badge(&path, p);
                let label = path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("file")
                    .to_string();
                let path_owned = path.clone();
                div()
                    .id(SharedString::from(format!("pal-file-{i}")))
                    .px_2p5()
                    .py_1()
                    .rounded(px(radius::SM))
                    .bg(p.bg_sidebar)
                    .hover(move |s| s.bg(p.bg_hover))
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.show_command_palette = false;
                        this.open_project_file(path_owned.clone(), cx);
                    }))
                    .child(
                        div()
                            .font_family(font::MONO)
                            .text_size(px(10.0))
                            .text_color(badge_color)
                            .child(badge),
                    )
                    .child(
                        div()
                            .font_family(font::MONO)
                            .text_xs()
                            .text_color(p.text_primary)
                            .child(label),
                    )
            }))
        })
}
