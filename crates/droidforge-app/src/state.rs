//! GPUI root application state communicating with `CoreHandle` via typed commands/events.

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::time::Duration;

use droidforge_core::CoreHandle;
use droidforge_domain::{
    AiChatMessage, AiModelInfo, AiProviderConfig, AiProviderKind, AiProviderStatus, AppCommand,
    AppEvent, AppSettings, BuildDiagnostic, BuildRecord, BuildTarget, Device, GradleDaemonStatus,
    GradleSyncPhase, GradleSyncStatus, LogEntry, LogLevel, LspCompletionItem, LspDiagnostic,
    LspHoverInfo, LspLocation, LspSemanticToken, LspServerStatus, LspSignatureHelp, NavSection,
    NewProjectRequest, OutputLogLine, OutputSeverity, Project, StreamingSession, SystemReadiness,
    ThemeMode,
};
use gpui::{ClipboardItem, Context, FocusHandle, KeyDownEvent, ScrollDelta, ScrollEvent, Window};
use uuid::Uuid;

use crate::editor::EditorWorkspace;
use crate::theme::Palette;

const MAX_OUTPUT_LINES: usize = 500;
const MAX_UI_LOGCAT_LINES: usize = 2000;
const MAX_TERMINAL_OUTPUT_BYTES: usize = 16 * 1024;

/// Active tab inside the resizable bottom dock.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BottomTab {
    Output,
    Logcat,
    Terminal,
    Problems,
    EventLog,
}

/// Active tab inside the right contextual tool window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RightTab {
    Gradle,
    Device,
    Ai,
}

/// Sub-tab inside the AI Assistant view.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AiSubTab {
    Chat,
    Providers,
}

/// Sub-tab inside the IDE Settings view.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsSubTab {
    General,
    AndroidSdk,
    Editor,
    Terminal,
    Ai,
    Appearance,
}

/// Active sub-tab on the Android Studio Welcome / Landing screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WelcomeTab {
    Projects,
    NewProject,
    Customize,
    Learn,
}

/// Android Studio project templates for the New Project wizard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProjectTemplate {
    EmptyActivity,
    EmptyViewsActivity,
    BottomNavigationViews,
    NoActivity,
}

impl ProjectTemplate {
    pub const ALL: [Self; 4] = [
        Self::EmptyActivity,
        Self::EmptyViewsActivity,
        Self::BottomNavigationViews,
        Self::NoActivity,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::EmptyActivity => "Empty Activity",
            Self::EmptyViewsActivity => "Empty Views Activity",
            Self::BottomNavigationViews => "Bottom Navigation Views",
            Self::NoActivity => "No Activity",
        }
    }

    pub fn badge(self) -> &'static str {
        match self {
            Self::EmptyActivity => "COMPOSE / KT",
            Self::EmptyViewsActivity => "APPCOMPAT",
            Self::BottomNavigationViews => "NAV TABS",
            Self::NoActivity => "GRADLE",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::EmptyActivity => {
                "Recommended starting point with a single MainActivity, Gradle Kotlin DSL, and Material theme."
            }
            Self::EmptyViewsActivity => {
                "Classic Android Views scaffold with AppCompatActivity and XML activity_main layout."
            }
            Self::BottomNavigationViews => {
                "Multi-destination scaffold prepared for Home, Dashboard, and Notifications screens."
            }
            Self::NoActivity => {
                "Minimal Android application Gradle module without a default launcher Activity."
            }
        }
    }
}

/// Active inline form text field receiving keyboard input.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormField {
    AiProviderName,
    AiProviderBaseUrl,
    AiProviderModel,
    AiProviderApiKey,
    AiModelFilter,
    AiChatPrompt,
    TerminalDefaultShell,
    WelcomeProjectSearch,
    NewProjectName,
    NewProjectPackage,
    NewProjectParentDir,
    CommandPaletteSearch,
    KotlinLspPath,
    ExplorerFilter,
    EditorFind,
}

/// Root view state owned by GPUI.
pub struct DroidForgeApp {
    pub active_section: NavSection,
    pub theme_mode: ThemeMode,
    pub sidebar_width: f32,
    pub output_height: f32,
    pub show_left_explorer: bool,
    pub show_right_panel: bool,
    pub right_tab: RightTab,
    pub show_output_panel: bool,
    pub bottom_tab: BottomTab,
    pub terminal_active: bool,
    pub terminal_shell: Option<String>,
    pub terminal_output: String,
    pub show_command_palette: bool,
    pub palette_query: String,
    pub show_setup: bool,
    pub force_ide_start: bool,
    pub welcome_tab: WelcomeTab,
    pub project_search_query: String,
    pub new_proj_template: ProjectTemplate,
    pub new_proj_name: String,
    pub new_proj_package: String,
    pub new_proj_parent_dir: String,
    pub new_proj_use_kotlin: bool,
    pub new_proj_min_sdk: u32,
    pub new_proj_creating: bool,
    pub editor: EditorWorkspace,
    pub editor_focus_handle: FocusHandle,
    pub editor_scroll_line: usize,
    pub editor_scroll_accum_y: f32,
    pub editor_find_open: bool,
    pub editor_find_query: String,
    pub editor_find_match_idx: usize,
    pub explorer_filter: String,
    pub explorer_expanded_dirs: HashSet<String>,
    pub explorer_tree_project_id: Option<Uuid>,
    pub lsp_status: LspServerStatus,
    pub lsp_diagnostics: HashMap<PathBuf, Vec<LspDiagnostic>>,
    pub lsp_completions: Vec<LspCompletionItem>,
    pub lsp_completion_selected: usize,
    pub lsp_completion_open: bool,
    pub lsp_signature_help: Option<LspSignatureHelp>,
    pub lsp_hover: Option<LspHoverInfo>,
    pub lsp_references: Vec<LspLocation>,
    pub lsp_semantic_tokens: HashMap<PathBuf, Vec<LspSemanticToken>>,
    pub gradle_sync_status: GradleSyncStatus,
    pub gradle_sync_stale: bool,
    pub gradle_daemon_status: GradleDaemonStatus,
    pub kotlin_lsp_path_input: String,
    pub project_files: Vec<PathBuf>,
    pub readiness: Option<SystemReadiness>,
    pub devices: Vec<Device>,
    pub projects: Vec<Project>,
    pub pending_open_project_path: Option<PathBuf>,
    pub pending_auto_sync_gradle: bool,
    pub keep_cli_section: bool,
    pub recent_builds: Vec<BuildRecord>,
    pub build_diagnostics: Vec<BuildDiagnostic>,
    pub is_building: bool,
    pub selected_project_id: Option<Uuid>,
    pub selected_device_serial: Option<String>,
    pub selected_build_target: BuildTarget,
    pub logcat_entries: VecDeque<LogEntry>,
    pub logcat_streaming_serial: Option<String>,
    pub logcat_paused: bool,
    pub logcat_min_level: LogLevel,
    pub logcat_only_crashes: bool,
    pub streaming_sessions: Vec<StreamingSession>,
    pub scrcpy_version: Option<String>,
    pub ai_subtab: AiSubTab,
    pub settings_subtab: SettingsSubTab,
    pub form_focus_handle: FocusHandle,
    pub active_form_field: Option<FormField>,
    pub ai_provider: AiProviderKind,
    pub ai_providers: Vec<AiProviderStatus>,
    pub selected_ai_provider_id: Option<Uuid>,
    pub ai_editing_id: Option<Uuid>,
    pub ai_form_kind: AiProviderKind,
    pub ai_form_name: String,
    pub ai_form_base_url: String,
    pub ai_form_model: String,
    pub ai_form_api_key: String,
    pub ai_form_show_key: bool,
    pub ai_form_enabled: bool,
    pub ai_chat_input: String,
    pub ai_chat_history: Vec<AiChatMessage>,
    pub ai_discovered_models: Vec<AiModelInfo>,
    pub ai_models_loading: bool,
    pub ai_models_status: Option<String>,
    pub ai_models_kind: Option<AiProviderKind>,
    pub ai_model_filter: String,
    pub ai_models_chat_only: bool,
    pub terminal_shell_input: String,
    pub ai_remote_consent: bool,
    pub ai_loading: bool,
    pub ai_last_response: Option<String>,
    pub settings: AppSettings,
    pub output_lines: VecDeque<OutputLogLine>,
    pub status_message: String,
    pub last_error: Option<String>,
    core: Option<CoreHandle>,
}

impl DroidForgeApp {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let (core, status_message, last_error) = match CoreHandle::spawn() {
            Ok(handle) => {
                handle.send(AppCommand::Initialize);
                (
                    Some(handle),
                    "Initializing DroidForge core...".to_string(),
                    None,
                )
            }
            Err(err) => (
                None,
                "Core startup failed".to_string(),
                Some(err.to_string()),
            ),
        };

