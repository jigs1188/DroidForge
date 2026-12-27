//! AI Assistant & Provider Configuration view with live per-key Model Browser.
//!
//! Security rules:
//! - API keys are never persisted in SQLite and never rendered back from the OS keyring.
//! - Saved credentials show only a masked status indicator (`API key configured`).
//! - Remote providers require explicit user consent before sending source code or logs.

use droidforge_domain::AiProviderKind;
use gpui::{
    Context, FontWeight, InteractiveElement, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, div, px,
};

use crate::components::{icon_chip, ide_accent_icon_btn, ide_icon_btn, status_badge};
use crate::icons;
use crate::state::{AiSubTab, DroidForgeApp, FormField};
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
        .gap_2p5()
        .font_family(font::UI)
        .track_focus(&app.form_focus_handle)
        .on_key_down(cx.listener(|this, event, _window, cx| {
            this.handle_form_key_down(event, cx);
        }))
        .child(
            div()
                .w_full()
                .min_w_0()
                .flex()
                .flex_row()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap_2()
                .border_b_1()
                .border_color(p.border_subtle)
                .pb_2()
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap_1p5()
                                .child(
                                    div()
                                        .w(px(24.0))
                                        .h(px(24.0))
                                        .rounded(px(radius::SM))
                                        .bg(p.bg_floating)
                                        .border_1()
                                        .border_color(p.purple)
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .child(icons::icon(icons::SPARKLES, 13.0, p.purple)),
                                )
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(p.text_primary)
                                        .child("AI Studio"),
                                ),
                        )
                        .child(subtab_btn(
                            "ai-tab-chat",
                            "Chat",
                            app.ai_subtab == AiSubTab::Chat,
                            p,
                            cx,
                            |a, cx| a.set_ai_subtab(AiSubTab::Chat, cx),
                        ))
                        .child(subtab_btn(
                            "ai-tab-providers",
                            "Providers & Models",
                            app.ai_subtab == AiSubTab::Providers,
                            p,
                            cx,
                            |a, cx| a.set_ai_subtab(AiSubTab::Providers, cx),
                        )),
                )
                .child(
                    div()
                        .flex_none()
                        .px_2()
                        .py_0p5()
                        .rounded_full()
                        .bg(p.bg_floating)
                        .border_1()
                        .border_color(p.border_subtle)
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_1()
                        .child(icons::icon(icons::CHECK_SHIELD, 12.0, p.android))
                        .child(
                            div()
                                .text_size(px(11.0))
                                .text_color(p.text_muted)
                                .child("Keyring + HTTPS"),
                        ),
                ),
        )
        .child(match app.ai_subtab {
            AiSubTab::Chat => render_chat_tab(app, p, cx).into_any_element(),
            AiSubTab::Providers => render_providers_tab(app, p, cx).into_any_element(),
        })
}

