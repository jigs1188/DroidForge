//! Complete IDE Settings view backed by SQLite persistence.
//! Every visible control updates state and persists immediately via `AppCommand::SaveSettings`.

use droidforge_domain::{NavSection, ThemeMode};
use gpui::{
    Context, InteractiveElement, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, div,
};

use crate::state::{DroidForgeApp, FormField, SettingsSubTab};
use crate::theme::Palette;

pub fn render(
    app: &DroidForgeApp,
    p: Palette,
    cx: &mut Context<DroidForgeApp>,
) -> impl IntoElement {
    div()
        .size_full()
        .min_w_0()
        .min_h_0()
        .overflow_hidden()
        .p_3()
        .bg(p.bg_editor)
        .flex()
        .flex_row()
        .gap_3()
        .track_focus(&app.form_focus_handle)
        .on_key_down(cx.listener(|this, event, _window, cx| {
            this.handle_form_key_down(event, cx);
        }))
        .child(
            // Left section list (IntelliJ / Android Studio Settings tree)
            div()
                .w(gpui::px(148.0))
                .flex_none()
                .p_2()
                .rounded_sm()
                .bg(p.bg_panel)
                .border_1()
                .border_color(p.border)
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    div()
                        .px_2()
                        .pb_1()
                        .text_xs()
                        .text_color(p.text_muted)
                        .child("Settings"),
                )
                .children(
                    [
                        (SettingsSubTab::General, "General"),
                        (SettingsSubTab::AndroidSdk, "Android SDK"),
                        (SettingsSubTab::Editor, "Editor"),
                        (SettingsSubTab::Terminal, "Terminal"),
                        (SettingsSubTab::Ai, "AI Providers"),
                        (SettingsSubTab::Appearance, "Appearance"),
                    ]
                    .into_iter()
                    .map(|(tab, label)| {
                        let active = app.settings_subtab == tab;
                        let sid = format!("set-nav-{tab:?}");
                        div()
                            .id(SharedString::from(sid))
                            .px_2()
                            .py_1p5()
                            .rounded_sm()
                            .bg(if active { p.bg_active } else { p.bg_panel })
                            .border_l_1()
                            .border_color(if active { p.accent } else { p.bg_panel })
                            .text_xs()
                            .hover(move |s| s.bg(p.bg_hover))
                            .text_color(if active {
                                p.text_primary
                            } else {
                                p.text_secondary
                            })
                            .cursor_pointer()
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.set_settings_subtab(tab, cx);
                            }))
                            .child(label)
                    }),
                ),
        )
        .child(
            // Right settings body
            div()
                .id("settings-scroll")
                .flex_1()
                .min_w_0()
                .min_h_0()
                .overflow_y_scroll()
                .p_4()
                .rounded_sm()
                .bg(p.bg_panel)
                .border_1()
                .border_color(p.border)
                .flex()
                .flex_col()
                .gap_2()
                .child(match app.settings_subtab {
                    SettingsSubTab::General => render_general(app, p, cx).into_any_element(),
                    SettingsSubTab::AndroidSdk => render_android_sdk(app, p, cx).into_any_element(),
                    SettingsSubTab::Editor => render_editor(app, p, cx).into_any_element(),
                    SettingsSubTab::Terminal => render_terminal(app, p, cx).into_any_element(),
                    SettingsSubTab::Ai => render_ai(app, p, cx).into_any_element(),
                    SettingsSubTab::Appearance => render_appearance(app, p, cx).into_any_element(),
                }),
        )
}