        // Poll typed events from the background Tokio core without blocking the UI thread.
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(75))
                    .await;
                let keep_running = this
                    .update(cx, |app, cx| app.drain_core_events(cx))
                    .unwrap_or(false);
                if !keep_running {
                    break;
                }
            }
        })
        .detach();

        let default_projects_dir = std::env::var_os("USERPROFILE")
            .or_else(|| std::env::var_os("HOME"))
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."))
            .join("DroidForgeProjects")
            .display()
            .to_string();

        Self {
            active_section: NavSection::Overview,
            theme_mode: ThemeMode::Dark,
            sidebar_width: 240.0,
            output_height: 170.0,
            show_left_explorer: true,
            show_right_panel: true,
            right_tab: RightTab::Gradle,
            show_output_panel: true,
            bottom_tab: BottomTab::Output,
            terminal_active: false,
            terminal_shell: None,
            terminal_output: String::new(),
            show_command_palette: false,
            palette_query: String::new(),
            show_setup: false,
            force_ide_start: false,
            welcome_tab: WelcomeTab::Projects,
            project_search_query: String::new(),
            new_proj_template: ProjectTemplate::EmptyActivity,
            new_proj_name: "MyApplication".to_string(),
            new_proj_package: "com.example.myapplication".to_string(),
            new_proj_parent_dir: default_projects_dir,
            new_proj_use_kotlin: true,
            new_proj_min_sdk: 26,
            new_proj_creating: false,
            editor: EditorWorkspace::default(),
            editor_focus_handle: cx.focus_handle(),
            editor_scroll_line: 0,
            editor_scroll_accum_y: 0.0,
            editor_find_open: false,
            editor_find_query: String::new(),
            editor_find_match_idx: 0,
            explorer_filter: String::new(),
            explorer_expanded_dirs: HashSet::new(),
            explorer_tree_project_id: None,
            lsp_status: LspServerStatus::Stopped,
            lsp_diagnostics: HashMap::new(),
            lsp_completions: Vec::new(),
            lsp_completion_selected: 0,
            lsp_completion_open: false,
            lsp_signature_help: None,
            lsp_hover: None,
            lsp_references: Vec::new(),
            lsp_semantic_tokens: HashMap::new(),
            gradle_sync_status: GradleSyncStatus::default(),
            gradle_sync_stale: false,
            gradle_daemon_status: GradleDaemonStatus::default(),
            kotlin_lsp_path_input: String::new(),
            project_files: Vec::new(),
            readiness: None,
            devices: Vec::new(),
            projects: Vec::new(),
            pending_open_project_path: None,
            pending_auto_sync_gradle: false,
            keep_cli_section: false,
            recent_builds: Vec::new(),
            build_diagnostics: Vec::new(),
            is_building: false,
            selected_project_id: None,
            selected_device_serial: None,
            selected_build_target: BuildTarget::DebugApk,
            logcat_entries: VecDeque::with_capacity(256),
            logcat_streaming_serial: None,
            logcat_paused: false,
            logcat_min_level: LogLevel::Verbose,
            logcat_only_crashes: false,
            streaming_sessions: Vec::new(),
            scrcpy_version: None,
            ai_subtab: AiSubTab::Chat,
            settings_subtab: SettingsSubTab::General,
            form_focus_handle: cx.focus_handle(),
            active_form_field: None,
            ai_provider: AiProviderKind::Ollama,
            ai_providers: Vec::new(),
            selected_ai_provider_id: None,
            ai_editing_id: None,
            ai_form_kind: AiProviderKind::OpenAi,
            ai_form_name: "OpenAI".to_string(),
            ai_form_base_url: AiProviderKind::OpenAi.default_base_url().to_string(),
            ai_form_model: AiProviderKind::OpenAi.default_model().to_string(),
            ai_form_api_key: String::new(),
            ai_form_show_key: false,
            ai_form_enabled: true,
            ai_chat_input: String::new(),
            ai_chat_history: Vec::new(),
            ai_discovered_models: Vec::new(),
            ai_models_loading: false,
            ai_models_status: None,
            ai_models_kind: None,
            ai_model_filter: String::new(),
            ai_models_chat_only: true,
            terminal_shell_input: String::new(),
            ai_remote_consent: false,
            ai_loading: false,
            ai_last_response: None,
            settings: AppSettings::default(),
            output_lines: VecDeque::with_capacity(128),
            status_message,
            last_error,
            core,
        }
    }

    pub fn palette(&self) -> Palette {
        Palette::for_mode(self.theme_mode)
    }

    pub fn send(&mut self, cmd: AppCommand) {
        if let Some(core) = &self.core {
            core.send(cmd);
        }
    }

    pub fn navigate(&mut self, section: NavSection, cx: &mut Context<Self>) {
        self.active_section = section;
        self.show_command_palette = false;
        self.show_setup = false;
        cx.notify();
    }

    pub fn toggle_setup_view(&mut self, cx: &mut Context<Self>) {
        self.show_setup = !self.show_setup;
        cx.notify();
    }

    pub fn toggle_theme(&mut self, cx: &mut Context<Self>) {
        let next = match self.theme_mode {
            ThemeMode::Dark => ThemeMode::Light,
            ThemeMode::Light => ThemeMode::Dark,
        };
        self.theme_mode = next;
        self.settings.theme = next;
        self.send(AppCommand::SetTheme(next));
        cx.notify();
    }

    pub fn toggle_command_palette(&mut self, cx: &mut Context<Self>) {
        self.show_command_palette = !self.show_command_palette;
        if self.show_command_palette {
            self.palette_query.clear();
            self.active_form_field = Some(FormField::CommandPaletteSearch);
        } else if self.active_form_field == Some(FormField::CommandPaletteSearch) {
            self.active_form_field = None;
        }
        cx.notify();
    }

    pub fn set_welcome_tab(&mut self, tab: WelcomeTab, cx: &mut Context<Self>) {
        self.welcome_tab = tab;
        self.active_section = NavSection::Overview;
        self.show_setup = false;
        cx.notify();
    }

    pub fn open_new_project_wizard(&mut self, cx: &mut Context<Self>) {
        self.active_section = NavSection::Overview;
        self.welcome_tab = WelcomeTab::NewProject;
        self.show_setup = false;
        self.active_form_field = Some(FormField::NewProjectName);
        cx.notify();
    }

    pub fn set_new_proj_template(&mut self, tpl: ProjectTemplate, cx: &mut Context<Self>) {
        self.new_proj_template = tpl;
        cx.notify();
    }

    pub fn set_new_proj_kotlin(&mut self, use_kotlin: bool, cx: &mut Context<Self>) {
        self.new_proj_use_kotlin = use_kotlin;
        cx.notify();
    }

    pub fn set_new_proj_min_sdk(&mut self, min_sdk: u32, cx: &mut Context<Self>) {
        self.new_proj_min_sdk = min_sdk;
        cx.notify();
    }

    pub fn browse_new_project_dir(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let picked = cx
                .background_executor()
                .spawn(async { crate::dialogs::pick_directory("Select Project Parent Folder") })
                .await;
            if let Some(path) = picked {
                let _ = this.update(cx, |app, cx| {
                    app.new_proj_parent_dir = path.display().to_string();
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub fn create_new_project(&mut self, cx: &mut Context<Self>) {
        let name = self.new_proj_name.trim().to_string();
        let pkg = self.new_proj_package.trim().to_string();
        let parent_dir = PathBuf::from(self.new_proj_parent_dir.trim());
        if name.is_empty() || !pkg.contains('.') {
            self.status_message =
                "Enter a valid project name and reverse-domain package (e.g. com.example.app)"
                    .to_string();
            cx.notify();
            return;
        }
        self.new_proj_creating = true;
        self.status_message = format!("Creating Android project '{name}'...");
        self.send(AppCommand::CreateProject(NewProjectRequest {
            parent_dir,
            name,
            package_name: pkg,
            min_sdk: self.new_proj_min_sdk,
            target_sdk: 35,
            use_kotlin: self.new_proj_use_kotlin,
        }));
        cx.notify();
    }

    pub fn open_project_in_editor(&mut self, id: Uuid, cx: &mut Context<Self>) {
        self.selected_project_id = Some(id);
        self.explorer_tree_project_id = None;
        self.refresh_project_files();
        self.show_left_explorer = true;
        self.show_setup = false;
        self.active_section = NavSection::Inspector;
        if let Some(entry_file) = self
            .project_files
            .iter()
            .find(|p| {
                p.file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| n == "MainActivity.kt" || n == "MainActivity.java")
            })
            .or_else(|| self.project_files.first())
            .cloned()
        {
            if let Some(root) = self.active_project().map(|p| p.root_path.clone()) {
                for anc in crate::editor::ancestor_rel_dirs(&root, &entry_file) {
                    self.explorer_expanded_dirs.insert(anc);
                }
            }
            let _ = self.editor.open_file(entry_file);
            self.editor_scroll_line = 0;
        }
        if let Some(proj) = self.active_project() {
            self.status_message = format!("Opened {} in Studio", proj.name);
        }
        cx.notify();
    }

    pub fn open_ai_with_prompt(&mut self, prompt: impl Into<String>, cx: &mut Context<Self>) {
        self.active_section = NavSection::AiAssistant;
        self.ai_subtab = AiSubTab::Chat;
        self.show_setup = false;
        self.show_command_palette = false;
        self.ai_chat_input = prompt.into();
        self.active_form_field = Some(FormField::AiChatPrompt);
        cx.notify();
    }

    pub fn toggle_output_panel(&mut self, cx: &mut Context<Self>) {
        self.show_output_panel = !self.show_output_panel;
        cx.notify();
    }

    pub fn toggle_left_explorer(&mut self, cx: &mut Context<Self>) {
        self.show_left_explorer = !self.show_left_explorer;
        cx.notify();
    }

    pub fn toggle_right_panel(&mut self, cx: &mut Context<Self>) {
        self.show_right_panel = !self.show_right_panel;
        cx.notify();
    }

    pub fn set_right_tab(&mut self, tab: RightTab, cx: &mut Context<Self>) {
        self.right_tab = tab;
        self.show_right_panel = true;
        cx.notify();
    }

    pub fn cycle_build_target(&mut self, cx: &mut Context<Self>) {
        self.selected_build_target = match self.selected_build_target {
            BuildTarget::DebugApk => BuildTarget::ReleaseApk,
            BuildTarget::ReleaseApk => BuildTarget::ReleaseAab,
            BuildTarget::ReleaseAab => BuildTarget::DebugApk,
        };
        cx.notify();
    }

    pub fn set_bottom_tab(&mut self, tab: BottomTab, cx: &mut Context<Self>) {
        self.bottom_tab = tab;
        self.show_output_panel = true;
        cx.notify();
    }

    pub fn start_terminal(&mut self, cx: &mut Context<Self>) {
        let working_dir = self.active_project().map(|p| p.root_path.clone());
        self.bottom_tab = BottomTab::Terminal;
        self.show_output_panel = true;
        self.status_message = "Starting PTY terminal...".to_string();
        self.send(AppCommand::StartTerminal { working_dir });
        cx.notify();
    }

    pub fn stop_terminal(&mut self, cx: &mut Context<Self>) {
        self.send(AppCommand::StopTerminal);
        cx.notify();
    }

    pub fn send_terminal_input(&mut self, input: impl Into<String>, cx: &mut Context<Self>) {
        let input = input.into();
        self.send(AppCommand::SendTerminalInput { input });
        cx.notify();
    }

    pub fn clear_terminal_output(&mut self, cx: &mut Context<Self>) {
        self.terminal_output.clear();
        cx.notify();
    }

    pub fn open_source_file_dialog(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let picked = cx
                .background_executor()
                .spawn(async { crate::dialogs::pick_source_file() })
                .await;
            if let Some(path) = picked {
                let _ = this.update(cx, |app, cx| {
                    match app.editor.open_file(path.clone()) {
                        Ok(()) => {
                            app.active_section = NavSection::Inspector;
                            app.status_message = format!("Opened {}", path.display());
                        }
                        Err(err) => {
                            app.last_error = Some(format!("Open file failed: {err}"));
                        }
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub fn sync_gradle_project(&mut self, cx: &mut Context<Self>) {
        if let Some(id) = self.active_project().map(|p| p.id) {
            self.gradle_sync_stale = false;
            self.gradle_sync_status.phase = GradleSyncPhase::Inspecting;
            self.gradle_sync_status.message = "Starting Gradle project sync...".to_string();
            self.send(AppCommand::SyncGradleProject { project_id: id });
            cx.notify();
        } else {
            self.status_message = "Open an Android Gradle project before syncing.".to_string();
            cx.notify();
        }
    }

    pub fn cancel_gradle_sync(&mut self, cx: &mut Context<Self>) {
        self.send(AppCommand::CancelGradleSync);
        self.status_message = "Cancelling Gradle synchronization...".to_string();
        cx.notify();
    }

    pub fn restart_kotlin_lsp(&mut self, cx: &mut Context<Self>) {
        self.status_message = "Restarting Kotlin Language Server...".to_string();
        self.send(AppCommand::RestartKotlinLsp);
        cx.notify();
    }

    pub fn toggle_kotlin_lsp(&mut self, cx: &mut Context<Self>) {
        self.settings.kotlin_lsp_enabled = !self.settings.kotlin_lsp_enabled;
        self.send(AppCommand::SaveSettings(self.settings.clone()));
        if self.settings.kotlin_lsp_enabled {
            let root = self.active_project().map(|p| p.root_path.clone());
            self.send(AppCommand::StartKotlinLsp { project_root: root });
        } else {
            self.lsp_completion_open = false;
            self.lsp_hover = None;
            self.lsp_signature_help = None;
            self.send(AppCommand::StopKotlinLsp);
        }
        cx.notify();
    }

    pub fn save_kotlin_lsp_path(&mut self, cx: &mut Context<Self>) {
        let trimmed = self.kotlin_lsp_path_input.trim();
        self.settings.kotlin_lsp_path_override = if trimmed.is_empty() {
            None
        } else {
            Some(PathBuf::from(trimmed))
        };
        self.send(AppCommand::SaveSettings(self.settings.clone()));
        self.status_message = "Saved Kotlin LSP executable path.".to_string();
        cx.notify();
    }

    pub fn clear_kotlin_lsp_path(&mut self, cx: &mut Context<Self>) {
        self.kotlin_lsp_path_input.clear();
        self.settings.kotlin_lsp_path_override = None;
        self.send(AppCommand::SaveSettings(self.settings.clone()));
        self.status_message = "Reset Kotlin LSP path to auto-discovery.".to_string();
        cx.notify();
    }

    pub fn sync_active_tab_change(&mut self) {
        if let Some(tab) = self.editor.active_tab() {
            let path = tab.path.clone();
            let text = tab.content.clone();
            self.send(AppCommand::LspDidChange { path, text });
        }
    }

    pub fn request_lsp_completion(&mut self, cx: &mut Context<Self>) {
        if let Some(tab) = self.editor.active_tab() {
            let (line, character) = tab.cursor_lsp_position();
            self.send(AppCommand::LspRequestCompletion {
                path: tab.path.clone(),
                line,
                character,
            });
            cx.notify();
        }
    }

    pub fn request_lsp_signature_help(&mut self, cx: &mut Context<Self>) {
        if let Some(tab) = self.editor.active_tab() {
            let (line, character) = tab.cursor_lsp_position();
            self.send(AppCommand::LspRequestSignatureHelp {
                path: tab.path.clone(),
                line,
                character,
            });
            cx.notify();
        }
    }

    pub fn request_lsp_hover(&mut self, cx: &mut Context<Self>) {
        if let Some(tab) = self.editor.active_tab() {
            let (line, character) = tab.cursor_lsp_position();
            self.send(AppCommand::LspRequestHover {
                path: tab.path.clone(),
                line,
                character,
            });
            cx.notify();
        }
    }

    pub fn request_lsp_definition(&mut self, cx: &mut Context<Self>) {
        if let Some(tab) = self.editor.active_tab() {
            let (line, character) = tab.cursor_lsp_position();
            self.send(AppCommand::LspRequestDefinition {
                path: tab.path.clone(),
                line,
                character,
            });
            cx.notify();
        }
    }

    pub fn request_lsp_references(&mut self, cx: &mut Context<Self>) {
        if let Some(tab) = self.editor.active_tab() {
            let (line, character) = tab.cursor_lsp_position();
            self.send(AppCommand::LspRequestReferences {
                path: tab.path.clone(),
                line,
                character,
            });
            cx.notify();
        }
    }

    pub fn request_lsp_organize_imports(&mut self, cx: &mut Context<Self>) {
        if let Some(tab) = self.editor.active_tab() {
            self.send(AppCommand::LspOrganizeImports {
                path: tab.path.clone(),
            });
            cx.notify();
        }
    }

    pub fn accept_selected_completion(&mut self, cx: &mut Context<Self>) {
        if let Some(item) = self
            .lsp_completions
            .get(self.lsp_completion_selected)
            .cloned()
        {
            if let Some(tab) = self.editor.active_tab_mut() {
                tab.apply_completion_insert(&item.insert_text);
            }
            self.lsp_completion_open = false;
            self.sync_active_tab_change();
            cx.notify();
        }
    }

    pub fn accept_completion_at(&mut self, index: usize, cx: &mut Context<Self>) {
        if index < self.lsp_completions.len() {
            self.lsp_completion_selected = index;
            self.accept_selected_completion(cx);
        }
    }

    pub fn dismiss_completion(&mut self, cx: &mut Context<Self>) {
        self.lsp_completion_open = false;
        self.lsp_hover = None;
        self.lsp_signature_help = None;
        cx.notify();
    }

    pub fn open_lsp_location(&mut self, loc: LspLocation, cx: &mut Context<Self>) {
        self.open_project_file(loc.path, cx);
        if let Some(tab) = self.editor.active_tab_mut() {
            tab.set_cursor_lsp_position(loc.range.start.line, loc.range.start.character);
        }
        self.editor_scroll_line = loc.range.start.line.saturating_sub(5) as usize;
        cx.notify();
    }

    pub fn dismiss_lsp_references(&mut self, cx: &mut Context<Self>) {
        self.lsp_references.clear();
        cx.notify();
    }

    pub fn total_lsp_diagnostics(&self) -> usize {
        self.lsp_diagnostics.values().map(Vec::len).sum()
    }

    pub fn select_editor_tab(&mut self, index: usize, cx: &mut Context<Self>) {
        if index < self.editor.tabs.len() {
            self.editor.active_index = Some(index);
            cx.notify();
        }
    }

    pub fn save_active_tab(&mut self, cx: &mut Context<Self>) {
        let saved_info = if let Some(tab) = self.editor.active_tab_mut() {
            match tab.save_to_disk() {
                Ok(()) => {
                    self.status_message = format!("Saved {}", tab.display_title());
                    Some((tab.path.clone(), tab.content.clone()))
                }
                Err(err) => {
                    self.last_error = Some(format!("Save failed: {err}"));
                    None
                }
            }
        } else {
            None
        };
        if let Some((path, text)) = saved_info {
            let msg = format!("Saved {}", path.display());
            if self.output_lines.len() >= MAX_OUTPUT_LINES {
                self.output_lines.pop_front();
            }
            self.output_lines.push_back(OutputLogLine {
                timestamp: chrono::Utc::now(),
                source: "editor".to_string(),
                severity: OutputSeverity::Success,
                message: msg,
            });
            self.send(AppCommand::LspDidSave {
                path: path.clone(),
                text,
            });
            if is_gradle_file_name(&path) {
                self.gradle_sync_stale = true;
            }
            self.send(AppCommand::LspRequestSemanticTokens { path });
        }
        cx.notify();
    }

    pub fn undo_active_tab(&mut self, cx: &mut Context<Self>) {
        if let Some(tab) = self.editor.active_tab_mut()
            && tab.undo()
        {
            self.status_message = format!("Undid change in {}", tab.display_title());
            cx.notify();
        }
    }

    pub fn redo_active_tab(&mut self, cx: &mut Context<Self>) {
        if let Some(tab) = self.editor.active_tab_mut()
            && tab.redo()
        {
            self.status_message = format!("Redid change in {}", tab.display_title());
            cx.notify();
        }
    }

    pub fn handle_editor_key_down(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        if self.active_form_field.is_some() {
            return;
        }
        let ks = &event.keystroke;
        let cmd = ks.modifiers.control || ks.modifiers.platform;
        let shift = ks.modifiers.shift;
        let key_lower = ks.key.to_ascii_lowercase();
        let key = key_lower.as_str();

        if self.lsp_completion_open {
            match key {
                "escape" => {
                    self.lsp_completion_open = false;
                    cx.notify();
                    return;
                }
                "up" => {
                    if !self.lsp_completions.is_empty() {
                        self.lsp_completion_selected = self
                            .lsp_completion_selected
                            .checked_sub(1)
                            .unwrap_or(self.lsp_completions.len() - 1);
                        cx.notify();
                    }
                    return;
                }
                "down" => {
                    if !self.lsp_completions.is_empty() {
                        self.lsp_completion_selected =
                            (self.lsp_completion_selected + 1) % self.lsp_completions.len();
                        cx.notify();
                    }
                    return;
                }
                "enter" | "tab" => {
                    self.accept_selected_completion(cx);
                    return;
                }
                _ => {}
            }
        }

        if key == "f12" {
            if shift {
                self.request_lsp_references(cx);
            } else {
                self.request_lsp_definition(cx);
            }
            return;
        }

        if cmd {
            match key {
                "space" => {
                    self.request_lsp_completion(cx);
                    return;
                }
                "o" if shift => {
                    self.request_lsp_organize_imports(cx);
                    return;
                }
                "h" if shift => {
                    self.request_lsp_hover(cx);
                    return;
                }
                "a" => {
                    if let Some(tab) = self.editor.active_tab_mut() {
                        tab.select_all();
                        cx.notify();
                    }
                    return;
                }
                "z" if shift => {
                    self.redo_active_tab(cx);
                    return;
                }
                "z" => {
                    self.undo_active_tab(cx);
                    return;
                }
                "y" => {
                    self.redo_active_tab(cx);
                    return;
                }
                "up" => {
                    self.scroll_editor(-2, cx);
                    return;
                }
                "down" => {
                    self.scroll_editor(2, cx);
                    return;
                }
                "s" if shift => {
                    cx.stop_propagation();
                    self.save_active_tab_as_dialog(cx);
                    return;
                }
                "s" => {
                    cx.stop_propagation();
                    self.save_active_tab(cx);
                    return;
                }
                "c" => {
                    if let Some(text) = self
                        .editor
                        .active_tab()
                        .and_then(|t| t.selected_text())
                        .map(ToString::to_string)
                    {
                        cx.write_to_clipboard(ClipboardItem::new_string(text));
                    }
                    return;
                }
                "x" => {
                    if let Some(text) = self.editor.active_tab_mut().and_then(|t| t.cut_selection())
                    {
                        cx.write_to_clipboard(ClipboardItem::new_string(text));
                        cx.notify();
                    }
                    return;
                }
                "v" => {
                    if let Some(text) = cx.read_from_clipboard().and_then(|i| i.text())
                        && let Some(tab) = self.editor.active_tab_mut()
                    {
                        tab.insert_text(&text);
                        cx.notify();
                    }
                    return;
                }
                _ => {}
            }
        }

        let Some(tab) = self.editor.active_tab_mut() else {
            return;
        };

        let mut handled = true;
        match key {
            "left" => tab.move_left(shift),
            "right" => tab.move_right(shift),
            "up" => tab.move_up(shift),
            "down" => tab.move_down(shift),
            "pageup" => {
                for _ in 0..24 {
                    tab.move_up(shift);
                }
            }
            "pagedown" => {
                for _ in 0..24 {
                    tab.move_down(shift);
                }
            }
            "home" => tab.move_home(shift),
            "end" => tab.move_end(shift),
            "backspace" => {
                tab.backspace();
            }
            "delete" => {
                tab.delete_forward();
            }
            "enter" => tab.insert_text("\n"),
            "tab" if shift => {
                tab.unindent_current_line();
            }
            "tab" => tab.insert_text("    "),
            _ => {
                if !cmd
                    && let Some(ch) = ks.key_char.as_deref()
                    && !ch.is_empty()
                {
                    tab.insert_text(ch);
                } else {
                    handled = false;
                }
            }
        }
        if handled {
            if matches!(key, "backspace" | "delete" | "enter" | "tab")
                || (!cmd && ks.key_char.as_deref().is_some_and(|c| !c.is_empty()))
            {
                self.sync_active_tab_change();
                if ks.key_char.as_deref() == Some(".") {
                    self.request_lsp_completion(cx);
                } else if ks.key_char.as_deref() == Some("(") {
                    self.request_lsp_signature_help(cx);
                }
            }
            cx.stop_propagation();
            cx.notify();
        }
        if matches!(
            key,
            "up" | "down" | "pageup" | "pagedown" | "home" | "end" | "enter" | "left" | "right"
        ) {
            self.ensure_editor_cursor_visible();
            cx.stop_propagation();
            cx.notify();
        }
    }

    pub fn max_editor_scroll(total_lines: usize) -> usize {
        // Keep trailing context lines visible when scrolling to the bottom of a file.
        total_lines.saturating_sub(12)
    }

    pub fn ensure_editor_cursor_visible(&mut self) {
        let Some(tab) = self.editor.active_tab() else {
            return;
        };
        let (cur_ln, _) = tab.cursor_line_col();
        let zero_ln = cur_ln.saturating_sub(1);
        let visible_rows = 34usize;
        if zero_ln < self.editor_scroll_line {
            self.editor_scroll_line = zero_ln;
        } else if zero_ln >= self.editor_scroll_line + visible_rows {
            self.editor_scroll_line = zero_ln.saturating_sub(visible_rows - 1);
        }
    }

    pub fn handle_editor_scroll(&mut self, event: &ScrollEvent, cx: &mut Context<Self>) {
        let Some(tab) = self.editor.active_tab() else {
            return;
        };
        let max_scroll = Self::max_editor_scroll(tab.line_count());
        let line_step_px = (self.settings.editor_font_size as f32 * 1.45).max(16.0);
        let delta_lines = match event.delta {
            ScrollDelta::Lines(pt) => -pt.y * 3.0,
            ScrollDelta::Pixels(pt) => -f32::from(pt.y) / line_step_px,
        };
        if delta_lines.abs() < f32::EPSILON {
            return;
        }
        self.editor_scroll_accum_y += delta_lines;
        let whole_lines = self.editor_scroll_accum_y.trunc() as isize;
        if whole_lines != 0 {
            self.editor_scroll_accum_y -= whole_lines as f32;
            let next = (self.editor_scroll_line as isize + whole_lines)
                .clamp(0, max_scroll as isize) as usize;
            if next != self.editor_scroll_line {
                self.editor_scroll_line = next;
                cx.notify();
            }
        }
    }

    pub fn click_editor_line(
        &mut self,
        line_zero: usize,
        col_zero: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.active_form_field = None;
        window.focus(&self.editor_focus_handle, cx);
        if let Some(tab) = self.editor.active_tab_mut() {
            tab.set_cursor_line_col(line_zero, col_zero);
        }
        cx.notify();
    }

    pub fn cycle_editor_tab(&mut self, reverse: bool, cx: &mut Context<Self>) {
        let len = self.editor.tabs.len();
        if len <= 1 {
            return;
        }
        let cur = self.editor.active_index.unwrap_or(0);
        let next = if reverse {
            (cur + len - 1) % len
        } else {
            (cur + 1) % len
        };
        self.editor.active_index = Some(next);
        self.editor_scroll_line = 0;
        cx.notify();
    }

    pub fn toggle_editor_find(&mut self, cx: &mut Context<Self>) {
        self.editor_find_open = !self.editor_find_open;
        if self.editor_find_open {
            self.active_form_field = Some(FormField::EditorFind);
        } else if self.active_form_field == Some(FormField::EditorFind) {
            self.active_form_field = None;
        }
        cx.notify();
    }

    pub fn find_in_editor_next(&mut self, reverse: bool, cx: &mut Context<Self>) {
        let query = self.editor_find_query.clone();
        if query.is_empty() {
            return;
        }
        let Some(tab) = self.editor.active_tab_mut() else {
            return;
        };
        let matches = tab.find_all(&query);
        if matches.is_empty() {
            self.status_message = format!("No matches for '{query}'");
            cx.notify();
            return;
        }
        let len = matches.len();
        self.editor_find_match_idx = if reverse {
            (self.editor_find_match_idx + len - 1) % len
        } else {
            self.editor_find_match_idx % len
        };
        let m = &matches[self.editor_find_match_idx];
        tab.cursor = m.end;
        tab.selection_anchor = Some(m.start);
        let next_idx = (self.editor_find_match_idx + 1) % len;
        let display_n = self.editor_find_match_idx + 1;
        if !reverse {
            self.editor_find_match_idx = next_idx;
        }
        self.ensure_editor_cursor_visible();
        self.status_message = format!("Match {display_n} of {len} for '{query}'");
        cx.notify();
    }

    pub fn close_editor_tab(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(tab) = self.editor.tabs.get(index) else {
            return;
        };
        let closed_path = tab.path.clone();
        if !tab.is_dirty {
            self.editor.close_tab(index);
            self.lsp_diagnostics.remove(&closed_path);
            self.lsp_semantic_tokens.remove(&closed_path);
            self.send(AppCommand::LspDidClose { path: closed_path });
            cx.notify();
            return;
        }
        let title = tab.display_title();
        cx.spawn(async move |this, cx| {
            let confirmed = cx
                .background_executor()
                .spawn(async move {
                    crate::dialogs::confirm_destructive(
                        "Unsaved Changes",
                        &format!("Close '{title}' without saving your changes?"),
                    )
                })
                .await;
            if confirmed {
                let _ = this.update(cx, |app, cx| {
                    if let Some(removed) = app.editor.close_tab(index) {
                        app.lsp_diagnostics.remove(&removed.path);
                        app.lsp_semantic_tokens.remove(&removed.path);
                        app.send(AppCommand::LspDidClose { path: removed.path });
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub fn resize_sidebar(&mut self, delta: f32, cx: &mut Context<Self>) {
        self.sidebar_width = (self.sidebar_width + delta).clamp(180.0, 320.0);
        cx.notify();
    }

    pub fn resize_output(&mut self, delta: f32, cx: &mut Context<Self>) {
        self.output_height = (self.output_height + delta).clamp(100.0, 360.0);
        cx.notify();
    }

    pub fn refresh_devices(&mut self, cx: &mut Context<Self>) {
        self.status_message = "Refreshing ADB devices...".to_string();
        self.send(AppCommand::RefreshDevices);
        cx.notify();
    }

    pub fn restart_adb_server(&mut self, cx: &mut Context<Self>) {
        self.status_message = "Restarting ADB server...".to_string();
        self.send(AppCommand::RestartAdbServer);
        cx.notify();
    }

    pub fn refresh_sdk(&mut self, cx: &mut Context<Self>) {
        self.status_message = "Validating Android SDK & JDK...".to_string();
        self.send(AppCommand::RefreshSdk);
        cx.notify();
    }

    pub fn toggle_mock_adb(&mut self, cx: &mut Context<Self>) {
        let next = !self.settings.use_mock_adb_when_unavailable;
        self.settings.use_mock_adb_when_unavailable = next;
        self.send(AppCommand::SetMockAdbMode(next));
        cx.notify();
    }

    pub fn select_device(&mut self, serial: String, cx: &mut Context<Self>) {
        self.selected_device_serial = Some(serial);
        cx.notify();
    }

    pub fn capture_screenshot(&mut self, serial: String, cx: &mut Context<Self>) {
        let safe_serial: String = serial
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        let filename = format!(
            "droidforge_{}_{}.png",
            safe_serial,
            chrono::Utc::now().format("%Y%m%d_%H%M%S")
        );
        let output_path = std::env::temp_dir().join(filename);
        self.send(AppCommand::CaptureScreenshot {
            serial,
            output_path,
        });
        cx.notify();
    }

    pub fn launch_selected_app(&mut self, serial: String, cx: &mut Context<Self>) {
        if let Some(proj) = self.active_project()
            && let Some(pkg) = proj.application_id.clone()
        {
            self.send(AppCommand::LaunchApp {
                serial,
                package_name: pkg,
            });
            cx.notify();
        }
    }

    pub fn select_project(&mut self, id: Uuid, cx: &mut Context<Self>) {
        let changed = self.selected_project_id != Some(id);
        self.selected_project_id = Some(id);
        self.explorer_filter.clear();
        self.refresh_project_files();
        if changed {
            self.lsp_diagnostics.clear();
            self.lsp_semantic_tokens.clear();
            self.lsp_completion_open = false;
            self.lsp_hover = None;
            self.lsp_signature_help = None;
            self.lsp_references.clear();
            self.gradle_sync_stale = false;
            self.send(AppCommand::LspCancelPending { path: None });
            if self.settings.kotlin_lsp_enabled {
                let root = self.active_project().map(|p| p.root_path.clone());
                self.send(AppCommand::StartKotlinLsp { project_root: root });
            }
        }
        cx.notify();
    }

    pub fn refresh_project_files(&mut self) {
        if let Some((proj_id, root)) = self.active_project().map(|p| (p.id, p.root_path.clone())) {
            self.project_files = crate::editor::list_project_files(&root, 600);
            if self.explorer_tree_project_id != Some(proj_id) {
                self.explorer_tree_project_id = Some(proj_id);
                self.explorer_expanded_dirs =
                    crate::editor::default_expanded_explorer_dirs(&root, &self.project_files);
            }
        } else {
            self.project_files.clear();
            self.explorer_tree_project_id = None;
            self.explorer_expanded_dirs.clear();
        }
    }

    pub fn toggle_explorer_dir(&mut self, rel_path: String, cx: &mut Context<Self>) {
        if !self.explorer_expanded_dirs.remove(&rel_path) {
            self.explorer_expanded_dirs.insert(rel_path);
        }
        cx.notify();
    }

    pub fn collapse_all_explorer_dirs(&mut self, cx: &mut Context<Self>) {
        self.explorer_expanded_dirs.clear();
        cx.notify();
    }

    pub fn open_project_file(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        match self.editor.open_file(path.clone()) {
            Ok(()) => {
                if let Some(root) = self.active_project().map(|p| p.root_path.clone()) {
                    for anc in crate::editor::ancestor_rel_dirs(&root, &path) {
                        self.explorer_expanded_dirs.insert(anc);
                    }
                }
                self.active_section = NavSection::Inspector;
                self.editor_scroll_line = 0;
                self.lsp_completion_open = false;
                self.lsp_hover = None;
                self.lsp_signature_help = None;
                self.status_message = format!("Opened {}", path.display());
                if let Some(tab) = self.editor.active_tab() {
                    let lang_id = tab.language.lsp_language_id().to_string();
                    let content = tab.content.clone();
                    let is_kotlin = tab.language == crate::editor::EditorLanguage::Kotlin;
                    self.send(AppCommand::LspDidOpen {
                        path: path.clone(),
                        language_id: lang_id,
                        text: content,
                    });
                    if is_kotlin {
                        self.send(AppCommand::LspRequestSemanticTokens { path });
                    }
                }
            }
            Err(err) => {
                self.last_error = Some(format!("Open file failed: {err}"));
            }
        }
        cx.notify();
    }

    pub fn open_project_file_in_window(
        &mut self,
        path: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.active_form_field = None;
        self.open_project_file(path, cx);
        window.focus(&self.editor_focus_handle, cx);
    }

    pub fn save_active_tab_as_dialog(&mut self, cx: &mut Context<Self>) {
        let Some(suggested) = self
            .editor
            .active_tab()
            .and_then(|t| t.path.file_name())
            .map(|n| n.to_string_lossy().to_string())
        else {
            return;
        };
        cx.spawn(async move |this, cx| {
            let picked = cx
                .background_executor()
                .spawn(async move { crate::dialogs::pick_save_source_file(&suggested) })
                .await;
            if let Some(path) = picked {
                let _ = this.update(cx, |app, cx| {
                    if let Some(tab) = app.editor.active_tab_mut() {
                        match tab.save_as_to_disk(path.clone()) {
                            Ok(()) => {
                                app.status_message = format!("Saved as {}", path.display());
                                app.refresh_project_files();
                            }
                            Err(err) => {
                                app.last_error = Some(format!("Save As failed: {err}"));
                            }
                        }
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub fn scroll_editor(&mut self, delta: isize, cx: &mut Context<Self>) {
        let max_scroll = self
            .editor
            .active_tab()
            .map(|t| Self::max_editor_scroll(t.line_count()))
            .unwrap_or(0);
        let next = (self.editor_scroll_line as isize + delta).clamp(0, max_scroll as isize);
        self.editor_scroll_line = next as usize;
        cx.notify();
    }

    pub fn open_project_dialog(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let picked = cx
                .background_executor()
                .spawn(async { crate::dialogs::pick_project_folder() })
                .await;
            if let Some(path) = picked {
                let _ = this.update(cx, |app, cx| {
                    app.send(AppCommand::RegisterProject { path });
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub fn install_apk_dialog(&mut self, serial: String, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let picked = cx
                .background_executor()
                .spawn(async { crate::dialogs::pick_apk_or_aab_file() })
                .await;
            if let Some(apk_path) = picked {
                let _ = this.update(cx, |app, cx| {
                    app.send(AppCommand::InstallApk { serial, apk_path });
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub fn export_logcat_dialog(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let picked = cx
                .background_executor()
                .spawn(async { crate::dialogs::pick_logcat_export_path() })
                .await;
            if let Some(output_path) = picked {
                let _ = this.update(cx, |app, cx| {
                    app.send(AppCommand::ExportLogcat { output_path });
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub fn refresh_project(&mut self, id: Uuid, cx: &mut Context<Self>) {
        self.send(AppCommand::RefreshProject { id });
        cx.notify();
    }

    pub fn remove_project(&mut self, id: Uuid, cx: &mut Context<Self>) {
        let project_name = self
            .projects
            .iter()
            .find(|p| p.id == id)
            .map(|p| p.name.clone())
            .unwrap_or_else(|| "this project".to_string());
        cx.spawn(async move |this, cx| {
            let confirmed = cx
                .background_executor()
                .spawn(async move {
                    crate::dialogs::confirm_destructive(
                        "Remove Project",
                        &format!("Remove '{project_name}' from DroidForge? Files on disk will not be deleted."),
                    )
                })
                .await;
            if confirmed {
                let _ = this.update(cx, |app, cx| {
                    if app.selected_project_id == Some(id) {
                        app.selected_project_id = None;
                    }
                    app.send(AppCommand::RemoveProject { id });
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub fn active_project(&self) -> Option<&Project> {
        self.selected_project_id
            .and_then(|id| self.projects.iter().find(|p| p.id == id))
            .or_else(|| self.projects.first())
    }

    pub fn set_build_target(&mut self, target: BuildTarget, cx: &mut Context<Self>) {
        self.selected_build_target = target;
        cx.notify();
    }

    pub fn start_build(&mut self, cx: &mut Context<Self>) {
        if let Some(id) = self.active_project().map(|p| p.id) {
            self.build_diagnostics.clear();
            let target = self.selected_build_target;
            self.send(AppCommand::StartBuild {
                project_id: id,
                target,
            });
            cx.notify();
        }
    }

    pub fn build_and_deploy(&mut self, cx: &mut Context<Self>) {
        if let (Some(proj), Some(serial)) = (
            self.active_project().map(|p| p.id),
            self.selected_device_serial
                .clone()
                .or_else(|| self.devices.first().map(|d| d.serial.clone())),
        ) {
            self.build_diagnostics.clear();
            let target = self.selected_build_target;
            self.send(AppCommand::BuildAndDeploy {
                project_id: proj,
                serial,
                target,
            });
            cx.notify();
        }
    }

    pub fn clean_project(&mut self, cx: &mut Context<Self>) {
        if let Some(id) = self.active_project().map(|p| p.id) {
            self.build_diagnostics.clear();
            self.send(AppCommand::CleanProject { project_id: id });
            cx.notify();
        }
    }

    pub fn run_unit_tests(&mut self, cx: &mut Context<Self>) {
        if let Some(id) = self.active_project().map(|p| p.id) {
            self.build_diagnostics.clear();
            self.send(AppCommand::RunUnitTests { project_id: id });
            cx.notify();
        }
    }

    pub fn cancel_build(&mut self, cx: &mut Context<Self>) {
        self.send(AppCommand::CancelBuild);
        cx.notify();
    }

    pub fn has_valid_active_gradle_wrapper(&self) -> bool {
        self.active_project()
            .is_some_and(|p| p.gradle_wrapper_path.as_ref().is_some_and(|w| w.is_file()))
    }

    pub fn stop_gradle_daemons(&mut self, cx: &mut Context<Self>) {
        if self.is_building || self.gradle_daemon_status.phase.is_stopping() {
            return;
        }
        let Some(project) = self.active_project().cloned() else {
            self.status_message =
                "Select an Android project with a Gradle Wrapper first.".to_string();
            cx.notify();
            return;
        };
        if !project
            .gradle_wrapper_path
            .as_ref()
            .is_some_and(|w| w.is_file())
        {
            self.status_message = format!(
                "Cannot stop daemons: '{}' has no Gradle Wrapper on disk.",
                project.name
            );
            cx.notify();
            return;
        }

        let project_id = project.id;
        let project_name = project.name.clone();
        let prompt_name = project_name.clone();
        cx.spawn(async move |this, cx| {
            let confirmed = cx
                .background_executor()
                .spawn(async move {
                    crate::dialogs::confirm_destructive(
                        "Stop Gradle Daemons",
                        &format!(
                            "Execute '{prompt_name}' Gradle Wrapper with --stop?\n\n\
                             Important: Gradle's `--stop` stops ALL background Gradle daemons \
                             of the same Gradle version running for the current OS user — \
                             it is not limited to '{prompt_name}'. Other projects using that \
                             Gradle version will also need to cold-start their daemon on the next build."
                        ),
                    )
                })
                .await;

            if confirmed {
                let _ = this.update(cx, |app, cx| {
                    if !app.is_building && !app.gradle_daemon_status.phase.is_stopping() {
                        app.gradle_daemon_status.phase =
                            droidforge_domain::GradleDaemonStopPhase::Stopping;
                        app.gradle_daemon_status.project_id = Some(project_id);
                        app.gradle_daemon_status.project_name = Some(project_name);
                        app.gradle_daemon_status.message = "Stopping Gradle daemons".to_string();
                        app.gradle_daemon_status.error = None;
                        app.status_message = "Stopping Gradle daemons...".to_string();
                        app.send(AppCommand::StopGradleDaemons { project_id });
                        cx.notify();
                    }
                });
            }
        })
        .detach();
    }

    pub fn start_logcat(&mut self, cx: &mut Context<Self>) {
        if let Some(serial) = self
            .selected_device_serial
            .clone()
            .or_else(|| self.devices.first().map(|d| d.serial.clone()))
        {
            self.send(AppCommand::StartLogcat { serial });
            cx.notify();
        }
    }

    pub fn stop_logcat(&mut self, cx: &mut Context<Self>) {
        self.send(AppCommand::StopLogcat);
        cx.notify();
    }

    pub fn toggle_logcat_pause(&mut self, cx: &mut Context<Self>) {
        let next = !self.logcat_paused;
        self.logcat_paused = next;
        self.send(AppCommand::SetLogcatPaused(next));
        cx.notify();
    }

    pub fn clear_logcat(&mut self, cx: &mut Context<Self>) {
        self.logcat_entries.clear();
        cx.notify();
    }

    pub fn set_logcat_level(&mut self, level: LogLevel, cx: &mut Context<Self>) {
        self.logcat_min_level = level;
        cx.notify();
    }

    pub fn toggle_logcat_crashes_only(&mut self, cx: &mut Context<Self>) {
        self.logcat_only_crashes = !self.logcat_only_crashes;
        cx.notify();
    }

    pub fn launch_emulator(&mut self, avd_name: String, cx: &mut Context<Self>) {
        self.send(AppCommand::LaunchEmulator { avd_name });
        cx.notify();
    }

    pub fn start_scrcpy(&mut self, serial: String, cx: &mut Context<Self>) {
        self.send(AppCommand::StartScrcpy { serial });
        cx.notify();
    }

    pub fn stop_scrcpy(&mut self, serial: String, cx: &mut Context<Self>) {
        self.send(AppCommand::StopScrcpy { serial });
        cx.notify();
    }

    pub fn stop_all_scrcpy(&mut self, cx: &mut Context<Self>) {
        self.send(AppCommand::StopAllScrcpy);
        cx.notify();
    }

    pub fn active_ai_status(&self) -> Option<&AiProviderStatus> {
        self.selected_ai_provider_id
            .and_then(|id| self.ai_providers.iter().find(|p| p.config.id == id))
            .or_else(|| {
                self.settings
                    .default_ai_provider_id
                    .and_then(|id| self.ai_providers.iter().find(|p| p.config.id == id))
            })
            .or_else(|| self.ai_providers.first())
    }

    pub fn set_ai_subtab(&mut self, tab: AiSubTab, cx: &mut Context<Self>) {
        self.ai_subtab = tab;
        cx.notify();
    }

    pub fn open_ai_provider_settings(&mut self, cx: &mut Context<Self>) {
        self.active_section = NavSection::AiAssistant;
        self.ai_subtab = AiSubTab::Providers;
        self.show_command_palette = false;
        self.show_setup = false;
        self.send(AppCommand::ListAiProviders);
        cx.notify();
    }

    pub fn set_settings_subtab(&mut self, tab: SettingsSubTab, cx: &mut Context<Self>) {
        self.settings_subtab = tab;
        cx.notify();
    }

    pub fn focus_form_field(&mut self, field: FormField, cx: &mut Context<Self>) {
        self.active_form_field = Some(field);
        cx.notify();
    }

    fn active_form_text_mut(&mut self) -> Option<&mut String> {
        match self.active_form_field? {
            FormField::AiProviderName => Some(&mut self.ai_form_name),
            FormField::AiProviderBaseUrl => Some(&mut self.ai_form_base_url),
            FormField::AiProviderModel => Some(&mut self.ai_form_model),
            FormField::AiProviderApiKey => Some(&mut self.ai_form_api_key),
            FormField::AiModelFilter => Some(&mut self.ai_model_filter),
            FormField::AiChatPrompt => Some(&mut self.ai_chat_input),
            FormField::TerminalDefaultShell => Some(&mut self.terminal_shell_input),
            FormField::WelcomeProjectSearch => Some(&mut self.project_search_query),
            FormField::NewProjectName => Some(&mut self.new_proj_name),
            FormField::NewProjectPackage => Some(&mut self.new_proj_package),
            FormField::NewProjectParentDir => Some(&mut self.new_proj_parent_dir),
            FormField::CommandPaletteSearch => Some(&mut self.palette_query),
            FormField::KotlinLspPath => Some(&mut self.kotlin_lsp_path_input),
            FormField::ExplorerFilter => Some(&mut self.explorer_filter),
            FormField::EditorFind => Some(&mut self.editor_find_query),
        }
    }

    pub fn handle_form_key_down(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        let ks = &event.keystroke;
        let cmd = ks.modifiers.control || ks.modifiers.platform;
        let shift = ks.modifiers.shift;
        let key_lower = ks.key.to_ascii_lowercase();
        let key = key_lower.as_str();

        if cmd {
            match key {
                "k" => {
                    self.toggle_command_palette(cx);
                    return;
                }
                "s" if shift => {
                    if self.active_section == NavSection::Inspector {
                        self.save_active_tab_as_dialog(cx);
                    }
                    return;
                }
                "s" => {
                    self.save_active_tab(cx);
                    return;
                }
                "w" if self.active_section == NavSection::Inspector => {
                    if let Some(idx) = self.editor.active_index {
                        self.close_editor_tab(idx, cx);
                    }
                    return;
                }
                "tab" if self.active_section == NavSection::Inspector => {
                    self.cycle_editor_tab(shift, cx);
                    return;
                }
                "f" if self.active_section == NavSection::Inspector => {
                    self.editor_find_open = true;
                    self.active_form_field = Some(FormField::EditorFind);
                    cx.notify();
                    return;
                }
                "b" if shift => {
                    self.start_build(cx);
                    return;
                }
                "b" => {
                    self.toggle_left_explorer(cx);
                    return;
                }
                "j" => {
                    self.toggle_output_panel(cx);
                    return;
                }
                _ => {}
            }
        }

        if key == "escape" && (self.editor_find_open || self.show_command_palette) {
            self.editor_find_open = false;
            self.show_command_palette = false;
            self.active_form_field = None;
            cx.notify();
            return;
        }

        let Some(field) = self.active_form_field else {
            return;
        };

        if cmd {
            match key {
                "v" => {
                    if let Some(text) = cx.read_from_clipboard().and_then(|i| i.text()) {
                        let cleaned = if field == FormField::AiChatPrompt {
                            text
                        } else {
                            text.replace(['\r', '\n'], "")
                        };
                        if let Some(buf) = self.active_form_text_mut() {
                            buf.push_str(&cleaned);
                        }
                        cx.notify();
                    }
                    return;
                }
                "c" => {
                    // Never copy hidden API key credentials to the clipboard.
                    if field == FormField::AiProviderApiKey && !self.ai_form_show_key {
                        return;
                    }
                    let text = match field {
                        FormField::AiProviderName => self.ai_form_name.clone(),
                        FormField::AiProviderBaseUrl => self.ai_form_base_url.clone(),
                        FormField::AiProviderModel => self.ai_form_model.clone(),
                        FormField::AiProviderApiKey => self.ai_form_api_key.clone(),
                        FormField::AiModelFilter => self.ai_model_filter.clone(),
                        FormField::AiChatPrompt => self.ai_chat_input.clone(),
                        FormField::TerminalDefaultShell => self.terminal_shell_input.clone(),
                        FormField::WelcomeProjectSearch => self.project_search_query.clone(),
                        FormField::NewProjectName => self.new_proj_name.clone(),
                        FormField::NewProjectPackage => self.new_proj_package.clone(),
                        FormField::NewProjectParentDir => self.new_proj_parent_dir.clone(),
                        FormField::CommandPaletteSearch => self.palette_query.clone(),
                        FormField::KotlinLspPath => self.kotlin_lsp_path_input.clone(),
                        FormField::ExplorerFilter => self.explorer_filter.clone(),
                        FormField::EditorFind => self.editor_find_query.clone(),
                    };
                    if !text.is_empty() {
                        cx.write_to_clipboard(ClipboardItem::new_string(text));
                    }
                    return;
                }
                "a" => {
                    if let Some(buf) = self.active_form_text_mut() {
                        buf.clear();
                    }
                    cx.notify();
                    return;
                }
                _ => {}
            }
        }

        match key {
            "escape" => {
                self.active_form_field = None;
                self.show_command_palette = false;
                cx.notify();
            }
            "backspace" => {
                if let Some(buf) = self.active_form_text_mut() {
                    buf.pop();
                }
                cx.notify();
            }
            "enter" => match field {
                FormField::AiChatPrompt => {
                    self.send_ai_prompt(cx);
                }
                FormField::TerminalDefaultShell => {
                    self.save_terminal_shell_setting(cx);
                }
                FormField::KotlinLspPath => {
                    self.save_kotlin_lsp_path(cx);
                }
                FormField::NewProjectName
                | FormField::NewProjectPackage
                | FormField::NewProjectParentDir => {
                    self.create_new_project(cx);
                }
                FormField::WelcomeProjectSearch
                | FormField::AiModelFilter
                | FormField::ExplorerFilter => {
                    self.active_form_field = None;
                    cx.notify();
                }
                FormField::EditorFind => {
                    self.find_in_editor_next(false, cx);
                }
                FormField::CommandPaletteSearch => {
                    let q = self.palette_query.trim().to_lowercase();
                    if let Some(sec) = NavSection::ALL
                        .into_iter()
                        .find(|s| s.label().to_lowercase().contains(&q))
                    {
                        self.navigate(sec, cx);
                    }
                }
                _ => {
                    self.save_ai_provider_form(cx);
                }
            },
            _ => {
                if !cmd
                    && let Some(ch) = ks.key_char.as_deref()
                    && !ch.is_empty()
                    && let Some(buf) = self.active_form_text_mut()
                {
                    buf.push_str(ch);
                    cx.notify();
                }
            }
        }
    }

    pub fn select_ai_provider_by_id(&mut self, id: Uuid, cx: &mut Context<Self>) {
        self.selected_ai_provider_id = Some(id);
        if let Some(found) = self.ai_providers.iter().find(|p| p.config.id == id) {
            self.ai_provider = found.config.kind;
        }
        self.send(AppCommand::SelectAiProviderById(id));
        cx.notify();
    }

    pub fn start_new_ai_provider(&mut self, kind: AiProviderKind, cx: &mut Context<Self>) {
        self.ai_editing_id = None;
        if self.ai_models_kind != Some(kind) {
            self.ai_discovered_models.clear();
            self.ai_models_status = None;
            self.ai_model_filter.clear();
        }
        self.ai_form_kind = kind;
        self.ai_form_name = kind.label().to_string();
        self.ai_form_base_url = kind.default_base_url().to_string();
        self.ai_form_model = kind.default_model().to_string();
        self.ai_form_api_key.clear();
        self.ai_form_show_key = false;
        self.ai_form_enabled = true;
        self.active_form_field = Some(if kind.requires_api_key() {
            FormField::AiProviderApiKey
        } else {
            FormField::AiProviderBaseUrl
        });
        cx.notify();
    }

    pub fn edit_ai_provider(&mut self, id: Uuid, cx: &mut Context<Self>) {
        let Some(status) = self.ai_providers.iter().find(|p| p.config.id == id) else {
            return;
        };
        if self.ai_models_kind != Some(status.config.kind) {
            self.ai_discovered_models.clear();
            self.ai_models_status = None;
            self.ai_model_filter.clear();
        }
        self.ai_editing_id = Some(id);
        self.ai_form_kind = status.config.kind;
        self.ai_form_name = status.config.name.clone();
        self.ai_form_base_url = status
            .config
            .base_url
            .clone()
            .unwrap_or_else(|| status.config.kind.default_base_url().to_string());
        self.ai_form_model = status.config.default_model.clone();
        self.ai_form_api_key.clear();
        self.ai_form_show_key = false;
        self.ai_form_enabled = status.config.enabled;
        self.active_form_field = Some(FormField::AiProviderModel);
        cx.notify();
    }

    pub fn set_ai_form_model(&mut self, model: String, cx: &mut Context<Self>) {
        self.ai_form_model = model;
        cx.notify();
    }

    pub fn toggle_ai_form_show_key(&mut self, cx: &mut Context<Self>) {
        self.ai_form_show_key = !self.ai_form_show_key;
        cx.notify();
    }

    pub fn save_ai_provider_form(&mut self, cx: &mut Context<Self>) {
        let id = self.ai_editing_id.unwrap_or_else(Uuid::new_v4);
        let existing_secret_ref = self
            .ai_providers
            .iter()
            .find(|p| p.config.id == id)
            .map(|p| p.config.secret_ref.clone())
            .unwrap_or_else(|| format!("droidforge_ai_{id}"));
        let base_url = if self.ai_form_base_url.trim().is_empty() {
            Some(self.ai_form_kind.default_base_url().to_string())
        } else {
            Some(self.ai_form_base_url.trim().to_string())
        };
        let config = AiProviderConfig {
            id,
            name: if self.ai_form_name.trim().is_empty() {
                self.ai_form_kind.label().to_string()
            } else {
                self.ai_form_name.trim().to_string()
            },
            kind: self.ai_form_kind,
            base_url,
            default_model: if self.ai_form_model.trim().is_empty() {
                self.ai_form_kind.default_model().to_string()
            } else {
                self.ai_form_model.trim().to_string()
            },
            secret_ref: existing_secret_ref,
            enabled: self.ai_form_enabled,
        };
        let api_key = if self.ai_form_api_key.trim().is_empty() {
            None
        } else {
            Some(self.ai_form_api_key.trim().to_string())
        };
        // Immediately wipe raw credential from UI state memory after dispatching to keyring.
        self.ai_form_api_key.clear();
        self.ai_form_show_key = false;
        self.ai_editing_id = Some(id);
        self.selected_ai_provider_id = Some(id);
        self.ai_provider = config.kind;
        self.status_message = format!("Saving AI provider '{}'...", config.name);
        self.send(AppCommand::SaveAiProvider { config, api_key });
        cx.notify();
    }

    pub fn delete_ai_provider(&mut self, id: Uuid, cx: &mut Context<Self>) {
        if self.ai_editing_id == Some(id) {
            self.ai_editing_id = None;
        }
        self.send(AppCommand::DeleteAiProvider { id });
        cx.notify();
    }

    pub fn delete_ai_provider_key(&mut self, id: Uuid, cx: &mut Context<Self>) {
        self.send(AppCommand::DeleteAiProviderCredential { id });
        cx.notify();
    }

    pub fn set_default_ai_provider(&mut self, id: Uuid, cx: &mut Context<Self>) {
        self.settings.default_ai_provider_id = Some(id);
        self.selected_ai_provider_id = Some(id);
        self.send(AppCommand::SetDefaultAiProvider { id });
        cx.notify();
    }

    pub fn test_ai_provider(&mut self, id: Uuid, cx: &mut Context<Self>) {
        if let Some(p) = self.ai_providers.iter_mut().find(|p| p.config.id == id) {
            p.last_test_ok = None;
            p.last_test_message = Some("Testing connection...".to_string());
        }
        self.send(AppCommand::TestAiProvider { id });
        cx.notify();
    }

    pub fn browse_form_ai_models(&mut self, cx: &mut Context<Self>) {
        let id = self.ai_editing_id.unwrap_or_else(Uuid::new_v4);
        let secret_ref = self
            .ai_providers
            .iter()
            .find(|p| p.config.id == id)
            .map(|p| p.config.secret_ref.clone())
            .unwrap_or_else(|| format!("droidforge_ai_{id}"));
        let base_url = if self.ai_form_base_url.trim().is_empty() {
            self.ai_form_kind.default_base_url().to_string()
        } else {
            self.ai_form_base_url.trim().to_string()
        };
        let provider = AiProviderConfig {
            id,
            name: if self.ai_form_name.trim().is_empty() {
                self.ai_form_kind.label().to_string()
            } else {
                self.ai_form_name.trim().to_string()
            },
            kind: self.ai_form_kind,
            base_url: Some(base_url.clone()),
            default_model: self.ai_form_model.trim().to_string(),
            secret_ref,
            enabled: true,
        };
        let transient_api_key = (!self.ai_form_api_key.trim().is_empty())
            .then(|| self.ai_form_api_key.trim().to_string());
        self.ai_models_loading = true;
        self.ai_models_kind = Some(provider.kind);
        self.ai_models_status = Some(format!("Fetching live models from {base_url}..."));
        self.send(AppCommand::BrowseAiModels {
            provider,
            transient_api_key,
        });
        cx.notify();
    }

    pub fn browse_active_ai_models(&mut self, cx: &mut Context<Self>) {
        let Some(active) = self.active_ai_status().cloned() else {
            self.ai_models_status = Some("Configure or select a provider first.".to_string());
            cx.notify();
            return;
        };
        self.ai_models_loading = true;
        self.ai_models_kind = Some(active.config.kind);
        self.ai_models_status = Some(format!(
            "Fetching working models for '{}'...",
            active.config.name
        ));
        self.send(AppCommand::BrowseAiModels {
            provider: active.config,
            transient_api_key: None,
        });
        cx.notify();
    }

    pub fn select_discovered_model(
        &mut self,
        model_id: String,
        apply_to_active: bool,
        cx: &mut Context<Self>,
    ) {
        self.ai_form_model = model_id.clone();
        if apply_to_active {
            if let Some(active_id) = self.selected_ai_provider_id {
                self.send(AppCommand::UpdateAiProviderModel {
                    id: active_id,
                    model: model_id.clone(),
                });
            }
        } else if let Some(edit_id) = self.ai_editing_id {
            self.send(AppCommand::UpdateAiProviderModel {
                id: edit_id,
                model: model_id.clone(),
            });
        }
        self.status_message = format!("Selected AI model: {model_id}");
        cx.notify();
    }

    pub fn toggle_ai_models_chat_only(&mut self, cx: &mut Context<Self>) {
        self.ai_models_chat_only = !self.ai_models_chat_only;
        cx.notify();
    }

    pub fn toggle_ai_consent(&mut self, cx: &mut Context<Self>) {
        self.ai_remote_consent = !self.ai_remote_consent;
        cx.notify();
    }

    pub fn send_ai_prompt(&mut self, cx: &mut Context<Self>) {
        let prompt = self.ai_chat_input.trim().to_string();
        if prompt.is_empty() || self.ai_loading {
            return;
        }
        let (pname, model) = self
            .active_ai_status()
            .map(|s| (s.config.name.clone(), s.config.default_model.clone()))
            .unwrap_or_else(|| {
                (
                    self.ai_provider.label().to_string(),
                    self.ai_provider.default_model().to_string(),
                )
            });
        self.ai_chat_history.push(AiChatMessage {
            role: "user".to_string(),
            provider_name: pname,
            model,
            content: prompt.clone(),
            timestamp: chrono::Utc::now(),
        });
        self.ai_chat_input.clear();
        self.send(AppCommand::SendAiPrompt {
            prompt,
            context: String::new(),
            user_consented: self.ai_remote_consent,
        });
        cx.notify();
    }

    pub fn clear_ai_chat(&mut self, cx: &mut Context<Self>) {
        self.ai_chat_history.clear();
        self.ai_last_response = None;
        cx.notify();
    }

    pub fn copy_last_ai_response(&mut self, cx: &mut Context<Self>) {
        if let Some(resp) = &self.ai_last_response {
            cx.write_to_clipboard(ClipboardItem::new_string(resp.clone()));
            self.status_message = "Copied AI response to clipboard".to_string();
            cx.notify();
        }
    }

    pub fn explain_selected_code(&mut self, cx: &mut Context<Self>) {
        let Some(tab) = self.editor.active_tab() else {
            self.status_message = "Open a file in the Editor first".to_string();
            cx.notify();
            return;
        };
        let label = tab.display_title();
        let code = tab
            .selected_text()
            .filter(|s| !s.trim().is_empty())
            .map(ToString::to_string)
            .unwrap_or_else(|| tab.content.chars().take(4000).collect());
        let prompt =
            format!("Explain this code from '{label}' and flag any Android bugs or improvements.");
        self.ai_chat_history.push(AiChatMessage {
            role: "user".to_string(),
            provider_name: self.ai_provider.label().to_string(),
            model: self
                .active_ai_status()
                .map(|s| s.config.default_model.clone())
                .unwrap_or_default(),
            content: prompt.clone(),
            timestamp: chrono::Utc::now(),
        });
        self.active_section = NavSection::AiAssistant;
        self.ai_subtab = AiSubTab::Chat;
        self.send(AppCommand::SendAiPrompt {
            prompt,
            context: code,
            user_consented: self.ai_remote_consent,
        });
        cx.notify();
    }

    pub fn explain_build_errors(&mut self, cx: &mut Context<Self>) {
        let diagnostics_text = if self.build_diagnostics.is_empty() {
            "No parsed compiler diagnostics available.".to_string()
        } else {
            self.build_diagnostics
                .iter()
                .map(|d| format!("{:?}: {}", d.severity, d.message))
                .collect::<Vec<_>>()
                .join("\n")
        };
        self.ai_chat_history.push(AiChatMessage {
            role: "user".to_string(),
            provider_name: self.ai_provider.label().to_string(),
            model: self
                .active_ai_status()
                .map(|s| s.config.default_model.clone())
                .unwrap_or_default(),
            content: "Explain current Gradle build errors".to_string(),
            timestamp: chrono::Utc::now(),
        });
        self.send(AppCommand::ExplainBuildErrors {
            diagnostics_text,
            user_consented: self.ai_remote_consent,
        });
        cx.notify();
    }

    pub fn analyze_logcat_crash(&mut self, cx: &mut Context<Self>) {
        let mut recent_errs: Vec<_> = self
            .logcat_entries
            .iter()
            .rev()
            .filter(|e| e.is_crash || e.is_anr || e.level >= LogLevel::Error)
            .take(25)
            .collect();
        recent_errs.reverse();
        let excerpt = recent_errs
            .into_iter()
            .map(|e| {
                format!(
                    "{} {} {}: {}",
                    e.timestamp_raw,
                    e.level.short(),
                    e.tag,
                    e.message
                )
            })
            .collect::<Vec<_>>()
            .join("\n");
        let logcat_excerpt = if excerpt.is_empty() {
            "No recent crash or error Logcat entries captured.".to_string()
        } else {
            excerpt
        };
        self.ai_chat_history.push(AiChatMessage {
            role: "user".to_string(),
            provider_name: self.ai_provider.label().to_string(),
            model: self
                .active_ai_status()
                .map(|s| s.config.default_model.clone())
                .unwrap_or_default(),
            content: "Analyze recent Logcat crash/error entries".to_string(),
            timestamp: chrono::Utc::now(),
        });
        self.send(AppCommand::AnalyzeLogcatCrash {
            logcat_excerpt,
            user_consented: self.ai_remote_consent,
        });
        cx.notify();
    }

    pub fn cancel_ai_request(&mut self, cx: &mut Context<Self>) {
        self.send(AppCommand::CancelAiRequest);
        cx.notify();
    }

    pub fn persist_settings(&mut self, cx: &mut Context<Self>) {
        let snapshot = self.settings.clone();
        self.send(AppCommand::SaveSettings(snapshot));
        cx.notify();
    }

    pub fn adjust_ai_timeout(&mut self, delta: i64, cx: &mut Context<Self>) {
        let next = (self.settings.ai_request_timeout_secs as i64 + delta).clamp(10, 300) as u64;
        self.settings.ai_request_timeout_secs = next;
        self.persist_settings(cx);
    }

    pub fn adjust_device_refresh(&mut self, delta: i64, cx: &mut Context<Self>) {
        let next = (self.settings.auto_refresh_devices_secs as i64 + delta).clamp(5, 120) as u64;
        self.settings.auto_refresh_devices_secs = next;
        self.persist_settings(cx);
    }

    pub fn adjust_logcat_capacity(&mut self, delta: i64, cx: &mut Context<Self>) {
        let next =
            (self.settings.logcat_buffer_capacity as i64 + delta).clamp(1_000, 100_000) as usize;
        self.settings.logcat_buffer_capacity = next;
        self.persist_settings(cx);
    }

    pub fn adjust_editor_font_size(&mut self, delta: i32, cx: &mut Context<Self>) {
        let next = (self.settings.editor_font_size as i32 + delta).clamp(10, 24) as u16;
        self.settings.editor_font_size = next;
        self.persist_settings(cx);
    }

    pub fn set_editor_tab_size(&mut self, size: usize, cx: &mut Context<Self>) {
        self.settings.editor_tab_size = size;
        self.persist_settings(cx);
    }

    pub fn toggle_editor_line_numbers(&mut self, cx: &mut Context<Self>) {
        self.settings.editor_show_line_numbers = !self.settings.editor_show_line_numbers;
        self.persist_settings(cx);
    }

    pub fn toggle_editor_word_wrap(&mut self, cx: &mut Context<Self>) {
        self.settings.editor_word_wrap = !self.settings.editor_word_wrap;
        self.persist_settings(cx);
    }

    pub fn toggle_editor_autosave(&mut self, cx: &mut Context<Self>) {
        self.settings.editor_autosave = !self.settings.editor_autosave;
        self.persist_settings(cx);
    }

    pub fn toggle_stop_daemons_after_build(&mut self, cx: &mut Context<Self>) {
        self.settings.stop_gradle_daemons_after_build =
            !self.settings.stop_gradle_daemons_after_build;
        self.persist_settings(cx);
    }

    pub fn toggle_ui_compact(&mut self, cx: &mut Context<Self>) {
        self.settings.ui_compact = !self.settings.ui_compact;
        self.persist_settings(cx);
    }

    pub fn set_startup_section(&mut self, section: NavSection, cx: &mut Context<Self>) {
        self.settings.startup_section = section;
        self.persist_settings(cx);
    }

    pub fn adjust_terminal_font_size(&mut self, delta: i32, cx: &mut Context<Self>) {
        let next = (self.settings.terminal_font_size as i32 + delta).clamp(10, 22) as u16;
        self.settings.terminal_font_size = next;
        self.persist_settings(cx);
    }

    pub fn save_terminal_shell_setting(&mut self, cx: &mut Context<Self>) {
        let v = self.terminal_shell_input.trim();
        self.settings.terminal_default_shell = if v.is_empty() {
            None
        } else {
            Some(v.to_string())
        };
        self.persist_settings(cx);
    }

    pub fn browse_setting_path(&mut self, which: &'static str, cx: &mut Context<Self>) {
        let task = cx.background_executor().spawn(async move {
            match which {
                "sdk" => crate::dialogs::pick_directory("Select Android SDK Root"),
                "jdk" => crate::dialogs::pick_directory("Select JDK Home Directory"),
                "adb" => crate::dialogs::pick_executable("Select adb Executable"),
                "emulator" => crate::dialogs::pick_executable("Select emulator Executable"),
                "scrcpy" => crate::dialogs::pick_executable("Select scrcpy Executable"),
                _ => None,
            }
        });
        cx.spawn(async move |this, cx| {
            if let Some(path) = task.await {
                let _ = this.update(cx, |app, cx| {
                    match which {
                        "sdk" => app.settings.sdk_root_override = Some(path),
                        "jdk" => app.settings.jdk_path_override = Some(path),
                        "adb" => app.settings.adb_path_override = Some(path),
                        "emulator" => app.settings.emulator_path_override = Some(path),
                        "scrcpy" => app.settings.scrcpy_path_override = Some(path),
                        _ => {}
                    }
                    app.persist_settings(cx);
                });
            }
        })
        .detach();
    }

    pub fn clear_setting_path(&mut self, which: &'static str, cx: &mut Context<Self>) {
        match which {
            "sdk" => self.settings.sdk_root_override = None,
            "jdk" => self.settings.jdk_path_override = None,
            "adb" => self.settings.adb_path_override = None,
            "emulator" => self.settings.emulator_path_override = None,
            "scrcpy" => self.settings.scrcpy_path_override = None,
            _ => {}
        }
        self.persist_settings(cx);
    }

    pub fn clear_output(&mut self, cx: &mut Context<Self>) {
        self.output_lines.clear();
        self.send(AppCommand::ClearOutput);
        cx.notify();
    }

    fn drain_core_events(&mut self, cx: &mut Context<Self>) -> bool {
        let pending: Vec<AppEvent> = {
            let Some(core) = self.core.as_mut() else {
                return false;
            };
            let mut events = Vec::new();
            while let Ok(event) = core.events.try_recv() {
                events.push(event);
            }
            events
        };
        let changed = !pending.is_empty();

        for event in pending {
            match event {
                AppEvent::Initialized {
                    readiness,
                    devices,
                    projects,
                    recent_builds,
                    settings,
                } => {
                    let readiness_ref = &*readiness;
                    self.theme_mode = settings.theme;
                    self.active_section = if self.force_ide_start {
                        if self.active_section == NavSection::Overview {
                            NavSection::Inspector
                        } else {
                            self.active_section
                        }
                    } else if projects.is_empty() {
                        NavSection::Overview
                    } else {
                        settings.startup_section
                    };
                    self.terminal_shell_input =
                        settings.terminal_default_shell.clone().unwrap_or_default();
                    self.kotlin_lsp_path_input = settings
                        .kotlin_lsp_path_override
                        .as_ref()
                        .map(|p| p.display().to_string())
                        .unwrap_or_default();
                    self.selected_ai_provider_id = settings.default_ai_provider_id;
                    self.settings = settings;
                    self.selected_project_id = projects.first().map(|p| p.id);
                    self.selected_device_serial = devices.first().map(|d| d.serial.clone());
                    self.status_message = if readiness_ref.using_mock_backend {
                        format!("Ready (Mock ADB) — {} device(s)", devices.len())
                    } else if readiness_ref.adb.available {
                        format!("Ready — {} device(s)", devices.len())
                    } else {
                        "Ready — ADB not detected".to_string()
                    };
                    self.readiness = Some(*readiness);
                    self.devices = devices;
                    self.projects = projects;
                    self.recent_builds = recent_builds;
                    self.refresh_project_files();
                    if self.settings.kotlin_lsp_enabled {
                        let root = self.active_project().map(|p| p.root_path.clone());
                        if root.is_some() {
                            self.send(AppCommand::StartKotlinLsp { project_root: root });
                        }
                    }
                }
                AppEvent::DevicesUpdated { adb, devices } => {
                    self.status_message = if adb.is_mock {
                        format!("Mock ADB: {} device(s)", devices.len())
                    } else if adb.available {
                        format!("ADB: {} device(s) connected", devices.len())
                    } else {
                        "ADB unavailable".to_string()
                    };
                    if self.selected_device_serial.is_none() {
                        self.selected_device_serial = devices.first().map(|d| d.serial.clone());
                    }
                    if let Some(readiness) = self.readiness.as_mut() {
                        readiness.using_mock_backend = adb.is_mock;
                        readiness.adb = adb;
                    }
                    self.devices = devices;
                }
                AppEvent::ProjectsUpdated { projects } => {
                    if let Some(target_path) = self.pending_open_project_path.take()
                        && let Some(matched) = projects.iter().find(|p| p.root_path == target_path)
                    {
                        let matched_id = matched.id;
                        self.projects = projects;
                        if self.keep_cli_section {
                            self.select_project(matched_id, cx);
                        } else {
                            self.open_project_in_editor(matched_id, cx);
                        }
                        if self.pending_auto_sync_gradle {
                            self.pending_auto_sync_gradle = false;
                            self.sync_gradle_project(cx);
                        }
                        continue;
                    }
                    let created_name = if self.new_proj_creating {
                        self.new_proj_creating = false;
                        Some(self.new_proj_name.trim().to_string())
                    } else {
                        None
                    };
                    if let Some(name) = created_name
                        && let Some(created) = projects.iter().find(|p| p.name == name)
                    {
                        let created_id = created.id;
                        self.projects = projects;
                        self.open_project_in_editor(created_id, cx);
                        continue;
                    }
                    if self.selected_project_id.is_none() {
                        self.selected_project_id = projects.first().map(|p| p.id);
                    }
                    self.projects = projects;
                    self.refresh_project_files();
                }
                AppEvent::BuildStateChanged {
                    is_building,
                    active_record,
                } => {
                    self.is_building = is_building;
                    if is_building {
                        self.status_message = "Gradle build running...".to_string();
                    } else if let Some(rec) = active_record {
                        self.status_message =
                            format!("Build {}: {}", rec.project_name, rec.status.label());
                    }
                }
                AppEvent::BuildDiagnosticAdded { diagnostic } => {
                    if self.build_diagnostics.len() < 200 {
                        self.build_diagnostics.push(diagnostic);
                    }
                }
                AppEvent::BuildHistoryUpdated { recent_builds } => {
                    self.recent_builds = recent_builds;
                }
                AppEvent::LogcatBatch { entries } => {
                    if !self.logcat_paused {
                        for entry in entries {
                            if self.logcat_entries.len() >= MAX_UI_LOGCAT_LINES {
                                self.logcat_entries.pop_front();
                            }
                            self.logcat_entries.push_back(entry);
                        }
                    }
                }
                AppEvent::LogcatStateChanged {
                    streaming_serial,
                    paused,
                } => {
                    self.logcat_streaming_serial = streaming_serial;
                    self.logcat_paused = paused;
                }
                AppEvent::StreamingSessionsUpdated {
                    sessions,
                    scrcpy_version,
                } => {
                    self.streaming_sessions = sessions;
                    if scrcpy_version.is_some() {
                        self.scrcpy_version = scrcpy_version;
                    }
                }
                AppEvent::AiProvidersUpdated {
                    providers,
                    default_provider_id,
                } => {
                    // Preserve last connection test status across refreshes for matching IDs.
                    let prev = std::mem::take(&mut self.ai_providers);
                    self.ai_providers = providers
                        .into_iter()
                        .map(|mut item| {
                            if let Some(old) = prev.iter().find(|o| o.config.id == item.config.id) {
                                item.last_test_ok = old.last_test_ok;
                                item.last_test_message = old.last_test_message.clone();
                            }
                            item
                        })
                        .collect();
                    self.settings.default_ai_provider_id = default_provider_id;
                    if self.selected_ai_provider_id.is_none()
                        || !self
                            .ai_providers
                            .iter()
                            .any(|p| Some(p.config.id) == self.selected_ai_provider_id)
                    {
                        self.selected_ai_provider_id = default_provider_id
                            .or_else(|| self.ai_providers.first().map(|p| p.config.id));
                    }
                    if let Some(active) = self.active_ai_status() {
                        self.ai_provider = active.config.kind;
                    }
                }
                AppEvent::AiProviderTestResult { id, ok, message } => {
                    if let Some(p) = self.ai_providers.iter_mut().find(|p| p.config.id == id) {
                        p.last_test_ok = Some(ok);
                        p.last_test_message = Some(message.clone());
                    }
                    self.status_message = message;
                }
                AppEvent::AiModelsListed {
                    provider_id: _,
                    kind,
                    base_url,
                    models,
                    error,
                } => {
                    self.ai_models_loading = false;
                    self.ai_models_kind = Some(kind);
                    if let Some(err) = error {
                        self.ai_discovered_models.clear();
                        self.ai_models_status = Some(err);
                    } else {
                        let chat_ready = models.iter().filter(|m| m.is_chat_capable).count();
                        self.ai_models_status = Some(format!(
                            "Loaded {} model(s) ({} chat-ready) from {}",
                            models.len(),
                            chat_ready,
                            base_url
                        ));
                        self.ai_discovered_models = models;
                    }
                }
                AppEvent::OllamaModelsUpdated {
                    base_url,
                    models,
                    error,
                } => {
                    self.ai_models_loading = false;
                    self.ai_models_kind = Some(AiProviderKind::Ollama);
                    if let Some(err) = error {
                        self.ai_discovered_models.clear();
                        self.ai_models_status = Some(err);
                    } else {
                        self.ai_models_status =
                            Some(format!("Found {} model(s) at {base_url}", models.len()));
                        self.ai_discovered_models = models
                            .into_iter()
                            .map(|id| AiModelInfo {
                                id,
                                display_name: None,
                                owned_by: Some("ollama".to_string()),
                                is_chat_capable: true,
                            })
                            .collect();
                    }
                }
                AppEvent::AiStateChanged { loading } => {
                    self.ai_loading = loading;
                }
                AppEvent::AiResponseReceived {
                    provider_name,
                    model,
                    response,
                } => {
                    self.ai_last_response = Some(response.clone());
                    self.ai_chat_history.push(AiChatMessage {
                        role: "assistant".to_string(),
                        provider_name,
                        model,
                        content: response,
                        timestamp: chrono::Utc::now(),
                    });
                }
                AppEvent::TerminalOutput { chunk } => {
                    self.terminal_output.push_str(&chunk);
                    if self.terminal_output.len() > MAX_TERMINAL_OUTPUT_BYTES {
                        let mut cut = self.terminal_output.len() - MAX_TERMINAL_OUTPUT_BYTES;
                        while cut < self.terminal_output.len()
                            && !self.terminal_output.is_char_boundary(cut)
                        {
                            cut += 1;
                        }
                        self.terminal_output.drain(..cut);
                    }
                }
                AppEvent::TerminalStateChanged { active, shell } => {
                    self.terminal_active = active;
                    self.terminal_shell = shell.clone();
                    if active {
                        let label = shell.as_deref().unwrap_or("shell");
                        self.status_message = format!("Terminal running ({label})");
                    } else {
                        self.status_message = "Terminal stopped".to_string();
                    }
                }
                AppEvent::SettingsUpdated { settings } => {
                    self.theme_mode = settings.theme;
                    self.settings = settings;
                }
                AppEvent::ReadinessUpdated { readiness } => {
                    self.readiness = Some(readiness);
                }
                AppEvent::LspStatusChanged { status } => {
                    self.status_message = status.short_label();
                    self.lsp_status = status;
                }
                AppEvent::LspDiagnosticsUpdated { path, diagnostics } => {
                    if diagnostics.is_empty() {
                        self.lsp_diagnostics.remove(&path);
                    } else {
                        self.lsp_diagnostics.insert(path, diagnostics);
                    }
                }
                AppEvent::LspCompletionReceived { path, items } => {
                    if self.editor.active_tab().map(|t| &t.path) == Some(&path) {
                        self.lsp_completions = items;
                        self.lsp_completion_selected = 0;
                        self.lsp_completion_open = !self.lsp_completions.is_empty();
                    }
                }
                AppEvent::LspSignatureHelpReceived {
                    path,
                    signature_help,
                } => {
                    if self.editor.active_tab().map(|t| &t.path) == Some(&path) {
                        self.lsp_signature_help = signature_help;
                    }
                }
                AppEvent::LspHoverReceived { path, hover } => {
                    if self.editor.active_tab().map(|t| &t.path) == Some(&path) {
                        self.lsp_hover = hover;
                    }
                }
                AppEvent::LspDefinitionReceived { path: _, locations } => {
                    if let Some(loc) = locations.into_iter().next() {
                        self.open_project_file(loc.path.clone(), cx);
                        if let Some(tab) = self.editor.active_tab_mut() {
                            tab.set_cursor_lsp_position(
                                loc.range.start.line,
                                loc.range.start.character,
                            );
                        }
                        self.editor_scroll_line = loc.range.start.line.saturating_sub(5) as usize;
                    } else {
                        self.status_message = "No definition found.".to_string();
                    }
                }
                AppEvent::LspReferencesReceived { path: _, locations } => {
                    self.status_message = format!("Found {} reference(s).", locations.len());
                    self.lsp_references = locations;
                }
                AppEvent::LspOrganizeImportsResult { path, edits } => {
                    if let Some(tab) = self.editor.tabs.iter_mut().find(|t| t.path == path) {
                        if edits.is_empty() {
                            self.status_message = "Imports already organized.".to_string();
                        } else {
                            tab.apply_lsp_edits(edits);
                            self.sync_active_tab_change();
                            self.status_message = "Organized Kotlin imports.".to_string();
                        }
                    }
                }
                AppEvent::LspSemanticTokensReceived { path, tokens } => {
                    self.lsp_semantic_tokens.insert(path, tokens);
                }
                AppEvent::GradleSyncStatusChanged { status } => {
                    self.status_message = status.message.clone();
                    self.gradle_sync_status = status;
                }
                AppEvent::GradleDaemonStatusChanged { status } => {
                    self.status_message = status.message.clone();
                    self.gradle_daemon_status = status;
                }
                AppEvent::OutputAppended { line } => {
                    if self.output_lines.len() >= MAX_OUTPUT_LINES {
                        self.output_lines.pop_front();
                    }
                    self.output_lines.push_back(line);
                }
                AppEvent::Error { context, message } => {
                    self.new_proj_creating = false;
                    self.last_error = Some(format!("{context}: {message}"));
                    if self.output_lines.len() >= MAX_OUTPUT_LINES {
                        self.output_lines.pop_front();
                    }
                    self.output_lines.push_back(OutputLogLine {
                        timestamp: chrono::Utc::now(),
                        source: context,
                        severity: OutputSeverity::Error,
                        message,
                    });
                }
            }
        }

        if changed {
            cx.notify();
        }
        true
    }
}

impl Drop for DroidForgeApp {
    fn drop(&mut self) {
        if let Some(core) = &self.core {
            core.send(AppCommand::Shutdown);
        }
    }
}

fn is_gradle_file_name(path: &std::path::Path) -> bool {
    let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
        return false;
    };
    matches!(
        name,
        "settings.gradle"
            | "settings.gradle.kts"
            | "build.gradle"
            | "build.gradle.kts"
            | "gradle.properties"
            | "libs.versions.toml"
            | "gradle-wrapper.properties"
    )
}