fn render_chat_tab(
    app: &DroidForgeApp,
    p: Palette,
    cx: &mut Context<DroidForgeApp>,
) -> impl IntoElement {
    let active = app.active_ai_status();
    let is_local = active.is_some_and(|s| s.config.kind.is_local());
    let active_model = active
        .map(|s| s.config.default_model.clone())
        .unwrap_or_else(|| "No model".to_string());
    let active_name = active
        .map(|s| s.config.name.clone())
        .unwrap_or_else(|| "No provider".to_string());
    let show_chat_models = active.is_some_and(|s| app.ai_models_kind == Some(s.config.kind))
        && (!app.ai_discovered_models.is_empty()
            || app.ai_models_loading
            || app.ai_models_status.is_some());

    div()
        .flex_1()
        .min_w_0()
        .min_h_0()
        .flex()
        .flex_col()
        .gap_2()
        .child(
            // Row 1: Provider chips + Browse Models / Config actions (wrap-safe)
            div()
                .w_full()
                .min_w_0()
                .flex()
                .flex_row()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap_1p5()
                .child(
                    div()
                        .min_w_0()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .gap_1p5()
                        .children(app.ai_providers.iter().map(|status| {
                            let id = status.config.id;
                            let is_sel = active.is_some_and(|a| a.config.id == id);
                            let badge = if status.config.kind.is_local() {
                                "Local"
                            } else if status.has_api_key {
                                "Key ✓"
                            } else {
                                "No key"
                            };
                            let pid = format!("ai-chat-prov-{id}");
                            div()
                                .id(SharedString::from(pid))
                                .px_2()
                                .py_1()
                                .rounded(px(radius::SM))
                                .bg(if is_sel { p.bg_active } else { p.bg_floating })
                                .border_1()
                                .border_color(if is_sel { p.accent } else { p.border })
                                .font_weight(if is_sel {
                                    FontWeight::MEDIUM
                                } else {
                                    FontWeight::NORMAL
                                })
                                .text_xs()
                                .text_color(if is_sel {
                                    p.text_primary
                                } else {
                                    p.text_secondary
                                })
                                .cursor_pointer()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.select_ai_provider_by_id(id, cx);
                                }))
                                .child(format!("{} ({badge})", status.config.name))
                        })),
                )
                .child(
                    div()
                        .flex_none()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .gap_1p5()
                        .child(ide_icon_btn(
                            "ai-chat-browse-models",
                            icons::REFRESH,
                            p.android,
                            if app.ai_models_loading {
                                "Loading..."
                            } else {
                                "Browse Models"
                            },
                            p,
                            cx,
                            |a, cx| a.browse_active_ai_models(cx),
                        ))
                        .child(ide_icon_btn(
                            "ai-open-cfg",
                            icons::SETTINGS,
                            p.accent,
                            "Providers",
                            p,
                            cx,
                            |a, cx| a.set_ai_subtab(AiSubTab::Providers, cx),
                        ))
                        .child(small_action_btn(
                            "ai-copy-last",
                            "Copy",
                            p.text_primary,
                            p,
                            cx,
                            |a, cx| a.copy_last_ai_response(cx),
                        ))
                        .child(small_action_btn(
                            "ai-clear-chat",
                            "Clear",
                            p.text_muted,
                            p,
                            cx,
                            |a, cx| a.clear_ai_chat(cx),
                        )),
                ),
        )
        .child(
            // Row 2: Consent + Active Model + Diagnostic Quick Actions (wrap-safe)
            div()
                .w_full()
                .min_w_0()
                .flex()
                .flex_row()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap_1p5()
                .child(
                    div()
                        .min_w_0()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .items_center()
                        .gap_1p5()
                        .child(if is_local {
                            div()
                                .flex_none()
                                .px_2()
                                .py_1()
                                .rounded(px(radius::SM))
                                .bg(p.bg_floating)
                                .border_1()
                                .border_color(p.success)
                                .text_xs()
                                .text_color(p.success)
                                .child("Local Ollama")
                                .into_any_element()
                        } else {
                            div()
                                .id("ai-consent")
                                .flex_none()
                                .px_2()
                                .py_1()
                                .rounded(px(radius::SM))
                                .bg(p.bg_floating)
                                .border_1()
                                .border_color(if app.ai_remote_consent {
                                    p.success
                                } else {
                                    p.warning
                                })
                                .text_xs()
                                .text_color(if app.ai_remote_consent {
                                    p.success
                                } else {
                                    p.warning
                                })
                                .cursor_pointer()
                                .on_click(cx.listener(|this, _, _, cx| this.toggle_ai_consent(cx)))
                                .child(if app.ai_remote_consent {
                                    "Remote Consent: GRANTED"
                                } else {
                                    "Grant Remote Consent"
                                })
                                .into_any_element()
                        })
                        .child(
                            div()
                                .flex_none()
                                .px_2()
                                .py_1()
                                .rounded(px(radius::SM))
                                .bg(p.bg_floating)
                                .border_1()
                                .border_color(p.border_subtle)
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap_1p5()
                                .child(div().text_xs().text_color(p.text_muted).child(active_name))
                                .child(
                                    div()
                                        .font_family(font::MONO)
                                        .text_xs()
                                        .text_color(p.text_primary)
                                        .child(active_model.clone()),
                                ),
                        ),
                )
                .child(if app.ai_loading {
                    div()
                        .id("ai-cancel")
                        .flex_none()
                        .px_3()
                        .py_1()
                        .rounded(px(radius::SM))
                        .bg(p.danger)
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.bg_app)
                        .cursor_pointer()
                        .on_click(cx.listener(|this, _, _, cx| this.cancel_ai_request(cx)))
                        .child("Stop Generation")
                        .into_any_element()
                } else {
                    div()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .gap_1p5()
                        .child(small_action_btn(
                            "ai-explain-build",
                            "Explain Build Errors",
                            p.accent,
                            p,
                            cx,
                            |a, cx| a.explain_build_errors(cx),
                        ))
                        .child(small_action_btn(
                            "ai-analyze-crash",
                            "Analyze Logcat",
                            p.text_primary,
                            p,
                            cx,
                            |a, cx| a.analyze_logcat_crash(cx),
                        ))
                        .child(small_action_btn(
                            "ai-explain-code",
                            "Explain Code",
                            p.text_primary,
                            p,
                            cx,
                            |a, cx| a.explain_selected_code(cx),
                        ))
                        .into_any_element()
                }),
        )
        .child(if show_chat_models {
            render_model_browser_panel(app, &active_model, true, p, cx).into_any_element()
        } else {
            div().into_any_element()
        })
        .child(
            // Conversation history panel
            div()
                .flex_1()
                .min_w_0()
                .min_h_0()
                .p_3()
                .rounded(px(radius::MD))
                .bg(p.bg_floating)
                .border_1()
                .border_color(p.border_subtle)
                .flex()
                .flex_col()
                .gap_2()
                .child(if app.ai_chat_history.is_empty() {
                    let studio_prompts = [
                        (
                            "ai-pre-compose",
                            "Compose Screen",
                            "Generate a Material 3 Jetpack Compose screen with ViewModel state hoisting and @Preview.",
                        ),
                        (
                            "ai-pre-xml",
                            "XML -> Compose",
                            "Convert my current Android XML layout into idiomatic Jetpack Compose.",
                        ),
                        (
                            "ai-pre-gradle",
                            "Gradle Sync Fix",
                            "Diagnose Gradle Kotlin DSL dependency & AGP version conflicts and suggest minimal fixes.",
                        ),
                        (
                            "ai-pre-perf",
                            "Coroutines Audit",
                            "Audit Android ViewModel coroutine scopes and lifecycle safety for leaks or ANRs.",
                        ),
                    ];
                    div()
                        .flex()
                        .flex_col()
                        .gap_3()
                        .child(
                            div()
                                .text_xs()
                                .text_color(p.text_muted)
                                .child("Click Browse Models above to pick any live model from your API key, choose an Android Studio starter prompt below, or ask a custom question."),
                        )
                        .child(div().flex().flex_row().flex_wrap().gap_2().children(
                            studio_prompts.into_iter().map(|(id, title, prompt)| {
                                div()
                                    .id(id)
                                    .px_2p5()
                                    .py_1p5()
                                    .rounded(px(radius::SM))
                                    .bg(p.bg_card)
                                    .border_1()
                                    .border_color(p.border)
                                    .hover(move |s| s.bg(p.bg_hover).border_color(p.accent))
                                    .text_xs()
                                    .text_color(p.text_primary)
                                    .cursor_pointer()
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.open_ai_with_prompt(prompt, cx);
                                    }))
                                    .child(title)
                            }),
                        ))
                        .into_any_element()
                } else {
                    div()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .children(app.ai_chat_history.iter().rev().take(20).rev().map(|msg| {
                            let is_user = msg.role == "user";
                            div()
                                .p_2p5()
                                .rounded(px(radius::SM))
                                .bg(if is_user { p.bg_card } else { p.bg_editor })
                                .border_1()
                                .border_color(if is_user { p.border } else { p.purple })
                                .flex()
                                .flex_col()
                                .gap_1()
                                .child(
                                    div()
                                        .flex()
                                        .flex_row()
                                        .justify_between()
                                        .text_xs()
                                        .child(
                                            div()
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(if is_user {
                                                    p.text_secondary
                                                } else {
                                                    p.purple
                                                })
                                                .child(if is_user {
                                                    "You".to_string()
                                                } else {
                                                    format!("{} • {}", msg.provider_name, msg.model)
                                                }),
                                        )
                                        .child(
                                            div()
                                                .font_family(font::MONO)
                                                .text_color(p.text_muted)
                                                .child(msg.timestamp.format("%H:%M:%S").to_string()),
                                        ),
                                )
                                .child(div().text_xs().text_color(p.text_primary).child(msg.content.clone()))
                        }))
                        .into_any_element()
                })
                .child(if app.ai_loading {
                    div()
                        .text_xs()
                        .text_color(p.accent)
                        .child("Waiting for provider response...")
                        .into_any_element()
                } else {
                    div().into_any_element()
                }),
        )
        .child(
            // Prompt input row
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .child(
                    div().flex_1().min_w_0().child(form_input_box(
                        "ai-prompt-input",
                        &app.ai_chat_input,
                        "Click here, type your prompt, and press Enter (Ctrl+V to paste)...",
                        app.active_form_field == Some(FormField::AiChatPrompt),
                        false,
                        p,
                        cx,
                        FormField::AiChatPrompt,
                    )),
                )
                .child(ide_accent_icon_btn(
                    "ai-send-btn",
                    icons::SPARKLES,
                    "Send",
                    p.accent,
                    p.bg_app,
                    cx,
                    |this, cx| this.send_ai_prompt(cx),
                )),
        )
}