fn render_general(
    app: &DroidForgeApp,
    p: Palette,
    cx: &mut Context<DroidForgeApp>,
) -> impl IntoElement {
    let startup_options = [
        (NavSection::Inspector, "Editor"),
        (NavSection::Overview, "Overview"),
        (NavSection::Projects, "Projects"),
        (NavSection::Devices, "Devices"),
        (NavSection::BuildManager, "Build"),
        (NavSection::Logcat, "Logcat"),
    ];

    div()
        .flex()
        .flex_col()
        .gap_2()
        .child(section_title(
            "General",
            "Core IDE behavior persisted in SQLite",
            p,
        ))
        .child(action_row(
            "ADB Backend Mode",
            if app.settings.use_mock_adb_when_unavailable {
                "Explicit Mock ADB (development fixtures)"
            } else {
                "Live CLI ADB (production)"
            },
            if app.settings.use_mock_adb_when_unavailable {
                "Switch to Live ADB"
            } else {
                "Enable Mock ADB"
            },
            "set-mock",
            p,
            cx,
            |a, cx| a.toggle_mock_adb(cx),
        ))
        .child(
            div()
                .py_2()
                .border_b_1()
                .border_color(p.border)
                .flex()
                .flex_col()
                .gap_1p5()
                .child(
                    div()
                        .text_xs()
                        .text_color(p.text_primary)
                        .child("Startup Screen"),
                )
                .child(div().flex().flex_row().flex_wrap().gap_1p5().children(
                    startup_options.into_iter().map(|(sec, label)| {
                        let active = app.settings.startup_section == sec;
                        let sid = format!("set-start-{sec:?}");
                        div()
                            .id(SharedString::from(sid))
                            .px_2()
                            .py_1()
                            .rounded_sm()
                            .bg(if active { p.bg_active } else { p.bg_card })
                            .border_1()
                            .border_color(if active { p.accent } else { p.border })
                            .text_xs()
                            .cursor_pointer()
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.set_startup_section(sec, cx);
                            }))
                            .child(label)
                    }),
                )),
        )
        .child(stepper_row(
            "Device Auto-Refresh Interval",
            format!("{}s", app.settings.auto_refresh_devices_secs),
            "set-devref",
            p,
            cx,
            |a, cx| a.adjust_device_refresh(-5, cx),
            |a, cx| a.adjust_device_refresh(5, cx),
        ))
        .child(stepper_row(
            "Logcat Buffer Capacity",
            format!("{} lines", app.settings.logcat_buffer_capacity),
            "set-logcap",
            p,
            cx,
            |a, cx| a.adjust_logcat_capacity(-1_000, cx),
            |a, cx| a.adjust_logcat_capacity(1_000, cx),
        ))
        .child(action_row(
            "Stop Gradle Daemons After Build",
            if app.settings.stop_gradle_daemons_after_build {
                "Enabled — runs `gradlew --stop` after builds (stops same-version daemons user-wide)"
            } else {
                "Disabled (recommended) — keeps Gradle daemon warm for faster rebuilds"
            },
            if app.settings.stop_gradle_daemons_after_build {
                "Disable"
            } else {
                "Enable"
            },
            "set-auto-stop-daemon",
            p,
            cx,
            |a, cx| a.toggle_stop_daemons_after_build(cx),
        ))
}

fn render_android_sdk(
    app: &DroidForgeApp,
    p: Palette,
    cx: &mut Context<DroidForgeApp>,
) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .gap_2()
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .child(section_title(
                    "Android SDK & Toolchain Paths",
                    "Optional overrides — leave empty for auto-detection",
                    p,
                ))
                .child(ide_btn(
                    "set-validate-sdk",
                    "Validate Toolchain",
                    p.accent,
                    p,
                    cx,
                    |a, cx| a.refresh_sdk(cx),
                )),
        )
        .child(path_row(
            "Android SDK Root",
            app.settings
                .sdk_root_override
                .as_deref()
                .map(|v| v.display().to_string()),
            "sdk",
            p,
            cx,
        ))
        .child(path_row(
            "JDK Home Directory",
            app.settings
                .jdk_path_override
                .as_deref()
                .map(|v| v.display().to_string()),
            "jdk",
            p,
            cx,
        ))
        .child(path_row(
            "ADB Executable",
            app.settings
                .adb_path_override
                .as_deref()
                .map(|v| v.display().to_string()),
            "adb",
            p,
            cx,
        ))
        .child(path_row(
            "Emulator Executable",
            app.settings
                .emulator_path_override
                .as_deref()
                .map(|v| v.display().to_string()),
            "emulator",
            p,
            cx,
        ))
        .child(path_row(
            "scrcpy Executable",
            app.settings
                .scrcpy_path_override
                .as_deref()
                .map(|v| v.display().to_string()),
            "scrcpy",
            p,
            cx,
        ))
}

