//! Live Studio view backed by `ScrcpyManager`.
//!
//! Explicitly launches official `scrcpy` in a separate native window per device
//! (does not pretend an external SDL window is embedded inside GPUI).

use droidforge_domain::DeviceState;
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
                        .child(div().text_lg().child("Live Studio (scrcpy)"))
                        .child(
                            div()
                                .text_xs()
                                .text_color(p.text_muted)
                                .child(format!(
                                    "scrcpy status: {version_text} • Opens mirroring in a separate native window"
                                )),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .gap_2()
                        .children((!app.streaming_sessions.is_empty()).then(|| {
                            div()
                                .id("scrcpy-stop-all")
                                .px_3()
                                .py_1p5()
                                .rounded_sm()
                                .bg(p.danger)
                                .text_xs()
                                .text_color(p.bg_panel)
                                .cursor_pointer()
                                .on_click(cx.listener(|this, _, _, cx| this.stop_all_scrcpy(cx)))
                                .child("Stop All Sessions")
                        })),
                ),
        )
        .children((!scrcpy_available).then(|| {
            div()
                .px_3()
                .py_2()
                .rounded_sm()
                .bg(p.bg_card)
                .border_1()
                .border_color(p.warning)
                .text_xs()
                .text_color(p.warning)
                .child("scrcpy was not found on PATH. Install official scrcpy (https://github.com/Genymobile/scrcpy) to mirror connected Android devices.")
        }))
        .child(
            div()
                .flex_1()
                .p_3()
                .rounded_md()
                .bg(p.bg_card)
                .border_1()
                .border_color(p.border)
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .text_sm()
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
                                .rounded_sm()
                                .bg(p.bg_panel)
                                .border_1()
                                .border_color(if is_active { p.success } else { p.border })
                                .flex()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap_0p5()
                                        .child(div().text_sm().child(dev.display_name()))
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(p.text_muted)
                                                .child(format!("Serial: {}", dev.serial)),
                                        ),
                                )
                                .child(
                                    div()
                                        .id(gpui::SharedString::from(bid))
                                        .px_3()
                                        .py_1p5()
                                        .rounded_sm()
                                        .bg(if is_active { p.danger } else { p.accent })
                                        .text_xs()
                                        .text_color(p.bg_panel)
                                        .cursor_pointer()
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            if is_active {
                                                this.stop_scrcpy(serial_btn.clone(), cx);
                                            } else {
                                                this.start_scrcpy(serial_btn.clone(), cx);
                                            }
                                        }))
                                        .child(if is_active {
                                            "Stop Mirroring"
                                        } else {
                                            "Mirror in Window"
                                        }),
                                )
                                .into_any_element()
                        })
                        .collect()
                }),
        )
}