fn render_providers_tab(
    app: &DroidForgeApp,
    p: Palette,
    cx: &mut Context<DroidForgeApp>,
) -> impl IntoElement {
    div()
        .id("ai-providers-scroll")
        .flex_1()
        .min_w_0()
        .min_h_0()
        .overflow_y_scroll()
        .pr_1()
        .flex()
        .flex_col()
        .gap_3()
        .child(
            // Top section: Configured Providers responsive grid (zero horizontal squeezing!)
            div()
                .w_full()
                .min_w_0()
                .flex()
                .flex_col()
                .gap_1p5()
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.text_secondary)
                        .child("Configured Providers"),
                )
                .child(if app.ai_providers.is_empty() {
                    div()
                        .p_2p5()
                        .rounded(px(radius::MD))
                        .bg(p.bg_floating)
                        .border_1()
                        .border_color(p.border_subtle)
                        .text_xs()
                        .text_color(p.text_muted)
                        .child("No providers saved yet. Configure one below and browse working models.")
                        .into_any_element()
                } else {
                    div()
                        .w_full()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .gap_2()
                        .children(app.ai_providers.iter().map(|status| {
                            let id = status.config.id;
                            let is_default = app.settings.default_ai_provider_id == Some(id);
                            let is_editing = app.ai_editing_id == Some(id);
                            let key_label = if status.config.kind.is_local() {
                                "Local"
                            } else if status.has_api_key {
                                "Key ✓"
                            } else {
                                "Key missing"
                            };
                            let key_color = if status.config.kind.is_local() || status.has_api_key {
                                p.success
                            } else {
                                p.warning
                            };
                            let card_id = format!("ai-saved-{id}");
                            div()
                                .id(SharedString::from(card_id))
                                .min_w(px(260.0))
                                .flex_1()
                                .p_2p5()
                                .rounded(px(radius::MD))
                                .bg(if is_editing {
                                    p.bg_active
                                } else {
                                    p.bg_floating
                                })
                                .border_1()
                                .border_color(if is_editing { p.accent } else { p.border_subtle })
                                .flex()
                                .flex_col()
                                .gap_1p5()
                                .child(
                                    div()
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .justify_between()
                                        .gap_1p5()
                                        .child(
                                            div()
                                                .flex()
                                                .flex_row()
                                                .items_center()
                                                .gap_1p5()
                                                .child(icon_chip(
                                                    match status.config.kind {
                                                        AiProviderKind::OpenAi => "OA",
                                                        AiProviderKind::Anthropic => "AN",
                                                        AiProviderKind::Gemini => "GM",
                                                        AiProviderKind::Ollama => "OL",
                                                        AiProviderKind::OpenAiCompatible => "CP",
                                                    },
                                                    match status.config.kind {
                                                        AiProviderKind::OpenAi => p.android,
                                                        AiProviderKind::Anthropic => p.warning,
                                                        AiProviderKind::Gemini => p.accent,
                                                        AiProviderKind::Ollama => p.cyan,
                                                        AiProviderKind::OpenAiCompatible => p.purple,
                                                    },
                                                    p,
                                                ))
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .font_weight(FontWeight::MEDIUM)
                                                        .text_color(p.text_primary)
                                                        .child(status.config.name.clone()),
                                                )
                                                .child(if is_default {
                                                    status_badge("Default", p.purple, p)
                                                        .into_any_element()
                                                } else {
                                                    div().into_any_element()
                                                }),
                                        )
                                        .child(div().text_xs().text_color(key_color).child(key_label)),
                                )
                                .child(
                                    div()
                                        .font_family(font::MONO)
                                        .text_xs()
                                        .text_color(p.text_secondary)
                                        .child(status.config.default_model.clone()),
                                )
                                .child(if let Some(msg) = &status.last_test_message {
                                    let c = match status.last_test_ok {
                                        Some(true) => p.success,
                                        Some(false) => p.danger,
                                        None => p.text_muted,
                                    };
                                    div().text_xs().text_color(c).child(msg.clone()).into_any_element()
                                } else {
                                    div().into_any_element()
                                })
                                .child(
                                    div()
                                        .flex()
                                        .flex_row()
                                        .flex_wrap()
                                        .gap_1()
                                        .child(small_btn(
                                            format!("ai-edit-{id}"),
                                            "Edit",
                                            p.text_primary,
                                            p,
                                            cx,
                                            move |a, cx| a.edit_ai_provider(id, cx),
                                        ))
                                        .child(small_btn(
                                            format!("ai-test-{id}"),
                                            "Test",
                                            p.accent,
                                            p,
                                            cx,
                                            move |a, cx| a.test_ai_provider(id, cx),
                                        ))
                                        .child(small_btn(
                                            format!("ai-def-{id}"),
                                            "Default",
                                            p.success,
                                            p,
                                            cx,
                                            move |a, cx| a.set_default_ai_provider(id, cx),
                                        ))
                                        .child(if status.has_api_key {
                                            small_btn(
                                                format!("ai-rmkey-{id}"),
                                                "Clear Key",
                                                p.warning,
                                                p,
                                                cx,
                                                move |a, cx| a.delete_ai_provider_key(id, cx),
                                            )
                                            .into_any_element()
                                        } else {
                                            div().into_any_element()
                                        })
                                        .child(small_btn(
                                            format!("ai-del-{id}"),
                                            "Delete",
                                            p.danger,
                                            p,
                                            cx,
                                            move |a, cx| a.delete_ai_provider(id, cx),
                                        )),
                                )
                        }))
                        .into_any_element()
                }),
        )
        .child(
            // Bottom full-width section: Provider Form + Live Model Browser
            div()
                .w_full()
                .min_w_0()
                .p_3()
                .rounded(px(radius::MD))
                .bg(p.bg_floating)
                .border_1()
                .border_color(p.border_subtle)
                .flex()
                .flex_col()
                .gap_2p5()
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .items_center()
                        .justify_between()
                        .gap_1p5()
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(p.text_primary)
                                .child(if app.ai_editing_id.is_some() {
                                    format!("Edit Provider ({})", app.ai_form_kind.label())
                                } else {
                                    "Add New Provider".to_string()
                                }),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(p.text_muted)
                                .child("Paste API key -> Browse Models -> click a working model"),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .gap_1p5()
                        .children(AiProviderKind::ALL.iter().copied().map(|kind| {
                            let active = app.ai_form_kind == kind && app.ai_editing_id.is_none();
                            let pid = format!("ai-new-{kind:?}");
                            div()
                                .id(SharedString::from(pid))
                                .px_2p5()
                                .py_1()
                                .rounded(px(radius::SM))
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
                                    this.start_new_ai_provider(kind, cx);
                                }))
                                .child(kind.label())
                        })),
                )
                .child(labeled_field(
                    "Display Name",
                    "ai-fld-name",
                    &app.ai_form_name,
                    "e.g. Gemini Production",
                    app.active_form_field == Some(FormField::AiProviderName),
                    false,
                    p,
                    cx,
                    FormField::AiProviderName,
                ))
                .child(labeled_field(
                    "Base URL (HTTPS required for remote API keys)",
                    "ai-fld-url",
                    &app.ai_form_base_url,
                    app.ai_form_kind.default_base_url(),
                    app.active_form_field == Some(FormField::AiProviderBaseUrl),
                    false,
                    p,
                    cx,
                    FormField::AiProviderBaseUrl,
                ))
                .child(if app.ai_form_kind != AiProviderKind::Ollama {
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .flex_wrap()
                                .items_center()
                                .justify_between()
                                .gap_1()
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(p.text_secondary)
                                        .child(if app.ai_form_kind == AiProviderKind::OpenAiCompatible {
                                            "API Key (optional for local OpenAI-compatible servers)"
                                        } else {
                                            "API Key (OS keyring only; leave blank to keep saved key)"
                                        }),
                                )
                                .child(small_action_btn(
                                    "ai-toggle-showkey",
                                    if app.ai_form_show_key { "Hide" } else { "Show" },
                                    p.text_muted,
                                    p,
                                    cx,
                                    |a, cx| a.toggle_ai_form_show_key(cx),
                                )),
                        )
                        .child(form_input_box(
                            "ai-fld-key",
                            &app.ai_form_api_key,
                            "Click here and paste API key (Ctrl+V), then click Browse Models...",
                            app.active_form_field == Some(FormField::AiProviderApiKey),
                            !app.ai_form_show_key,
                            p,
                            cx,
                            FormField::AiProviderApiKey,
                        ))
                        .into_any_element()
                } else {
                    div().into_any_element()
                })
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1p5()
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .flex_wrap()
                                .items_end()
                                .gap_2()
                                .child(div().flex_1().min_w(px(220.0)).child(labeled_field(
                                    "Selected Model ID",
                                    "ai-fld-model",
                                    &app.ai_form_model,
                                    app.ai_form_kind.default_model(),
                                    app.active_form_field == Some(FormField::AiProviderModel),
                                    false,
                                    p,
                                    cx,
                                    FormField::AiProviderModel,
                                )))
                                .child(ide_accent_icon_btn(
                                    "ai-browse-models",
                                    icons::REFRESH,
                                    if app.ai_models_loading {
                                        "Fetching..."
                                    } else {
                                        "Browse Models"
                                    },
                                    p.android,
                                    p.bg_app,
                                    cx,
                                    |a, cx| a.browse_form_ai_models(cx),
                                )),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .flex_wrap()
                                .gap_1()
                                .child(
                                    div()
                                        .text_size(px(10.5))
                                        .text_color(p.text_muted)
                                        .mr_1()
                                        .child("Presets:"),
                                )
                                .children(app.ai_form_kind.suggested_models().iter().copied().map(
                                    |m| {
                                        let m_str = m.to_string();
                                        let bid = format!("ai-mdl-{m}");
                                        let selected = app.ai_form_model == m;
                                        div()
                                            .id(SharedString::from(bid))
                                            .px_2()
                                            .py_0p5()
                                            .rounded(px(radius::SM))
                                            .bg(if selected { p.bg_active } else { p.bg_card })
                                            .border_1()
                                            .border_color(if selected { p.accent } else { p.border })
                                            .font_family(font::MONO)
                                            .text_size(px(11.0))
                                            .text_color(if selected {
                                                p.text_primary
                                            } else {
                                                p.text_secondary
                                            })
                                            .cursor_pointer()
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.set_ai_form_model(m_str.clone(), cx);
                                            }))
                                            .child(m)
                                    },
                                )),
                        ),
                )
                .child(render_model_browser_panel(
                    app,
                    &app.ai_form_model,
                    false,
                    p,
                    cx,
                ))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .items_center()
                        .gap_2()
                        .pt_1()
                        .child(ide_accent_icon_btn(
                            "ai-save-prov",
                            icons::CHECK_SHIELD,
                            "Save Provider",
                            p.accent,
                            p.bg_app,
                            cx,
                            |this, cx| this.save_ai_provider_form(cx),
                        ))
                        .child(if let Some(edit_id) = app.ai_editing_id {
                            ide_icon_btn(
                                "ai-test-editing",
                                icons::SPARKLES,
                                p.android,
                                "Test Connection",
                                p,
                                cx,
                                move |a, cx| a.test_ai_provider(edit_id, cx),
                            )
                            .into_any_element()
                        } else {
                            div().into_any_element()
                        })
                        .child(small_action_btn(
                            "ai-back-chat",
                            "Back to Chat",
                            p.text_muted,
                            p,
                            cx,
                            |a, cx| a.set_ai_subtab(AiSubTab::Chat, cx),
                        )),
                ),
        )
}