fn render_editor(
    app: &DroidForgeApp,
    p: Palette,
    cx: &mut Context<DroidForgeApp>,
) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .gap_2()
        .child(section_title(
            "Editor",
            "Preferences applied to the code editor",
            p,
        ))
        .child(stepper_row(
            "Font Size",
            format!("{} px", app.settings.editor_font_size),
            "set-edfont",
            p,
            cx,
            |a, cx| a.adjust_editor_font_size(-1, cx),
            |a, cx| a.adjust_editor_font_size(1, cx),
        ))
        .child(
            div()
                .py_2()
                .border_b_1()
                .border_color(p.border)
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .child(div().text_xs().text_color(p.text_primary).child("Tab Size"))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .gap_1p5()
                        .children([2usize, 4, 8].into_iter().map(|sz| {
                            let active = app.settings.editor_tab_size == sz;
                            let tid = format!("set-tabsize-{sz}");
                            div()
                                .id(SharedString::from(tid))
                                .px_2()
                                .py_1()
                                .rounded_sm()
                                .bg(if active { p.bg_active } else { p.bg_card })
                                .border_1()
                                .border_color(if active { p.accent } else { p.border })
                                .text_xs()
                                .cursor_pointer()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.set_editor_tab_size(sz, cx);
                                }))
                                .child(format!("{sz} spaces"))
                        })),
                ),
        )
        .child(action_row(
            "Line Numbers",
            if app.settings.editor_show_line_numbers {
                "Shown"
            } else {
                "Hidden"
            },
            if app.settings.editor_show_line_numbers {
                "Hide"
            } else {
                "Show"
            },
            "set-ed-ln",
            p,
            cx,
            |a, cx| a.toggle_editor_line_numbers(cx),
        ))
        .child(action_row(
            "Word Wrap",
            if app.settings.editor_word_wrap {
                "Enabled"
            } else {
                "Disabled"
            },
            if app.settings.editor_word_wrap {
                "Disable"
            } else {
                "Enable"
            },
            "set-ed-wrap",
            p,
            cx,
            |a, cx| a.toggle_editor_word_wrap(cx),
        ))
        .child(action_row(
            "Autosave Preference",
            if app.settings.editor_autosave {
                "Enabled"
            } else {
                "Manual Save"
            },
            if app.settings.editor_autosave {
                "Disable"
            } else {
                "Enable"
            },
            "set-ed-auto",
            p,
            cx,
            |a, cx| a.toggle_editor_autosave(cx),
        ))
        .child(action_row(
            "Kotlin Language Server (JetBrains kotlin-lsp)",
            if app.settings.kotlin_lsp_enabled {
                "Enabled — experimental Android Gradle Plugin import"
            } else {
                "Disabled — using lightweight syntax tokenizer fallback"
            },
            if app.settings.kotlin_lsp_enabled {
                "Disable LSP"
            } else {
                "Enable LSP"
            },
            "set-kotlin-lsp-toggle",
            p,
            cx,
            |a, cx| a.toggle_kotlin_lsp(cx),
        ))
        .child(action_row(
            "Kotlin LSP Server Control",
            "Restart server after installing kotlin-lsp or changing its path",
            "Restart LSP",
            "set-kotlin-lsp-restart",
            p,
            cx,
            |a, cx| a.restart_kotlin_lsp(cx),
        ))
        .child(
            div()
                .py_2()
                .border_b_1()
                .border_color(p.border)
                .flex()
                .flex_col()
                .gap_1p5()
                .child(
                    div()
                        .text_xs()
                        .text_color(p.text_primary)
                        .child("Kotlin LSP Executable Path (optional override)"),
                )
                .child(crate::components::studio_input_box(
                    "set-kotlin-lsp-path",
                    &app.kotlin_lsp_path_input,
                    "Leave empty to auto-discover kotlin-lsp / intellij-server on PATH",
                    app.active_form_field == Some(FormField::KotlinLspPath),
                    p,
                    cx,
                    FormField::KotlinLspPath,
                ))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .gap_1p5()
                        .child(ide_btn(
                            "set-kotlin-lsp-save",
                            "Save Path",
                            p.accent,
                            p,
                            cx,
                            |a, cx| a.save_kotlin_lsp_path(cx),
                        ))
                        .child(ide_btn(
                            "set-kotlin-lsp-clear",
                            "Auto-discover",
                            p.text_secondary,
                            p,
                            cx,
                            |a, cx| a.clear_kotlin_lsp_path(cx),
                        )),
                ),
        )
}

