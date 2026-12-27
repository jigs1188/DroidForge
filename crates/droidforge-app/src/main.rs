//! DroidForge desktop application entry point (GPUI 0.3.0).

#![cfg_attr(windows, windows_subsystem = "windows")]

mod components;
mod dialogs;
mod editor;
mod state;
mod theme;
mod views;

use gpui::{
    App, AppContext, Bounds, QuitMode, TitlebarOptions, WindowBounds, WindowOptions, px, size,
};
use tracing_subscriber::EnvFilter;

use crate::state::DroidForgeApp;

fn init_tracing() {
    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("info,droidforge=debug"));
    let _ = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_target(true)
        .try_init();
}

fn main() {
    init_tracing();

    gpui_platform::application()
        .with_quit_mode(QuitMode::LastWindowClosed)
        .run(|cx: &mut App| {
            if let Err(err) = cx.text_system().add_fonts(theme::load_bundled_fonts()) {
                tracing::warn!("failed to register bundled studio fonts: {err}");
            }

            let bounds = Bounds::centered(None, size(px(1420.0), px(880.0)), cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(1024.0), px(660.0))),
                titlebar: Some(TitlebarOptions {
                    title: Some("DroidForge — Android Studio".into()),
                    appears_transparent: false,
                    traffic_light_position: None,
                }),
                ..Default::default()
            };

            cx.open_window(options, |_window, cx| cx.new(DroidForgeApp::new))
                .detach();
            cx.activate(true);
        });
}