fn render_model_browser_panel(
    app: &DroidForgeApp,
    selected_model: &str,
    apply_to_active: bool,
    p: Palette,
    cx: &mut Context<DroidForgeApp>,
) -> impl IntoElement {
    let query = app.ai_model_filter.trim().to_ascii_lowercase();
    let models_match_context = if apply_to_active {
        app.active_ai_status()
            .is_some_and(|s| app.ai_models_kind == Some(s.config.kind))
    } else {
        app.ai_models_kind == Some(app.ai_form_kind)
    };

    let filtered: Vec<_> = if models_match_context {
        app.ai_discovered_models
            .iter()
            .filter(|m| !app.ai_models_chat_only || m.is_chat_capable)
            .filter(|m| {
                query.is_empty()
                    || m.id.to_ascii_lowercase().contains(&query)
                    || m.display_name
                        .as_deref()
                        .is_some_and(|d| d.to_ascii_lowercase().contains(&query))
            })
            .take(36)
            .collect()
    } else {
        Vec::new()
    };

    let status_text = if models_match_context {
        app.ai_models_status.clone().unwrap_or_else(|| {
            "Click Browse Models to fetch live models from this API key.".to_string()
        })
    } else {
        "Click Browse Models to fetch live working models for this provider & API key.".to_string()
    };

    div()
        .w_full()
        .min_w_0()
        .p_2p5()
        .rounded(px(radius::SM))
        .bg(p.bg_card)
        .border_1()
        .border_color(p.border_subtle)
        .flex()
        .flex_col()
        .gap_2()
        .child(
            div()
                .flex()
                .flex_row()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    div()
                        .min_w_0()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .items_center()
                        .gap_1p5()
                        .child(icons::icon(icons::SEARCH, 12.0, p.accent))
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(p.text_primary)
                                .child("Live Model Browser"),
                        )
                        .child(div().text_xs().text_color(p.text_muted).child(status_text)),
                )
                .child(
                    div()
                        .id("ai-mdl-chat-toggle")
                        .flex_none()
                        .px_2()
                        .py_0p5()
                        .rounded(px(radius::SM))
                        .bg(if app.ai_models_chat_only {
                            p.bg_active
                        } else {
                            p.bg_floating
                        })
                        .border_1()
                        .border_color(if app.ai_models_chat_only {
                            p.success
                        } else {
                            p.border
                        })
                        .text_size(px(11.0))
                        .text_color(if app.ai_models_chat_only {
                            p.success
                        } else {
                            p.text_muted
                        })
                        .cursor_pointer()
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.toggle_ai_models_chat_only(cx);
                        }))
                        .child(if app.ai_models_chat_only {
                            "Chat-ready only"
                        } else {
                            "Showing all types"
                        }),
                ),
        )
        .child(
            if !app.ai_discovered_models.is_empty() && models_match_context {
                form_input_box(
                    "ai-mdl-filter",
                    &app.ai_model_filter,
                    "Filter discovered models (e.g. gpt-4o, gemini-2.5, claude-3-7, qwen)...",
                    app.active_form_field == Some(FormField::AiModelFilter),
                    false,
                    p,
                    cx,
                    FormField::AiModelFilter,
                )
                .into_any_element()
            } else {
                div().into_any_element()
            },
        )
        .child(if !filtered.is_empty() {
            div()
                .flex()
                .flex_row()
                .flex_wrap()
                .gap_1p5()
                .children(filtered.into_iter().enumerate().map(|(idx, m)| {
                    let m_id = m.id.clone();
                    let is_sel = selected_model == m_id;
                    let cid = format!("ai-live-mdl-{idx}");
                    let label = match &m.display_name {
                        Some(dn) if dn != &m.id => format!("{} ({dn})", m.id),
                        _ => m.id.clone(),
                    };
                    div()
                        .id(SharedString::from(cid))
                        .px_2()
                        .py_1()
                        .rounded(px(radius::SM))
                        .bg(if is_sel { p.bg_active } else { p.bg_floating })
                        .border_1()
                        .border_color(if is_sel {
                            p.success
                        } else if m.is_chat_capable {
                            p.border
                        } else {
                            p.border_subtle
                        })
                        .hover(move |s| s.border_color(p.accent).bg(p.bg_hover))
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_1p5()
                        .cursor_pointer()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.select_discovered_model(m_id.clone(), apply_to_active, cx);
                        }))
                        .child(
                            div()
                                .font_family(font::MONO)
                                .text_size(px(11.0))
                                .text_color(if is_sel { p.success } else { p.text_primary })
                                .child(label),
                        )
                        .child(if let Some(owner) = &m.owned_by {
                            div()
                                .text_size(px(10.0))
                                .text_color(p.text_muted)
                                .child(owner.clone())
                                .into_any_element()
                        } else {
                            div().into_any_element()
                        })
                }))
                .into_any_element()
        } else {
            div().into_any_element()
        })
}

