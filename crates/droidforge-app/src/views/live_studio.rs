//! Live Studio view backed by `ScrcpyManager`.
//!
//! Explicitly launches official `scrcpy` in a separate native window per device.

use droidforge_domain::DeviceState;
use gpui::{Context, FontWeight, IntoElement, ParentElement, SharedString, Styled, div, px};

use crate::components::ide_accent_btn;
use crate::icons;
use crate::state::DroidForgeApp;
use crate::theme::{Palette, font, radius};

pub fn render(
    app: &DroidForgeApp,
    p: Palette,
    cx: &mut Context<DroidForgeApp>,
) -> impl IntoElement {
    let scrcpy_available = app
        .readiness
        .as_ref()
        .map(|r| r.scrcpy_available)
        .unwrap_or(false);
    let version_text = app
        .scrcpy_version
        .as_deref()
        .unwrap_or(if scrcpy_available {
            "detected"
        } else {
            "not found"
        });

    let online_devices: Vec<_> = app
        .devices
        .iter()
        .filter(|d| d.state == DeviceState::Online)
        .collect();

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
                                .child(icons::icon(icons::CAST, 16.0, p.cyan)),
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
                                        .child("Live Studio (scrcpy)"),
                                )
                                .child(
                                    div()
                                        .font_family(font::MONO)
                                        .text_size(px(11.0))
                                        .text_color(p.text_muted)
                                        .child(format!(
                                            "scrcpy status: {version_text} • Opens mirroring in a separate native window"
                                        )),
                                ),
                        ),
                )
                .child(
                    div()
                        .flex_none()
                        .flex()
                        .flex_row()
                        .gap_2()
                        .children((!app.streaming_sessions.is_empty()).then(|| {
                            ide_accent_btn(
                                "scrcpy-stop-all",
                                "Stop All Sessions",
                                p.danger,
                                p.bg_app,
                                cx,
                                |this, cx| this.stop_all_scrcpy(cx),
                            )
                        })),
                ),
        )
        .children((!scrcpy_available).then(|| {
            div()
                .px_3()
                .py_2()
                .rounded(px(radius::SM))
                .bg(p.bg_panel)
                .border_1()
                .border_color(p.warning)
                .text_xs()
                .text_color(p.warning)
                .child("scrcpy was not found on PATH. Install official scrcpy (https://github.com/Genymobile/scrcpy) to mirror connected Android devices.")
        }))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .min_h_0()
                .p_3()
                .rounded(px(radius::CARD))
                .bg(p.bg_sidebar)
                .border_1()
                .border_color(p.border)
                .flex()
                .flex_col()
                .gap_2()
                .overflow_hidden()
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_xs()
                        .text_color(p.text_primary)
                        .child(format!("Online Devices ({})", online_devices.len())),
                )
                .children(if online_devices.is_empty() {
                    vec![
                        div()
                            .text_xs()
                            .text_color(p.text_muted)
                            .child("No online Android devices available for mirroring. Connect a device via USB debugging and refresh Devices.")
                            .into_any_element(),
                    ]
                } else {
                    online_devices
                        .into_iter()
                        .map(|dev| {
                            let is_active = app
                                .streaming_sessions
                                .iter()
                                .any(|s| s.device_serial == dev.serial);
                            let serial_btn = dev.serial.clone();
                            let bid = format!("scrcpy-btn-{}", dev.serial);
                            div()
                                .p_3()
                                .rounded(px(radius::SM))
                                .bg(p.bg_panel)
                                .border_1()
                                .border_color(if is_active { p.android } else { p.border })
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
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_sm()
                                                .text_color(p.text_primary)
                                                .child(dev.display_name()),
                                        )
                                        .child(
                                            div()
                                                .font_family(font::MONO)
                                                .text_size(px(11.0))
                                                .text_color(p.text_muted)
                                                .child(format!("Serial: {}", dev.serial)),
                                        ),
                                )
                                .child(ide_accent_btn(
                                    SharedString::from(bid),
                                    if is_active {
                                        "Stop Mirroring"
                                    } else {
                                        "Mirror in Window"
                                    },
                                    if is_active { p.danger } else { p.accent },
                                    p.bg_app,
                                    cx,
                                    move |this, cx| {
                                        if is_active {
                                            this.stop_scrcpy(serial_btn.clone(), cx);
                                        } else {
                                            this.start_scrcpy(serial_btn.clone(), cx);
                                        }
                                    },
                                ))
                                .into_any_element()
                        })
                        .collect()
                }),
        )
}
