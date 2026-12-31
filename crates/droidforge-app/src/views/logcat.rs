//! Real-time Logcat viewer with severity filtering, crash/ANR filter, pause/resume, and export.

use droidforge_domain::LogLevel;
use gpui::{
    Context, FontWeight, InteractiveElement, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, div, px,
};

use crate::components::{ide_accent_icon_btn, ide_btn};
use crate::icons;
use crate::state::DroidForgeApp;
use crate::theme::{Palette, font, radius};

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
        .take(200)
        .cloned()
        .collect();
    visible.reverse();

    div()
        .size_full()
        .min_w_0()
        .min_h_0()
        .flex()
        .flex_col()
        .gap_3()
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap_3()
                .child(
                    div()
                        .min_w_0()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_2p5()
                        .child(
                            div()
                                .w(px(32.0))
                                .h(px(32.0))
                                .flex_none()
                                .rounded(px(radius::MD))
                                .bg(p.bg_floating)
                                .border_1()
                                .border_color(p.border)
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(icons::icon(icons::LOGCAT, 16.0, p.cyan)),
                        )
                        .child(
                            div()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .gap_0p5()
                                .child(
                                    div()
                                        .font_weight(FontWeight::BOLD)
                                        .text_base()
                                        .text_color(p.text_primary)
                                        .child("Logcat"),
                                )
                                .child(
                                    div()
                                        .font_family(font::MONO)
                                        .text_size(px(11.0))
                                        .text_color(p.text_muted)
                                        .child(format!(
                                            "Buffered: {} (bounded) • Status: {}",
                                            app.logcat_entries.len(),
                                            if streaming {
                                                if app.logcat_paused {
                                                    "Paused"
                                                } else {
                                                    "Streaming"
                                                }
                                            } else {
                                                "Stopped"
                                            }
                                        )),
                                ),
                        ),
                )
                .child(
                    div()
                        .flex_none()
                        .flex()
                        .flex_row()
                        .gap_1p5()
                        .child(if streaming {
                            crate::components::ide_accent_btn(
                                "lc-stop",
                                "Stop",
                                p.danger,
                                p.bg_app,
                                cx,
                                |a, cx| a.stop_logcat(cx),
                            )
                            .into_any_element()
                        } else {
                            ide_accent_icon_btn(
                                "lc-start",
                                icons::PLAY,
                                "Start Stream",
                                p.android,
                                p.bg_app,
                                cx,
                                |a, cx| a.start_logcat(cx),
                            )
                            .into_any_element()
                        })
                        .child(ide_btn(
                            "lc-pause",
                            if app.logcat_paused { "Resume" } else { "Pause" },
                            p,
                            cx,
                            |a, cx| a.toggle_logcat_pause(cx),
                        ))
                        .child(ide_btn("lc-clear", "Clear", p, cx, |a, cx| {
                            a.clear_logcat(cx)
                        }))
                        .child(ide_btn("lc-export", "Export", p, cx, |a, cx| {
                            a.export_logcat_dialog(cx)
                        })),
                ),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .gap_1p5()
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
                            .id(SharedString::from(lid))
                            .px_2p5()
                            .py_1()
                            .rounded(px(radius::SM))
                            .bg(if active { p.bg_active } else { p.bg_panel })
                            .border_1()
                            .border_color(if active { p.accent } else { p.border })
                            .font_family(font::MONO)
                            .text_size(px(11.0))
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
                        .px_2p5()
                        .py_1()
                        .rounded(px(radius::SM))
                        .bg(if app.logcat_only_crashes {
                            p.bg_active
                        } else {
                            p.bg_panel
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
                .id("logcat-scroll")
                .flex_1()
                .min_w_0()
                .min_h_0()
                .p_3()
                .rounded(px(radius::CARD))
                .bg(p.bg_sidebar)
                .border_1()
                .border_color(p.border)
                .font_family(font::MONO)
                .flex()
                .flex_col()
                .gap_0p5()
                .overflow_y_scroll()
                .children(if visible.is_empty() {
                    vec![
                        div()
                            .p_3()
                            .font_family(font::UI)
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
                                .text_size(px(11.0))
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
