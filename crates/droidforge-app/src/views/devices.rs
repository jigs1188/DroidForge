//! Devices workspace view with real ADB actions, selection, unauthorized guidance,
//! screenshot capture, app launch, and explicit opt-in Mock ADB toggle.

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
    let mock_active = app.settings.use_mock_adb_when_unavailable;
    let has_unauthorized = app
        .devices
        .iter()
        .any(|d| d.state == DeviceState::Unauthorized);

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
                        .child(div().text_lg().child("Devices"))
                        .child(
                            div()
                                .text_xs()
                                .text_color(p.text_muted)
                                .child("Physical USB, wireless TCP/IP, and emulator devices via ADB."),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .gap_2()
                        .child(
                            div()
                                .id("dev-restart-adb")
                                .px_3()
                                .py_1p5()
                                .rounded_sm()
                                .bg(p.bg_card)
                                .border_1()
                                .border_color(p.border)
                                .text_xs()
                                .text_color(p.text_primary)
                                .cursor_pointer()
                                .on_click(cx.listener(|this, _, _, cx| this.restart_adb_server(cx)))
                                .child("Restart ADB"),
                        )
                        .child(
                            div()
                                .id("dev-toggle-mock")
                                .px_3()
                                .py_1p5()
                                .rounded_sm()
                                .bg(p.bg_card)
                                .border_1()
                                .border_color(if mock_active { p.warning } else { p.border })
                                .text_xs()
                                .text_color(if mock_active { p.warning } else { p.text_primary })
                                .cursor_pointer()
                                .on_click(cx.listener(|this, _, _, cx| this.toggle_mock_adb(cx)))
                                .child(if mock_active {
                                    "Switch to Live ADB"
                                } else {
                                    "Enable Mock ADB (Dev)"
                                }),
                        )
                        .child(
                            div()
                                .id("dev-refresh")
                                .px_3()
                                .py_1p5()
                                .rounded_sm()
                                .bg(p.accent)
                                .text_xs()
                                .text_color(p.bg_panel)
                                .cursor_pointer()
                                .on_click(cx.listener(|this, _, _, cx| this.refresh_devices(cx)))
                                .child("Refresh"),
                        ),
                ),
        )
        .children(has_unauthorized.then(|| {
            div()
                .px_3()
                .py_2()
                .rounded_sm()
                .bg(p.bg_card)
                .border_1()
                .border_color(p.warning)
                .text_xs()
                .text_color(p.warning)
                .child("Unauthorized device detected: Unlock the Android phone, accept the USB debugging RSA prompt, then click Refresh.")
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
                .children(if app.devices.is_empty() {
                    vec![
                        div()
                            .p_4()
                            .text_xs()
                            .text_color(p.text_muted)
                            .child("No Android devices detected. Connect a device with USB debugging enabled and click Refresh, or enable Mock ADB for UI development.")
                            .into_any_element(),
                    ]
                } else {
                    app.devices
                        .iter()
                        .map(|dev| {
                            let is_selected = app.selected_device_serial.as_deref() == Some(&dev.serial);
                            let state_color = match dev.state {
                                DeviceState::Online => p.success,
                                DeviceState::Unauthorized => p.warning,
                                DeviceState::Offline => p.danger,
                                _ => p.text_secondary,
                            };
                            let mock_tag = if dev.is_mock { " [MOCK]" } else { "" };
                            let serial_sel = dev.serial.clone();
                            let serial_shot = dev.serial.clone();
                            let serial_launch = dev.serial.clone();
                            let serial_apk = dev.serial.clone();
                            let is_online = dev.state == DeviceState::Online;

                            div()
                                .p_3()
                                .rounded_sm()
                                .bg(if is_selected { p.bg_active } else { p.bg_panel })
                                .border_1()
                                .border_color(if is_selected { p.accent } else { p.border })
                                .flex()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .child(
                                    div()
                                        .id(gpui::SharedString::from(format!("sel-dev-{}", dev.serial)))
                                        .flex()
                                        .flex_col()
                                        .gap_0p5()
                                        .cursor_pointer()
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.select_device(serial_sel.clone(), cx);
                                        }))
                                        .child(
                                            div()
                                                .text_sm()
                                                .child(format!("{}{mock_tag}", dev.display_name())),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(p.text_muted)
                                                .child(format!("Serial: {}", dev.serial)),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(p.text_secondary)
                                                .child(format!(
                                                    "Android {} • API {} • {:?}",
                                                    dev.android_version.as_deref().unwrap_or("—"),
                                                    dev.sdk_level
                                                        .map(|s| s.to_string())
                                                        .unwrap_or_else(|| "—".to_string()),
                                                    dev.transport
                                                )),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .gap_2()
                                        .children(is_online.then(|| {
                                            div()
                                                .id(gpui::SharedString::from(format!("apk-{}", dev.serial)))
                                                .px_2()
                                                .py_1()
                                                .rounded_sm()
                                                .bg(p.bg_card)
                                                .border_1()
                                                .border_color(p.accent)
                                                .text_xs()
                                                .text_color(p.accent)
                                                .cursor_pointer()
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.install_apk_dialog(serial_apk.clone(), cx);
                                                }))
                                                .child("Install APK...")
                                        }))
                                        .children(is_online.then(|| {
                                            div()
                                                .id(gpui::SharedString::from(format!("shot-{}", dev.serial)))
                                                .px_2()
                                                .py_1()
                                                .rounded_sm()
                                                .bg(p.bg_card)
                                                .border_1()
                                                .border_color(p.border)
                                                .text_xs()
                                                .cursor_pointer()
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.capture_screenshot(serial_shot.clone(), cx);
                                                }))
                                                .child("Screenshot")
                                        }))
                                        .children(is_online.then(|| {
                                            div()
                                                .id(gpui::SharedString::from(format!("launch-{}", dev.serial)))
                                                .px_2()
                                                .py_1()
                                                .rounded_sm()
                                                .bg(p.bg_card)
                                                .border_1()
                                                .border_color(p.border)
                                                .text_xs()
                                                .cursor_pointer()
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.launch_selected_app(serial_launch.clone(), cx);
                                                }))
                                                .child("Launch App")
                                        }))
                                        .child(
                                            div()
                                                .px_2()
                                                .py_1()
                                                .rounded_sm()
                                                .bg(p.bg_card)
                                                .border_1()
                                                .border_color(state_color)
                                                .text_xs()
                                                .text_color(state_color)
                                                .child(dev.state.label()),
                                        ),
                                )
                                .into_any_element()
                        })
                        .collect()
                }),
        )
}
