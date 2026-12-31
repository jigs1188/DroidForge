//! Devices workspace view with real ADB actions, selection, unauthorized guidance,
//! screenshot capture, app launch, and explicit opt-in Mock ADB toggle.

use droidforge_domain::DeviceState;
use gpui::{
    Context, FontWeight, InteractiveElement, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, div, px,
};

use crate::components::{ide_accent_icon_btn, ide_btn, ide_icon_btn, status_badge};
use crate::icons;
use crate::state::DroidForgeApp;
use crate::theme::{Palette, font, radius};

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
                                .child(icons::icon(icons::SMARTPHONE, 16.0, p.android)),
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
                                        .child("Device Manager"),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(p.text_muted)
                                        .child("Physical USB, wireless TCP/IP, and emulator devices via ADB."),
                                ),
                        ),
                )
                .child(
                    div()
                        .flex_none()
                        .flex()
                        .flex_row()
                        .gap_1p5()
                        .child(ide_btn("dev-restart-adb", "Restart ADB", p, cx, |this, cx| {
                            this.restart_adb_server(cx)
                        }))
                        .child(ide_btn(
                            "dev-toggle-mock",
                            if mock_active {
                                "Switch to Live ADB"
                            } else {
                                "Mock ADB (Dev)"
                            },
                            p,
                            cx,
                            |this, cx| this.toggle_mock_adb(cx),
                        ))
                        .child(ide_accent_icon_btn(
                            "dev-refresh",
                            icons::REFRESH,
                            "Refresh",
                            p.accent,
                            p.bg_editor,
                            cx,
                            |this, cx| this.refresh_devices(cx),
                        )),
                ),
        )
        .children(has_unauthorized.then(|| {
            div()
                .px_3()
                .py_2()
                .rounded(px(radius::SM))
                .bg(p.bg_panel)
                .border_1()
                .border_color(p.warning)
                .text_xs()
                .text_color(p.warning)
                .child("Unauthorized device detected: Unlock the Android phone, accept the USB debugging RSA prompt, then click Refresh.")
        }))
        .child(
            div()
                .id("devices-scroll")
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
                .overflow_y_scroll()
                .children(if app.devices.is_empty() {
                    vec![
                        div()
                            .p_6()
                            .text_xs()
                            .text_color(p.text_muted)
                            .child("No Android devices detected. Connect a device with USB debugging enabled and click Refresh, or enable Mock ADB for UI testing.")
                            .into_any_element(),
                    ]
                } else {
                    app.devices
                        .iter()
                        .map(|dev| {
                            let is_selected = app.selected_device_serial.as_deref() == Some(&dev.serial);
                            let state_color = match dev.state {
                                DeviceState::Online => p.android,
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
                                .rounded(px(radius::SM))
                                .bg(if is_selected { p.bg_active } else { p.bg_panel })
                                .border_1()
                                .border_color(if is_selected { p.accent } else { p.border })
                                .flex()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .gap_3()
                                .child(
                                    div()
                                        .id(SharedString::from(format!("sel-dev-{}", dev.serial)))
                                        .flex_1()
                                        .min_w_0()
                                        .flex()
                                        .flex_col()
                                        .gap_0p5()
                                        .cursor_pointer()
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.select_device(serial_sel.clone(), cx);
                                        }))
                                        .child(
                                            div()
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_sm()
                                                .text_color(p.text_primary)
                                                .child(format!("{}{mock_tag}", dev.display_name())),
                                        )
                                        .child(
                                            div()
                                                .font_family(font::MONO)
                                                .text_size(px(11.0))
                                                .text_color(p.text_muted)
                                                .child(format!("Serial: {}", dev.serial)),
                                        )
                                        .child(
                                            div()
                                                .font_family(font::MONO)
                                                .text_size(px(11.0))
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
                                        .flex_none()
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .gap_1p5()
                                        .children(is_online.then(|| {
                                            ide_icon_btn(
                                                SharedString::from(format!("apk-{}", dev.serial)),
                                                icons::LAYERS,
                                                p.accent,
                                                "Install APK",
                                                p,
                                                cx,
                                                move |this, cx| {
                                                    this.install_apk_dialog(serial_apk.clone(), cx);
                                                },
                                            )
                                        }))
                                        .children(is_online.then(|| {
                                            ide_btn(
                                                SharedString::from(format!("shot-{}", dev.serial)),
                                                "Screenshot",
                                                p,
                                                cx,
                                                move |this, cx| {
                                                    this.capture_screenshot(serial_shot.clone(), cx);
                                                },
                                            )
                                        }))
                                        .children(is_online.then(|| {
                                            ide_btn(
                                                SharedString::from(format!("launch-{}", dev.serial)),
                                                "Launch",
                                                p,
                                                cx,
                                                move |this, cx| {
                                                    this.launch_selected_app(
                                                        serial_launch.clone(),
                                                        cx,
                                                    );
                                                },
                                            )
                                        }))
                                        .child(status_badge(dev.state.label(), state_color, p)),
                                )
                                .into_any_element()
                        })
                        .collect()
                }),
        )
}
