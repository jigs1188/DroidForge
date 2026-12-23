//! Real-time Logcat viewer with severity filtering, crash/ANR filter, pause/resume, and export.

use droidforge_domain::LogLevel;
use gpui::{
    Context, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement, Styled,
    div,
};

use crate::state::DroidForgeApp;
use crate::theme::Palette;

pub fn render(
    app: &DroidForgeApp,
    p: Palette,
    cx: &mut Context<DroidForgeApp>,
) -> impl IntoElement {
    let streaming = app.logcat_streaming_serial.is_some();
    let mut visible: Vec<_> = app
        .logcat_entries
        .iter()
        .rev()
        .filter(|e| e.level >= app.logcat_min_level)
        .filter(|e| !app.logcat_only_crashes || e.is_crash || e.is_anr)
        .take(40)
        .cloned()
        .collect();
    visible.reverse();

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
                        .child(div().text_lg().child("Logcat"))
                        .child(
                            div()
                                .text_xs()
                                .text_color(p.text_muted)
                                .child(format!(
                                    "Buffered: {} (bounded) • Status: {}",
                                    app.logcat_entries.len(),
                                    if streaming {
                                        if app.logcat_paused { "Paused" } else { "Streaming" }
                                    } else {
                                        "Stopped"
                                    }
                                )),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .gap_2()
                        .child(if streaming {
                            log_btn("lc-stop", "Stop", p.danger, p, cx, |a, cx| {
                                a.stop_logcat(cx)
                            })
                            .into_any_element()
                        } else {
                            log_btn("lc-start", "Start Stream", p.accent, p, cx, |a, cx| {
                                a.start_logcat(cx)
                            })
                            .into_any_element()
                        })
                        .child(log_btn(
                            "lc-pause",
                            if app.logcat_paused { "Resume" } else { "Pause" },
                            p.text_primary,
                            p,
                            cx,
                            |a, cx| a.toggle_logcat_pause(cx),
                        ))
                        .child(log_btn("lc-clear", "Clear", p.text_primary, p, cx, |a, cx| {
                            a.clear_logcat(cx)
                        }))
                        .child(log_btn("lc-export", "Export", p.text_primary, p, cx, |a, cx| {
                            a.export_logcat_dialog(cx)
                        })),
                ),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .gap_2()
                .children(
                    [
                        LogLevel::Verbose,
                        LogLevel::Debug,
                        LogLevel::Info,
                        LogLevel::Warn,
                        LogLevel::Error,
                        LogLevel::Fatal,
                    ]
                    .into_iter()
                    .map(|lvl| {
                        let active = app.logcat_min_level == lvl;
                        let lid = format!("lc-lvl-{}", lvl.short());
                        div()
                            .id(gpui::SharedString::from(lid))
                            .px_2()
                            .py_1()
                            .rounded_sm()
                            .bg(if active { p.bg_active } else { p.bg_card })
                            .border_1()
                            .border_color(if active { p.accent } else { p.border })
                            .text_xs()
                            .cursor_pointer()
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.set_logcat_level(lvl, cx);
                            }))
                            .child(lvl.short())
                    }),
                )
                .child(
                    div()
                        .id("lc-crashes")
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .bg(if app.logcat_only_crashes {
                            p.bg_active
                        } else {
                            p.bg_card
                        })
                        .border_1()
                        .border_color(if app.logcat_only_crashes {
                            p.danger
                        } else {
                            p.border
                        })
                        .text_xs()
                        .text_color(if app.logcat_only_crashes {
                            p.danger
                        } else {
                            p.text_secondary
                        })
                        .cursor_pointer()
                        .on_click(cx.listener(|this, _, _, cx| this.toggle_logcat_crashes_only(cx)))
                        .child("Crashes / ANRs Only"),
                ),
        )
        .child(
            div()
                .flex_1()
                .p_2()
                .rounded_md()
                .bg(p.bg_panel)
                .border_1()
                .border_color(p.border)
                .flex()
                .flex_col()
                .gap_0p5()
                .overflow_hidden()
                .children(if visible.is_empty() {
                    vec![
                        div()
                            .p_3()
                            .text_xs()
                            .text_color(p.text_muted)
                            .child("No Logcat entries matching current filters. Connect an Android device and click Start Stream.")
                            .into_any_element(),
                    ]
                } else {
                    visible
                        .into_iter()
                        .map(|e| {
                            let color = if e.is_crash || e.is_anr {
                                p.danger
                            } else {
                                match e.level {
                                    LogLevel::Error | LogLevel::Fatal => p.danger,
                                    LogLevel::Warn => p.warning,
                                    LogLevel::Info => p.text_primary,
                                    _ => p.text_secondary,
                                }
                            };
                            let badge = if e.is_crash {
                                " [CRASH]"
                            } else if e.is_anr {
                                " [ANR]"
                            } else {
                                ""
                            };
                            div()
                                .text_xs()
                                .text_color(color)
                                .child(format!(
                                    "{} {:>5} {} {}: {}{badge}",
                                    e.timestamp_raw, e.pid, e.level.short(), e.tag, e.message
                                ))
                                .into_any_element()
                        })
                        .collect()
                }),
        )
}

fn log_btn(
    id: &'static str,
    label: &'static str,
    fg: gpui::Hsla,
    p: Palette,
    cx: &mut Context<DroidForgeApp>,
    on_click: impl Fn(&mut DroidForgeApp, &mut Context<DroidForgeApp>) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .px_3()
        .py_1p5()
        .rounded_sm()
        .bg(p.bg_card)
        .border_1()
        .border_color(p.border)
        .text_xs()
        .text_color(fg)
        .cursor_pointer()
        .on_click(cx.listener(move |this, _, _, cx| on_click(this, cx)))
        .child(label)
}