fn render_terminal(
    app: &DroidForgeApp,
    p: Palette,
    cx: &mut Context<DroidForgeApp>,
) -> impl IntoElement {
    let focused = app.active_form_field == Some(FormField::TerminalDefaultShell);
    let display = if app.terminal_shell_input.is_empty() {
        "System default (PowerShell on Windows / $SHELL on Unix)".to_string()
    } else {
        app.terminal_shell_input.clone()
    };

    div()
        .flex()
        .flex_col()
        .gap_2()
        .child(section_title(
            "Terminal",
            "Embedded PTY shell configuration",
            p,
        ))
        .child(
            div()
                .py_2()
                .border_b_1()
                .border_color(p.border)
                .flex()
                .flex_col()
                .gap_1p5()
                .child(
                    div()
                        .text_xs()
                        .text_color(p.text_primary)
                        .child("Default Shell Override"),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .gap_2()
                        .child(
                            div()
                                .id("set-term-shell")
                                .flex_1()
                                .px_2p5()
                                .py_1p5()
                                .rounded_sm()
                                .bg(p.bg_editor)
                                .border_1()
                                .border_color(if focused { p.accent } else { p.border })
                                .text_xs()
                                .text_color(if app.terminal_shell_input.is_empty() {
                                    p.text_muted
                                } else {
                                    p.text_primary
                                })
                                .cursor_pointer()
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.focus_form_field(FormField::TerminalDefaultShell, cx);
                                }))
                                .child(if focused {
                                    format!("{display}|")
                                } else {
                                    display
                                }),
                        )
                        .child(ide_btn(
                            "set-term-save",
                            "Save Shell",
                            p.accent,
                            p,
                            cx,
                            |a, cx| a.save_terminal_shell_setting(cx),
                        )),
                ),
        )
        .child(stepper_row(
            "Terminal Font Size",
            format!("{} px", app.settings.terminal_font_size),
            "set-termfont",
            p,
            cx,
            |a, cx| a.adjust_terminal_font_size(-1, cx),
            |a, cx| a.adjust_terminal_font_size(1, cx),
        ))
}

fn render_ai(app: &DroidForgeApp, p: Palette, cx: &mut Context<DroidForgeApp>) -> impl IntoElement {
    let default_name = app
        .settings
        .default_ai_provider_id
        .and_then(|id| app.ai_providers.iter().find(|p| p.config.id == id))
        .map(|s| format!("{} ({})", s.config.name, s.config.default_model))
        .unwrap_or_else(|| "None selected".to_string());

    div()
        .flex()
        .flex_col()
        .gap_2()
        .child(section_title(
            "AI Providers & Security",
            "API keys are stored exclusively in your OS credential vault",
            p,
        ))
        .child(action_row(
            "Default AI Provider",
            &default_name,
            "Configure Providers & Keys",
            "set-ai-open",
            p,
            cx,
            |a, cx| a.open_ai_provider_settings(cx),
        ))
        .child(action_row(
            "Remote Provider Consent",
            if app.ai_remote_consent {
                "Granted for this session"
            } else {
                "Prompt blocked until explicitly granted"
            },
            if app.ai_remote_consent { "Revoke" } else { "Grant" },
            "set-ai-consent",
            p,
            cx,
            |a, cx| a.toggle_ai_consent(cx),
        ))
        .child(stepper_row(
            "Request Timeout",
            format!("{}s", app.settings.ai_request_timeout_secs),
            "set-ai-timeout",
            p,
            cx,
            |a, cx| a.adjust_ai_timeout(-10, cx),
            |a, cx| a.adjust_ai_timeout(10, cx),
        ))
        .child(
            div()
                .text_xs()
                .text_color(p.text_muted)
                .child(format!(
                    "{} provider(s) configured. Manage OpenAI, Anthropic, Gemini, Ollama, and custom endpoints in AI Assistant → Providers & API Keys.",
                    app.ai_providers.len()
                )),
        )
}

fn render_appearance(
    app: &DroidForgeApp,
    p: Palette,
    cx: &mut Context<DroidForgeApp>,
) -> impl IntoElement {
    let theme_name = match app.theme_mode {
        ThemeMode::Dark => "Dark (JetBrains New UI)",
        ThemeMode::Light => "Light",
    };

    div()
        .flex()
        .flex_col()
        .gap_2()
        .child(section_title(
            "Appearance",
            "Visual theme and workspace density",
            p,
        ))
        .child(action_row(
            "Color Theme",
            theme_name,
            "Toggle Theme",
            "set-theme",
            p,
            cx,
            |a, cx| a.toggle_theme(cx),
        ))
        .child(action_row(
            "UI Density",
            if app.settings.ui_compact {
                "Compact"
            } else {
                "Comfortable"
            },
            if app.settings.ui_compact {
                "Switch to Comfortable"
            } else {
                "Switch to Compact"
            },
            "set-density",
            p,
            cx,
            |a, cx| a.toggle_ui_compact(cx),
        ))
}

fn section_title(title: &'static str, subtitle: &'static str, p: Palette) -> impl IntoElement {
    div()
        .pb_1()
        .flex()
        .flex_col()
        .gap_0p5()
        .child(div().text_sm().text_color(p.text_primary).child(title))
        .child(div().text_xs().text_color(p.text_muted).child(subtitle))
}

