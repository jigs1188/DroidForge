//! DroidForge desktop application entry point (GPUI 0.3.0).

#![cfg_attr(windows, windows_subsystem = "windows")]

mod components;
mod dialogs;
mod editor;
mod icons;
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

            let bounds = Bounds::centered(None, size(px(1200.0), px(740.0)), cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(880.0), px(580.0))),
                titlebar: Some(TitlebarOptions {
                    title: Some("DroidForge".into()),
                    appears_transparent: false,
                    traffic_light_position: None,
                }),
                ..Default::default()
            };

            let args: Vec<String> = std::env::args().collect();
            let start_in_ide = args.iter().any(|arg| arg == "--ide");
            let start_in_ai = args.iter().any(|arg| arg == "--ai");
            let start_in_ai_providers = args.iter().any(|arg| arg == "--ai-providers");
            let start_in_build = args.iter().any(|arg| arg == "--build");
            let start_in_settings = args.iter().any(|arg| arg == "--settings");
            let auto_sync_gradle = args.iter().any(|arg| arg == "--sync-gradle");
            let cli_project = args
                .windows(2)
                .find(|w| w[0] == "--project")
                .map(|w| std::path::PathBuf::from(&w[1]));
            cx.open_window(options, move |_window, cx| {
                cx.new(|cx| {
                    let mut app = DroidForgeApp::new(cx);
                    if start_in_ai_providers {
                        app.force_ide_start = true;
                        app.active_section = droidforge_domain::NavSection::AiAssistant;
                        app.ai_subtab = state::AiSubTab::Providers;
                        app.keep_cli_section = true;
                    } else if start_in_ai {
                        app.force_ide_start = true;
                        app.active_section = droidforge_domain::NavSection::AiAssistant;
                        app.keep_cli_section = true;
                    } else if start_in_build {
                        app.force_ide_start = true;
                        app.active_section = droidforge_domain::NavSection::BuildManager;
                        app.keep_cli_section = true;
                    } else if start_in_settings {
                        app.force_ide_start = true;
                        app.active_section = droidforge_domain::NavSection::Settings;
                        app.keep_cli_section = true;
                    } else if start_in_ide {
                        app.force_ide_start = true;
                        app.active_section = droidforge_domain::NavSection::Inspector;
                    }
                    if let Some(proj_path) = cli_project.filter(|p| p.is_dir()) {
                        app.force_ide_start = true;
                        app.pending_auto_sync_gradle = auto_sync_gradle;
                        app.pending_open_project_path = Some(proj_path.clone());
                        app.send(droidforge_domain::AppCommand::RegisterProject {
                            path: proj_path,
                        });
                    }
                    app
                })
            })
            .detach();
            cx.activate(true);
        });
}