fn subtab_btn(
    id: &'static str,
    label: &'static str,
    active: bool,
    p: Palette,
    cx: &mut Context<DroidForgeApp>,
    on_click: impl Fn(&mut DroidForgeApp, &mut Context<DroidForgeApp>) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .px_2p5()
        .py_1()
        .rounded(px(radius::SM))
        .bg(if active { p.bg_active } else { p.bg_floating })
        .border_1()
        .border_color(if active { p.accent } else { p.border_subtle })
        .font_weight(if active {
            FontWeight::MEDIUM
        } else {
            FontWeight::NORMAL
        })
        .text_xs()
        .hover(move |s| s.bg(p.bg_hover))
        .text_color(if active { p.text_primary } else { p.text_muted })
        .cursor_pointer()
        .on_click(cx.listener(move |this, _, _, cx| on_click(this, cx)))
        .child(label)
}

fn small_btn(
    id: String,
    label: &'static str,
    color: gpui::Hsla,
    p: Palette,
    cx: &mut Context<DroidForgeApp>,
    on_click: impl Fn(&mut DroidForgeApp, &mut Context<DroidForgeApp>) + 'static,
) -> impl IntoElement {
    div()
        .id(SharedString::from(id))
        .px_2()
        .py_0p5()
        .rounded(px(radius::SM))
        .bg(p.bg_card)
        .border_1()
        .border_color(p.border)
        .hover(move |s| s.bg(p.bg_hover))
        .text_xs()
        .text_color(color)
        .cursor_pointer()
        .on_click(cx.listener(move |this, _, _, cx| on_click(this, cx)))
        .child(label)
}