fn action_row(
    label: &'static str,
    value: &str,
    btn_label: &'static str,
    btn_id: &'static str,
    p: Palette,
    cx: &mut Context<DroidForgeApp>,
    on_click: impl Fn(&mut DroidForgeApp, &mut Context<DroidForgeApp>) + 'static,
) -> impl IntoElement {
    div()
        .py_2()
        .border_b_1()
        .border_color(p.border)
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
                .child(div().text_xs().text_color(p.text_primary).child(label))
                .child(
                    div()
                        .text_xs()
                        .text_color(p.text_muted)
                        .child(value.to_string()),
                ),
        )
        .child(ide_btn(btn_id, btn_label, p.text_primary, p, cx, on_click))
}

fn stepper_row(
    label: &'static str,
    value: String,
    id_prefix: &'static str,
    p: Palette,
    cx: &mut Context<DroidForgeApp>,
    on_dec: impl Fn(&mut DroidForgeApp, &mut Context<DroidForgeApp>) + 'static,
    on_inc: impl Fn(&mut DroidForgeApp, &mut Context<DroidForgeApp>) + 'static,
) -> impl IntoElement {
    let dec_id = format!("{id_prefix}-dec");
    let inc_id = format!("{id_prefix}-inc");
    div()
        .py_2()
        .border_b_1()
        .border_color(p.border)
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap_0p5()
                .child(div().text_xs().text_color(p.text_primary).child(label))
                .child(div().text_xs().text_color(p.text_muted).child(value)),
        )
        .child(
            div()
                .flex_none()
                .flex()
                .flex_row()
                .gap_1()
                .child(
                    div()
                        .id(SharedString::from(dec_id))
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .bg(p.bg_card)
                        .border_1()
                        .border_color(p.border)
                        .text_xs()
                        .cursor_pointer()
                        .on_click(cx.listener(move |this, _, _, cx| on_dec(this, cx)))
                        .child("−"),
                )
                .child(
                    div()
                        .id(SharedString::from(inc_id))
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .bg(p.bg_card)
                        .border_1()
                        .border_color(p.border)
                        .text_xs()
                        .cursor_pointer()
                        .on_click(cx.listener(move |this, _, _, cx| on_inc(this, cx)))
                        .child("+"),
                ),
        )
}

fn path_row(
    label: &'static str,
    value: Option<String>,
    which: &'static str,
    p: Palette,
    cx: &mut Context<DroidForgeApp>,
) -> impl IntoElement {
    let has_val = value.is_some();
    let shown = value.unwrap_or_else(|| "Auto-detect".to_string());
    let bid = format!("set-browse-{which}");
    let cid = format!("set-clear-{which}");
    div()
        .py_2()
        .border_b_1()
        .border_color(p.border)
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_3()
        .child(
            div()
                .flex()
                .flex_col()
                .gap_0p5()
                .child(div().text_xs().text_color(p.text_primary).child(label))
                .child(
                    div()
                        .text_xs()
                        .text_color(if has_val {
                            p.text_secondary
                        } else {
                            p.text_muted
                        })
                        .child(shown),
                ),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .gap_1()
                .child(
                    div()
                        .id(SharedString::from(bid))
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .bg(p.bg_card)
                        .border_1()
                        .border_color(p.border)
                        .text_xs()
                        .cursor_pointer()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.browse_setting_path(which, cx);
                        }))
                        .child("Browse..."),
                )
                .child(if has_val {
                    div()
                        .id(SharedString::from(cid))
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .bg(p.bg_card)
                        .border_1()
                        .border_color(p.border)
                        .text_xs()
                        .text_color(p.text_muted)
                        .cursor_pointer()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.clear_setting_path(which, cx);
                        }))
                        .child("Clear")
                        .into_any_element()
                } else {
                    div().into_any_element()
                }),
        )
}

fn ide_btn(
    id: &'static str,
    label: &'static str,
    color: gpui::Hsla,
    p: Palette,
    cx: &mut Context<DroidForgeApp>,
    on_click: impl Fn(&mut DroidForgeApp, &mut Context<DroidForgeApp>) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .h(gpui::px(24.0))
        .px_2()
        .flex()
        .items_center()
        .rounded_sm()
        .bg(p.bg_active)
        .border_1()
        .border_color(p.border)
        .hover(move |s| s.bg(p.bg_hover))
        .text_xs()
        .text_color(color)
        .cursor_pointer()
        .on_click(cx.listener(move |this, _, _, cx| on_click(this, cx)))
        .child(label)
}
