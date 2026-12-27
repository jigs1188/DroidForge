//! AI Assistant & Provider Configuration view.
//!
//! Security rules:
//! - API keys are never persisted in SQLite and never rendered back from the OS keyring.
//! - Saved credentials show only a masked status indicator (`API key configured`).
//! - Remote providers require explicit user consent before sending source code or logs.

use droidforge_domain::AiProviderKind;
use gpui::{
    Context, InteractiveElement, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, div,
};

use crate::components::{icon_chip, status_badge};
use crate::state::{AiSubTab, DroidForgeApp, FormField};
use crate::theme::Palette;

pub fn render(
    app: &DroidForgeApp,
    p: Palette,
    cx: &mut Context<DroidForgeApp>,
) -> impl IntoElement {
    div()
        .size_full()
        .p_3()
        .bg(p.bg_editor)
        .flex()
        .flex_col()
        .gap_3()
        .track_focus(&app.form_focus_handle)
        .on_key_down(cx.listener(|this, event, _window, cx| {
            this.handle_form_key_down(event, cx);
        }))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .border_b_1()
                .border_color(p.border)
                .pb_2()
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_3()
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap_2()
                                .child(icon_chip("AI", p.purple, p))
                                .child(
                                    div()
                                        .text_sm()
                                        .text_color(p.text_primary)
                                        .child("AI Assistant"),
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
                            "Providers & API Keys",
                            app.ai_subtab == AiSubTab::Providers,
                            p,
                            cx,
                            |a, cx| a.set_ai_subtab(AiSubTab::Providers, cx),
                        )),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(p.text_muted)
                        .child("Credentials stored in OS keyring • never in SQLite"),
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
    let active_label = active
        .map(|s| format!("{} • {}", s.config.name, s.config.default_model))
        .unwrap_or_else(|| "No provider configured".to_string());

    div()
        .flex_1()
        .flex()
        .flex_col()
        .gap_2()
        .child(
            // Provider selector bar
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    div()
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
                                .rounded_sm()
                                .bg(if is_sel { p.bg_active } else { p.bg_card })
                                .border_1()
                                .border_color(if is_sel { p.accent } else { p.border })
                                .text_xs()
                                .cursor_pointer()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.select_ai_provider_by_id(id, cx);
                                }))
                                .child(format!("{} ({badge})", status.config.name))
                        })),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .gap_1p5()
                        .child(ide_btn(
                            "ai-open-cfg",
                            "Configure",
                            p.accent,
                            p,
                            cx,
                            |a, cx| a.set_ai_subtab(AiSubTab::Providers, cx),
                        ))
                        .child(ide_btn("ai-copy-last", "Copy Last", p.text_primary, p, cx, |a, cx| {
                            a.copy_last_ai_response(cx)
                        }))
                        .child(ide_btn("ai-clear-chat", "Clear", p.text_muted, p, cx, |a, cx| {
                            a.clear_ai_chat(cx)
                        })),
                ),
        )
        .child(
            // Consent + Quick Actions bar
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(if is_local {
                            div()
                                .px_2()
                                .py_1()
                                .rounded_sm()
                                .bg(p.bg_card)
                                .border_1()
                                .border_color(p.success)
                                .text_xs()
                                .text_color(p.success)
                                .child("Local Ollama (on-machine)")
                                .into_any_element()
                        } else {
                            div()
                                .id("ai-consent")
                                .px_2()
                                .py_1()
                                .rounded_sm()
                                .bg(p.bg_card)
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
                                    "Grant Remote Data Consent"
                                })
                                .into_any_element()
                        })
                        .child(div().text_xs().text_color(p.text_muted).child(active_label)),
                )
                .child(if app.ai_loading {
                    div()
                        .id("ai-cancel")
                        .px_3()
                        .py_1()
                        .rounded_sm()
                        .bg(p.danger)
                        .text_xs()
                        .text_color(p.bg_editor)
                        .cursor_pointer()
                        .on_click(cx.listener(|this, _, _, cx| this.cancel_ai_request(cx)))
                        .child("Stop Generation")
                        .into_any_element()
                } else {
                    div()
                        .flex()
                        .flex_row()
                        .gap_1p5()
                        .child(ide_btn(
                            "ai-explain-build",
                            "Explain Build Errors",
                            p.accent,
                            p,
                            cx,
                            |a, cx| a.explain_build_errors(cx),
                        ))
                        .child(ide_btn(
                            "ai-analyze-crash",
                            "Analyze Logcat",
                            p.text_primary,
                            p,
                            cx,
                            |a, cx| a.analyze_logcat_crash(cx),
                        ))
                        .child(ide_btn(
                            "ai-explain-code",
                            "Explain Editor Code",
                            p.text_primary,
                            p,
                            cx,
                            |a, cx| a.explain_selected_code(cx),
                        ))
                        .into_any_element()
                }),
        )
        .child(
            // Conversation history panel
            div()
                .flex_1()
                .p_3()
                .rounded_sm()
                .bg(p.bg_panel)
                .border_1()
                .border_color(p.border)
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
                        .child("Select a configured provider, pick an Android Studio starter prompt below, or type your own."),
                )
                .child(div().flex().flex_row().flex_wrap().gap_2().children(
                    studio_prompts.into_iter().map(|(id, title, prompt)| {
                        div()
                            .id(id)
                            .px_2p5()
                            .py_1p5()
                            .rounded_sm()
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
                                .p_2()
                                .rounded_sm()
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
                                                .text_color(if is_user { p.text_secondary } else { p.purple })
                                                .child(if is_user {
                                                    "You".to_string()
                                                } else {
                                                    format!("{} • {}", msg.provider_name, msg.model)
                                                }),
                                        )
                                        .child(
                                            div()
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
                    div().flex_1().child(form_input_box(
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
                .child(
                    div()
                        .id("ai-send-btn")
                        .px_3()
                        .py_1p5()
                        .rounded_sm()
                        .bg(p.accent)
                        .text_xs()
                        .text_color(p.bg_editor)
                        .cursor_pointer()
                        .on_click(cx.listener(|this, _, _, cx| this.send_ai_prompt(cx)))
                        .child("Send"),
                ),
        )
}

fn render_providers_tab(
    app: &DroidForgeApp,
    p: Palette,
    cx: &mut Context<DroidForgeApp>,
) -> impl IntoElement {
    div()
        .flex_1()
        .flex()
        .flex_row()
        .gap_3()
        .child(
            // Left column: Saved providers list
            div()
                .w(gpui::px(360.0))
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .text_xs()
                        .text_color(p.text_muted)
                        .child("Configured Providers"),
                )
                .child(if app.ai_providers.is_empty() {
                    div()
                        .p_3()
                        .rounded_sm()
                        .bg(p.bg_panel)
                        .border_1()
                        .border_color(p.border)
                        .text_xs()
                        .text_color(p.text_muted)
                        .child("No providers saved yet. Choose a provider on the right to configure.")
                        .into_any_element()
                } else {
                    div()
                        .flex()
                        .flex_col()
                        .gap_1p5()
                        .children(app.ai_providers.iter().map(|status| {
                            let id = status.config.id;
                            let is_default = app.settings.default_ai_provider_id == Some(id);
                            let is_editing = app.ai_editing_id == Some(id);
                            let key_label = if status.config.kind.is_local() {
                                "Local (no key required)"
                            } else if status.has_api_key {
                                "API key configured"
                            } else {
                                "API key missing"
                            };
                            let key_color = if status.config.kind.is_local() || status.has_api_key {
                                p.success
                            } else {
                                p.warning
                            };
                            let card_id = format!("ai-saved-{id}");
                            div()
                                .id(SharedString::from(card_id))
                                .p_2()
                                .rounded_sm()
                                .bg(if is_editing { p.bg_active } else { p.bg_panel })
                                .border_1()
                                .border_color(if is_editing { p.accent } else { p.border })
                                .flex()
                                .flex_col()
                                .gap_1()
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
                                                .child(icon_chip(
                                                    match status.config.kind {
                                                        AiProviderKind::OpenAi => "OA",
                                                        AiProviderKind::Anthropic => "AN",
                                                        AiProviderKind::Gemini => "GM",
                                                        AiProviderKind::Ollama => "OL",
                                                        AiProviderKind::OpenAiCompatible => "CP",
                                                    },
                                                    match status.config.kind {
                                                        AiProviderKind::OpenAi => p.success,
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
                                                        .text_color(p.text_primary)
                                                        .child(status.config.name.clone()),
                                                )
                                                .child(if is_default {
                                                    status_badge("Default", p.purple, p).into_any_element()
                                                } else {
                                                    div().into_any_element()
                                                }),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(p.text_muted)
                                                .child(status.config.kind.label()),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .flex_row()
                                        .justify_between()
                                        .text_xs()
                                        .child(
                                            div()
                                                .text_color(p.text_secondary)
                                                .child(status.config.default_model.clone()),
                                        )
                                        .child(div().text_color(key_color).child(key_label)),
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
            // Right column: Add / Edit Provider Form + Ollama Discovery
            div()
                .flex_1()
                .p_3()
                .rounded_sm()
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
                        .child(if app.ai_editing_id.is_some() {
                            format!("Edit Provider ({})", app.ai_form_kind.label())
                        } else {
                            "Add New Provider".to_string()
                        }),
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
                                .px_2()
                                .py_1()
                                .rounded_sm()
                                .bg(if active { p.bg_active } else { p.bg_card })
                                .border_1()
                                .border_color(if active { p.accent } else { p.border })
                                .text_xs()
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
                    "e.g. OpenAI Production",
                    app.active_form_field == Some(FormField::AiProviderName),
                    false,
                    p,
                    cx,
                    FormField::AiProviderName,
                ))
                .child(labeled_field(
                    "Base URL",
                    "ai-fld-url",
                    &app.ai_form_base_url,
                    app.ai_form_kind.default_base_url(),
                    app.active_form_field == Some(FormField::AiProviderBaseUrl),
                    false,
                    p,
                    cx,
                    FormField::AiProviderBaseUrl,
                ))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(labeled_field(
                            "Model ID (manual entry or quick preset below)",
                            "ai-fld-model",
                            &app.ai_form_model,
                            app.ai_form_kind.default_model(),
                            app.active_form_field == Some(FormField::AiProviderModel),
                            false,
                            p,
                            cx,
                            FormField::AiProviderModel,
                        ))
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .flex_wrap()
                                .gap_1()
                                .children(app.ai_form_kind.suggested_models().iter().copied().map(
                                    |m| {
                                        let m_str = m.to_string();
                                        let bid = format!("ai-mdl-{m}");
                                        div()
                                            .id(SharedString::from(bid))
                                            .px_2()
                                            .py_0p5()
                                            .rounded_sm()
                                            .bg(p.bg_card)
                                            .border_1()
                                            .border_color(if app.ai_form_model == m {
                                                p.accent
                                            } else {
                                                p.border
                                            })
                                            .text_xs()
                                            .cursor_pointer()
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.set_ai_form_model(m_str.clone(), cx);
                                            }))
                                            .child(m)
                                    },
                                )),
                        ),
                )
                .child(if app.ai_form_kind != AiProviderKind::Ollama {
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(p.text_secondary)
                                        .child(if app.ai_form_kind == AiProviderKind::OpenAiCompatible {
                                            "API Key (optional for local OpenAI-compatible servers)"
                                        } else {
                                            "API Key (stored ONLY in OS keyring; leave blank to keep existing)"
                                        }),
                                )
                                .child(ide_btn(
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
                            "Click here and paste API key (Ctrl+V)...",
                            app.active_form_field == Some(FormField::AiProviderApiKey),
                            !app.ai_form_show_key,
                            p,
                            cx,
                            FormField::AiProviderApiKey,
                        ))
                        .into_any_element()
                } else {
                    // Ollama local model discovery
                    div()
                        .p_2()
                        .rounded_sm()
                        .bg(p.bg_card)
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
                                        .text_xs()
                                        .text_color(p.text_primary)
                                        .child("Ollama Installed Models"),
                                )
                                .child(ide_btn(
                                    "ai-ollama-refresh",
                                    "Refresh Models",
                                    p.accent,
                                    p,
                                    cx,
                                    |a, cx| a.refresh_ollama_models(cx),
                                )),
                        )
                        .child(if let Some(status) = &app.ollama_models_status {
                            div()
                                .text_xs()
                                .text_color(p.text_muted)
                                .child(status.clone())
                                .into_any_element()
                        } else {
                            div()
                                .text_xs()
                                .text_color(p.text_muted)
                                .child("Click Refresh Models to query /api/tags on the Ollama server.")
                                .into_any_element()
                        })
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .flex_wrap()
                                .gap_1()
                                .children(app.ollama_models.iter().map(|m| {
                                    let m_str = m.clone();
                                    let mid = format!("oll-mdl-{m}");
                                    div()
                                        .id(SharedString::from(mid))
                                        .px_2()
                                        .py_0p5()
                                        .rounded_sm()
                                        .bg(p.bg_panel)
                                        .border_1()
                                        .border_color(if app.ai_form_model == *m {
                                            p.success
                                        } else {
                                            p.border
                                        })
                                        .text_xs()
                                        .cursor_pointer()
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.set_ai_form_model(m_str.clone(), cx);
                                        }))
                                        .child(m.clone())
                                })),
                        )
                        .into_any_element()
                })
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .gap_2()
                        .pt_1()
                        .child(
                            div()
                                .id("ai-save-prov")
                                .px_3()
                                .py_1p5()
                                .rounded_sm()
                                .bg(p.accent)
                                .text_xs()
                                .text_color(p.bg_editor)
                                .cursor_pointer()
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.save_ai_provider_form(cx);
                                }))
                                .child("Save Provider"),
                        )
                        .child(if let Some(edit_id) = app.ai_editing_id {
                            ide_btn(
                                "ai-test-editing",
                                "Test Connection",
                                p.success,
                                p,
                                cx,
                                move |a, cx| a.test_ai_provider(edit_id, cx),
                            )
                            .into_any_element()
                        } else {
                            div().into_any_element()
                        })
                        .child(ide_btn(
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
        .rounded_sm()
        .bg(if active { p.bg_active } else { p.bg_panel })
        .border_1()
        .border_color(if active { p.accent } else { p.border })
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
        .px_1p5()
        .py_0p5()
        .rounded_sm()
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
        .px_2p5()
        .py_1p5()
        .rounded_sm()
        .bg(p.bg_editor)
        .border_1()
        .border_color(if focused { p.accent } else { p.border })
        .text_xs()
        .text_color(color)
        .cursor_pointer()
        .on_click(cx.listener(move |this, _, _, cx| {
            this.focus_form_field(field, cx);
        }))
        .child(text_with_cursor)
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