fn small_action_btn(
    id: &'static str,
    label: &'static str,
    color: gpui::Hsla,
    p: Palette,
    cx: &mut Context<DroidForgeApp>,
    on_click: impl Fn(&mut DroidForgeApp, &mut Context<DroidForgeApp>) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .h(px(26.0))
        .px_2()
        .flex_none()
        .flex()
        .items_center()
        .rounded(px(radius::SM))
        .bg(p.bg_floating)
        .border_1()
        .border_color(p.border)
        .hover(move |s| s.bg(p.bg_hover))
        .text_xs()
        .text_color(color)
        .cursor_pointer()
        .on_click(cx.listener(move |this, _, _, cx| on_click(this, cx)))
        .child(label)
}

#[allow(clippy::too_many_arguments)]
fn labeled_field(
    label: &'static str,
    id: &'static str,
    value: &str,
    placeholder: &'static str,
    focused: bool,
    masked: bool,
    p: Palette,
    cx: &mut Context<DroidForgeApp>,
    field: FormField,
) -> impl IntoElement {
    div()
        .w_full()
        .min_w_0()
        .flex()
        .flex_col()
        .gap_1()
        .child(div().text_xs().text_color(p.text_secondary).child(label))
        .child(form_input_box(
            id,
            value,
            placeholder,
            focused,
            masked,
            p,
            cx,
            field,
        ))
}

#[allow(clippy::too_many_arguments)]
fn form_input_box(
    id: &'static str,
    value: &str,
    placeholder: &'static str,
    focused: bool,
    masked: bool,
    p: Palette,
    cx: &mut Context<DroidForgeApp>,
    field: FormField,
) -> impl IntoElement {
    let display = if value.is_empty() {
        placeholder.to_string()
    } else if masked {
        "•".repeat(value.chars().count().min(64))
    } else {
        value.to_string()
    };
    let text_with_cursor = if focused {
        if value.is_empty() {
            format!("| {placeholder}")
        } else {
            format!("{display}|")
        }
    } else {
        display
    };
    let color = if value.is_empty() {
        p.text_muted
    } else {
        p.text_primary
    };

    div()
        .id(id)
        .w_full()
        .min_w_0()
        .h(px(30.0))
        .px_2p5()
        .rounded(px(radius::SM))
        .bg(p.bg_editor)
        .border_1()
        .border_color(if focused { p.accent } else { p.border })
        .hover(move |s| s.border_color(if focused { p.accent } else { p.text_muted }))
        .flex()
        .items_center()
        .overflow_hidden()
        .text_xs()
        .text_color(color)
        .cursor_pointer()
        .on_click(cx.listener(move |this, _, window, cx| {
            window.focus(&this.form_focus_handle, cx);
            this.focus_form_field(field, cx);
        }))
        .child(text_with_cursor)
}
