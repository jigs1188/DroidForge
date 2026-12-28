//! Application core orchestrating background services for DroidForge.
//!
//! `droidforge-app` (GPUI) communicates exclusively with `CoreHandle` via typed
//! `AppCommand` and `AppEvent` messages. No blocking filesystem, SQLite, or
//! process operations execute on the UI thread.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use chrono::Utc;
use droidforge_adb::{AdbClient, CliAdbClient, MockAdbClient};
use droidforge_ai::{
    AiAssistantClient, AiRequest, HttpAiClient, build_crash_analysis_prompt,
    build_error_explanation_prompt,
};
use droidforge_build::{BuildEngine, GradleBuildEngine, parse_gradle_diagnostic};
use droidforge_devices::DeviceManager;
use droidforge_domain::{
    AiProviderConfig, AiProviderKind, AiProviderStatus, AppCommand, AppEvent, AppSettings,
    BuildStatus, BuildTarget, GradleSyncPhase, GradleSyncStatus, LspServerStatus, OutputLogLine,
    OutputSeverity, SystemReadiness,
};
use droidforge_logcat::{BoundedLogBuffer, export_entries, parse_threadtime_line};
use droidforge_lsp::{
    LspClient, LspNotification, discover_kotlin_lsp_executable, is_gradle_config_file,
};
use droidforge_persistence::{Database, OsKeyringSecretStore, SecretStore};
use droidforge_process::terminal::PtyTerminalSession;
use droidforge_process::{
    ProcessRunner, ProcessSpec, ProcessStreamLine, StreamKind, TokioProcessRunner,
};
use droidforge_projects::{ProjectManager, inspect_gradle_project};
use droidforge_sdk::SdkManager;
use droidforge_streaming::{ScrcpyManager, ScreenStreamer, discover_scrcpy_executable};
use droidforge_util::AppPaths;
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;
use tracing::{debug, error, info, warn};
use uuid::Uuid;

const COMMAND_CHANNEL_CAPACITY: usize = 64;
const EVENT_CHANNEL_CAPACITY: usize = 512;

/// Handle held by the GPUI frontend to send commands and receive events.
#[derive(Debug)]
pub struct CoreHandle {
    pub commands: mpsc::Sender<AppCommand>,
    pub events: mpsc::Receiver<AppEvent>,
    _runtime_guard: Arc<std::thread::JoinHandle<()>>,
}

impl CoreHandle {
    /// Start the background Tokio runtime and `AppCore` actor loop on a dedicated thread.
    pub fn spawn() -> anyhow::Result<Self> {
        let (cmd_tx, cmd_rx) = mpsc::channel(COMMAND_CHANNEL_CAPACITY);
        let (evt_tx, evt_rx) = mpsc::channel(EVENT_CHANNEL_CAPACITY);

        let handle = std::thread::Builder::new()
            .name("droidforge-core".to_string())
            .spawn(move || {
                let rt = match tokio::runtime::Builder::new_multi_thread()
                    .worker_threads(2)
                    .enable_all()
                    .build()
                {
                    Ok(rt) => rt,
                    Err(err) => {
                        error!(error = %err, "failed to initialize Tokio runtime");
                        return;
                    }
                };

                rt.block_on(async move {
                    let mut core = AppCore::new(evt_tx);
                    core.run(cmd_rx).await;
                });
            })?;

        Ok(Self {
            commands: cmd_tx,
            events: evt_rx,
            _runtime_guard: Arc::new(handle),
        })
    }

    /// Send a command to the core without blocking the UI thread.
    pub fn send(&self, cmd: AppCommand) {
        if let Err(err) = self.commands.try_send(cmd) {
            warn!(error = %err, "dropped command because core channel is full or closed");
        }
    }
}

/// Core state owned exclusively by the background Tokio runtime.
struct AppCore {
    evt_tx: mpsc::Sender<AppEvent>,
    db: Option<Database>,
    settings: AppSettings,
    process_runner: Arc<dyn ProcessRunner>,
    device_manager: DeviceManager,
    project_manager: ProjectManager,
    sdk_manager: SdkManager,
    build_engine: Arc<dyn BuildEngine>,
    streamer: Arc<dyn ScreenStreamer>,
    secrets: Arc<dyn SecretStore>,
    ai_client: Option<Arc<dyn AiAssistantClient>>,
    active_ai_provider: AiProviderKind,
    active_ai_provider_id: Option<Uuid>,
    active_ai_cancel: Option<CancellationToken>,
    active_terminal: Option<PtyTerminalSession>,
    cancel: CancellationToken,
    active_build_cancel: Option<CancellationToken>,
    active_logcat_cancel: Option<CancellationToken>,
    logcat_paused: bool,
    logcat_buffer: BoundedLogBuffer,
    database_ready: bool,
    active_lsp: Option<Arc<LspClient>>,
    active_lsp_root: Option<PathBuf>,
    active_sync_cancel: Option<CancellationToken>,
}

impl AppCore {
    fn new(evt_tx: mpsc::Sender<AppEvent>) -> Self {
        let (db, database_ready) = match AppPaths::resolve() {
            Ok(paths) => match Database::open(&paths.database_path) {
                Ok(db) => {
                    info!(path = %paths.database_path.display(), "SQLite database ready");
                    (Some(db), true)
                }
                Err(err) => {
                    warn!(error = %err, "falling back to in-memory database");
                    match Database::open_in_memory() {
                        Ok(mem_db) => (Some(mem_db), true),
                        Err(_) => (None, false),
                    }
                }
            },
            Err(err) => {
                warn!(error = %err, "could not resolve OS directories; using in-memory database");
                match Database::open_in_memory() {
                    Ok(mem_db) => (Some(mem_db), true),
                    Err(_) => (None, false),
                }
            }
        };

        let settings = db
            .as_ref()
            .and_then(|d| d.load_settings().ok())
            .unwrap_or_default();

        let process_runner: Arc<dyn ProcessRunner> = Arc::new(TokioProcessRunner::new());
        let adb: Arc<dyn AdbClient> = if settings.use_mock_adb_when_unavailable {
            Arc::new(MockAdbClient::with_sample_devices())
        } else {
            Arc::new(CliAdbClient::new(
                Arc::clone(&process_runner),
                settings.adb_path_override.clone(),
            ))
        };

        let device_manager = DeviceManager::new(adb, db.clone());
        let project_manager = ProjectManager::new(db.clone());
        let sdk_manager = SdkManager::with_runner(
            settings.sdk_root_override.clone(),
            Arc::clone(&process_runner),
        );
        let build_engine: Arc<dyn BuildEngine> =
            Arc::new(GradleBuildEngine::new(Arc::clone(&process_runner)));
        let streamer: Arc<dyn ScreenStreamer> = Arc::new(ScrcpyManager::new(
            settings.scrcpy_path_override.clone(),
            Arc::clone(&process_runner),
        ));
        // Uses OS-native credential vault (Windows Credential Manager, macOS Keychain, Linux Secret Service).
        let secrets: Arc<dyn SecretStore> = Arc::new(OsKeyringSecretStore::droidforge_default());
        let ai_client: Option<Arc<dyn AiAssistantClient>> = HttpAiClient::new(Arc::clone(&secrets))
            .ok()
            .map(|c| Arc::new(c) as Arc<dyn AiAssistantClient>);
        let active_ai_provider_id = settings.default_ai_provider_id;
        let logcat_buffer = BoundedLogBuffer::new(settings.logcat_buffer_capacity);

        Self {
            evt_tx,
            db,
            settings,
            process_runner,
            device_manager,
            project_manager,
            sdk_manager,
            build_engine,
            streamer,
            secrets,
            ai_client,
            active_ai_provider: AiProviderKind::Ollama,
            active_ai_provider_id,
            active_ai_cancel: None,
            active_terminal: None,
            cancel: CancellationToken::new(),
            active_build_cancel: None,
            active_logcat_cancel: None,
            logcat_paused: false,
            logcat_buffer,
            database_ready,
            active_lsp: None,
            active_lsp_root: None,
            active_sync_cancel: None,
        }
    }

    async fn emit(&self, event: AppEvent) {
        let _ = self.evt_tx.send(event).await;
    }

    async fn log(&self, source: &str, severity: OutputSeverity, message: impl Into<String>) {
        self.emit(AppEvent::OutputAppended {
            line: OutputLogLine {
                timestamp: Utc::now(),
                source: source.to_string(),
                severity,
                message: message.into(),
            },
        })
        .await;
    }

    fn rebuild_device_manager(&mut self, use_mock: bool) {
        let adb: Arc<dyn AdbClient> = if use_mock {
            Arc::new(MockAdbClient::with_sample_devices())
        } else {
            Arc::new(CliAdbClient::new(
                Arc::clone(&self.process_runner),
                self.settings.adb_path_override.clone(),
            ))
        };
        self.device_manager = DeviceManager::new(adb, self.db.clone());
    }

    async fn build_readiness(&self, adb_status: droidforge_domain::AdbStatus) -> SystemReadiness {
        let (sdk, avds) = self.sdk_manager.probe_full(self.cancel.clone()).await;
        let scrcpy_available =
            discover_scrcpy_executable(self.settings.scrcpy_path_override.as_deref()).is_some();
        SystemReadiness {
            using_mock_backend: adb_status.is_mock,
            adb: adb_status,
            sdk,
            avds,
            scrcpy_available,
            database_ready: self.database_ready,
        }
    }

    async fn run(&mut self, mut cmd_rx: mpsc::Receiver<AppCommand>) {
        while let Some(cmd) = cmd_rx.recv().await {
            match cmd {
                AppCommand::Initialize => self.handle_initialize().await,
                AppCommand::RefreshSdk => self.handle_refresh_sdk().await,
                AppCommand::RefreshDevices => self.handle_refresh_devices().await,
                AppCommand::RestartAdbServer => self.handle_restart_adb_server().await,
                AppCommand::ConnectTcpDevice { address } => {
                    self.handle_connect_tcp(address).await;
                }
                AppCommand::DisconnectTcpDevice { target } => {
                    self.handle_disconnect_tcp(target).await;
                }
                AppCommand::CaptureScreenshot {
                    serial,
                    output_path,
                } => self.handle_screenshot(serial, output_path).await,
                AppCommand::InstallApk { serial, apk_path } => {
                    self.handle_install_apk(serial, apk_path).await;
                }
                AppCommand::UninstallPackage {
                    serial,
                    package_name,
                } => self.handle_uninstall_package(serial, package_name).await,
                AppCommand::LaunchApp {
                    serial,
                    package_name,
                } => self.handle_launch_app(serial, package_name).await,
                AppCommand::SetMockAdbMode(enabled) => self.handle_set_mock_mode(enabled).await,
                AppCommand::RegisterProject { path } => self.handle_register_project(path).await,
                AppCommand::CreateProject(req) => self.handle_create_project(req).await,
                AppCommand::RefreshProject { id } => self.handle_refresh_project(id).await,
                AppCommand::RemoveProject { id } => self.handle_remove_project(id).await,
                AppCommand::StartBuild { project_id, target } => {
                    self.handle_gradle_task(project_id, target.gradle_task(), target, None)
                        .await;
                }
                AppCommand::BuildAndDeploy {
                    project_id,
                    serial,
                    target,
                } => {
                    self.handle_gradle_task(project_id, target.gradle_task(), target, Some(serial))
                        .await;
                }
                AppCommand::CleanProject { project_id } => {
                    self.handle_gradle_task(project_id, "clean", BuildTarget::DebugApk, None)
                        .await;
                }
                AppCommand::RunUnitTests { project_id } => {
                    self.handle_gradle_task(
                        project_id,
                        "testDebugUnitTest",
                        BuildTarget::DebugApk,
                        None,
                    )
                    .await;
                }
                AppCommand::CancelBuild => {
                    if let Some(token) = self.active_build_cancel.take() {
                        token.cancel();
                        self.log(
                            "build",
                            OutputSeverity::Warn,
                            "Cancelling active Gradle task...",
                        )
                        .await;
                    }
                }
                AppCommand::StartLogcat { serial } => self.handle_start_logcat(serial).await,
                AppCommand::StopLogcat => self.handle_stop_logcat().await,
                AppCommand::SetLogcatPaused(paused) => {
                    self.logcat_paused = paused;
                    self.emit(AppEvent::LogcatStateChanged {
                        streaming_serial: if self.active_logcat_cancel.is_some() {
                            Some("active".to_string())
                        } else {
                            None
                        },
                        paused,
                    })
                    .await;
                }
                AppCommand::ExportLogcat { output_path } => {
                    let text = export_entries(&self.logcat_buffer.snapshot());
                    match tokio::fs::write(&output_path, text).await {
                        Ok(()) => {
                            self.log(
                                "logcat",
                                OutputSeverity::Success,
                                format!("Exported Logcat to {}", output_path.display()),
                            )
                            .await;
                        }
                        Err(err) => {
                            self.log("logcat", OutputSeverity::Error, err.to_string())
                                .await;
                        }
                    }
                }
                AppCommand::LaunchEmulator { avd_name } => {
                    match self
                        .sdk_manager
                        .launch_emulator(&avd_name, self.cancel.clone())
                        .await
                    {
                        Ok(()) => {
                            self.log(
                                "emulator",
                                OutputSeverity::Success,
                                format!("Launched AVD '{avd_name}'."),
                            )
                            .await;
                        }
                        Err(err) => {
                            self.log("emulator", OutputSeverity::Error, err).await;
                        }
                    }
                }
                AppCommand::SetTheme(theme) => {
                    self.settings.theme = theme;
                    if let Some(db) = &self.db
                        && let Err(err) = db.save_settings(&self.settings)
                    {
                        warn!(error = %err, "failed to persist theme setting");
                    }
                    self.emit(AppEvent::SettingsUpdated {
                        settings: self.settings.clone(),
                    })
                    .await;
                }
                AppCommand::StartKotlinLsp { project_root } => {
                    self.handle_start_kotlin_lsp(project_root).await;
                }
                AppCommand::StopKotlinLsp => {
                    self.handle_stop_kotlin_lsp().await;
                }
                AppCommand::RestartKotlinLsp => {
                    let root = self.active_lsp_root.clone();
                    self.handle_stop_kotlin_lsp().await;
                    self.handle_start_kotlin_lsp(root).await;
                }
                AppCommand::LspDidOpen {
                    path,
                    language_id,
                    text,
                } => {
                    if let Some(lsp) = &self.active_lsp
                        && let Err(err) = lsp.did_open(&path, &language_id, &text).await
                    {
                        warn!(error = %err, "LSP didOpen failed");
                    }
                }
                AppCommand::LspDidChange { path, text } => {
                    if let Some(lsp) = &self.active_lsp
                        && let Err(err) = lsp.did_change(&path, &text).await
                    {
                        warn!(error = %err, "LSP didChange failed");
                    }
                }
                AppCommand::LspDidSave { path, text } => {
                    if let Some(lsp) = &self.active_lsp {
                        if let Err(err) = lsp.did_save(&path, &text).await {
                            warn!(error = %err, "LSP didSave failed");
                        }
                        if is_gradle_config_file(&path) {
                            let _ = lsp
                                .notify_watched_files_changed(std::slice::from_ref(&path))
                                .await;
                            self.log(
                                "gradle",
                                OutputSeverity::Info,
                                format!(
                                    "Detected Gradle configuration change in {}; notified Kotlin LSP.",
                                    path.file_name()
                                        .and_then(|n| n.to_str())
                                        .unwrap_or("build file")
                                ),
                            )
                            .await;
                        }
                    }
                }
                AppCommand::LspDidClose { path } => {
                    if let Some(lsp) = &self.active_lsp
                        && let Err(err) = lsp.did_close(&path).await
                    {
                        warn!(error = %err, "LSP didClose failed");
                    }
                }
                AppCommand::LspRequestCompletion {
                    path,
                    line,
                    character,
                } => {
                    self.spawn_lsp_completion(path, line, character);
                }
                AppCommand::LspRequestSignatureHelp {
                    path,
                    line,
                    character,
                } => {
                    self.spawn_lsp_signature_help(path, line, character);
                }
                AppCommand::LspRequestHover {
                    path,
                    line,
                    character,
                } => {
                    self.spawn_lsp_hover(path, line, character);
                }
                AppCommand::LspRequestDefinition {
                    path,
                    line,
                    character,
                } => {
                    self.spawn_lsp_definition(path, line, character);
                }
                AppCommand::LspRequestReferences {
                    path,
                    line,
                    character,
                } => {
                    self.spawn_lsp_references(path, line, character);
                }
                AppCommand::LspOrganizeImports { path } => {
                    self.spawn_lsp_organize_imports(path);
                }
                AppCommand::LspRequestSemanticTokens { path } => {
                    self.spawn_lsp_semantic_tokens(path);
                }
                AppCommand::LspCancelPending { path } => {
                    if let Some(lsp) = &self.active_lsp {
                        lsp.cancel_pending(path.as_deref()).await;
                    }
                }
                AppCommand::SyncGradleProject { project_id } => {
                    self.handle_sync_gradle_project(project_id).await;
                }
                AppCommand::ClearOutput => {
                    self.log("core", OutputSeverity::Info, "Output log cleared.")
                        .await;
                }
                AppCommand::StartScrcpy { serial } => self.handle_start_scrcpy(serial).await,
                AppCommand::StopScrcpy { serial } => self.handle_stop_scrcpy(serial).await,
                AppCommand::StopAllScrcpy => {
                    self.streamer.stop_all().await;
                    let scrcpy_version = self.streamer.probe_version(self.cancel.clone()).await;
                    self.emit(AppEvent::StreamingSessionsUpdated {
                        sessions: Vec::new(),
                        scrcpy_version,
                    })
                    .await;
                    self.log(
                        "scrcpy",
                        OutputSeverity::Info,
                        "Stopped all scrcpy sessions.",
                    )
                    .await;
                }
                AppCommand::ListAiProviders => {
                    self.emit_ai_providers().await;
                }
                AppCommand::SelectAiProvider(kind) => {
                    self.active_ai_provider = kind;
                    if let Some(found) = self
                        .list_saved_ai_providers()
                        .into_iter()
                        .find(|p| p.kind == kind)
                    {
                        self.active_ai_provider_id = Some(found.id);
                    }
                    self.log(
                        "ai",
                        OutputSeverity::Info,
                        format!("Selected AI provider: {}", kind.label()),
                    )
                    .await;
                }
                AppCommand::SelectAiProviderById(id) => {
                    if let Some(cfg) = self.get_saved_ai_provider(id) {
                        self.active_ai_provider_id = Some(cfg.id);
                        self.active_ai_provider = cfg.kind;
                        self.log(
                            "ai",
                            OutputSeverity::Info,
                            format!("Active AI provider: {} ({})", cfg.name, cfg.default_model),
                        )
                        .await;
                    }
                }
                AppCommand::SaveAiProvider { config, api_key } => {
                    self.handle_save_ai_provider(config, api_key).await;
                }
                AppCommand::DeleteAiProviderCredential { id } => {
                    self.handle_delete_ai_credential(id).await;
                }
                AppCommand::DeleteAiProvider { id } => {
                    self.handle_delete_ai_provider(id).await;
                }
                AppCommand::SetDefaultAiProvider { id } => {
                    self.settings.default_ai_provider_id = Some(id);
                    self.active_ai_provider_id = Some(id);
                    if let Some(cfg) = self.get_saved_ai_provider(id) {
                        self.active_ai_provider = cfg.kind;
                    }
                    if let Some(db) = &self.db
                        && let Err(err) = db.save_settings(&self.settings)
                    {
                        warn!(error = %err, "failed to persist default AI provider");
                    }
                    self.emit(AppEvent::SettingsUpdated {
                        settings: self.settings.clone(),
                    })
                    .await;
                    self.emit_ai_providers().await;
                }
                AppCommand::TestAiProvider { id } => {
                    self.handle_test_ai_provider(id).await;
                }
                AppCommand::BrowseAiModels {
                    provider,
                    transient_api_key,
                } => {
                    self.handle_browse_ai_models(provider, transient_api_key)
                        .await;
                }
                AppCommand::UpdateAiProviderModel { id, model } => {
                    self.handle_update_ai_provider_model(id, model).await;
                }
                AppCommand::RefreshOllamaModels { base_url } => {
                    self.handle_refresh_ollama_models(base_url).await;
                }
                AppCommand::SendAiPrompt {
                    prompt,
                    context,
                    user_consented,
                } => {
                    self.handle_ai_request(prompt, context, user_consented)
                        .await;
                }
                AppCommand::ExplainBuildErrors {
                    diagnostics_text,
                    user_consented,
                } => {
                    let prompt = build_error_explanation_prompt(&diagnostics_text);
                    self.handle_ai_request(prompt, diagnostics_text, user_consented)
                        .await;
                }
                AppCommand::AnalyzeLogcatCrash {
                    logcat_excerpt,
                    user_consented,
                } => {
                    let prompt = build_crash_analysis_prompt(&logcat_excerpt);
                    self.handle_ai_request(prompt, logcat_excerpt, user_consented)
                        .await;
                }
                AppCommand::SaveSettings(new_settings) => {
                    self.handle_save_settings(new_settings).await;
                }
                AppCommand::StartTerminal { working_dir } => {
                    self.handle_start_terminal(working_dir).await;
                }
                AppCommand::SendTerminalInput { input } => {
                    if let Some(term) = &self.active_terminal
                        && let Err(err) = term.write_input(&input)
                    {
                        self.log("terminal", OutputSeverity::Error, err.to_string())
                            .await;
                    }
                }
                AppCommand::ResizeTerminal { cols, rows } => {
                    if let Some(term) = &self.active_terminal {
                        let _ = term.resize(cols, rows);
                    }
                }
                AppCommand::StopTerminal => {
                    if let Some(term) = self.active_terminal.take() {
                        term.kill();
                    }
                    self.emit(AppEvent::TerminalStateChanged {
                        active: false,
                        shell: None,
                    })
                    .await;
                }
                AppCommand::CancelAiRequest => {
                    if let Some(token) = self.active_ai_cancel.take() {
                        token.cancel();
                        self.emit(AppEvent::AiStateChanged { loading: false }).await;
                        self.log("ai", OutputSeverity::Warn, "AI request cancelled.")
                            .await;
                    }
                }
                AppCommand::Shutdown => {
                    info!("shutting down DroidForge core");
                    if let Some(token) = self.active_build_cancel.take() {
                        token.cancel();
                    }
                    if let Some(token) = self.active_logcat_cancel.take() {
                        token.cancel();
                    }
                    if let Some(token) = self.active_ai_cancel.take() {
                        token.cancel();
                    }
                    if let Some(term) = self.active_terminal.take() {
                        term.kill();
                    }
                    self.streamer.stop_all().await;
                    self.cancel.cancel();
                    break;
                }
            }
        }
    }

    async fn handle_initialize(&mut self) {
        self.log(
            "core",
            OutputSeverity::Info,
            "Probing Android SDK, JDK, Gradle, ADB, emulator, and scrcpy...",
        )
        .await;

        let refresh = self.device_manager.refresh(self.cancel.clone()).await;
        let readiness = self.build_readiness(refresh.adb.clone()).await;
        let projects = self.project_manager.list_recent(50);
        let recent_builds = self
            .db
            .as_ref()
            .and_then(|db| db.list_recent_builds(20).ok())
            .unwrap_or_default();

        if refresh.adb.available {
            self.log(
                "adb",
                OutputSeverity::Success,
                format!(
                    "ADB ready ({}) — {} device(s) discovered{}.",
                    refresh.adb.version.as_deref().unwrap_or("unknown"),
                    refresh.devices.len(),
                    if refresh.adb.is_mock {
                        " [MOCK BACKEND]"
                    } else {
                        ""
                    }
                ),
            )
            .await;
        } else {
            self.log(
                "adb",
                OutputSeverity::Warn,
                refresh
                    .adb
                    .error
                    .clone()
                    .unwrap_or_else(|| "ADB executable not found.".to_string()),
            )
            .await;
        }

        self.ensure_default_ai_provider();
        self.emit(AppEvent::Initialized {
            readiness: Box::new(readiness),
            devices: refresh.devices,
            projects,
            recent_builds,
            settings: self.settings.clone(),
        })
        .await;
        self.emit_ai_providers().await;
    }

    async fn handle_refresh_sdk(&mut self) {
        let adb_status = self
            .device_manager
            .adb_client()
            .probe(self.cancel.clone())
            .await;
        let readiness = self.build_readiness(adb_status).await;
        self.log(
            "sdk",
            OutputSeverity::Info,
            format!(
                "SDK validation complete: {} issue(s), {} AVD(s).",
                readiness.sdk.issues.len(),
                readiness.avds.len()
            ),
        )
        .await;
        self.emit(AppEvent::ReadinessUpdated { readiness }).await;
    }

    async fn handle_refresh_devices(&mut self) {
        let refresh = self.device_manager.refresh(self.cancel.clone()).await;
        self.log(
            "adb",
            if refresh.adb.available {
                OutputSeverity::Info
            } else {
                OutputSeverity::Warn
            },
            format!(
                "Device refresh complete: {} device(s){}.",
                refresh.devices.len(),
                if refresh.adb.is_mock { " [MOCK]" } else { "" }
            ),
        )
        .await;

        let readiness = self.build_readiness(refresh.adb.clone()).await;
        self.emit(AppEvent::ReadinessUpdated { readiness }).await;
        self.emit(AppEvent::DevicesUpdated {
            adb: refresh.adb,
            devices: refresh.devices,
        })
        .await;
    }

    async fn handle_restart_adb_server(&mut self) {
        let adb = self.device_manager.adb_client();
        self.log("adb", OutputSeverity::Info, "Restarting ADB server...")
            .await;
        let _ = adb.kill_server(self.cancel.clone()).await;
        match adb.start_server(self.cancel.clone()).await {
            Ok(msg) => {
                self.log(
                    "adb",
                    OutputSeverity::Success,
                    format!("ADB restarted: {msg}"),
                )
                .await;
            }
            Err(err) => {
                self.log("adb", OutputSeverity::Error, err.to_string())
                    .await;
            }
        }
        self.handle_refresh_devices().await;
    }

    async fn handle_connect_tcp(&mut self, address: String) {
        match self
            .device_manager
            .adb_client()
            .connect_tcp(&address, self.cancel.clone())
            .await
        {
            Ok(msg) => {
                self.log("adb", OutputSeverity::Success, msg).await;
                self.handle_refresh_devices().await;
            }
            Err(err) => {
                self.log("adb", OutputSeverity::Error, err.to_string())
                    .await;
            }
        }
    }

    async fn handle_disconnect_tcp(&mut self, target: String) {
        match self
            .device_manager
            .adb_client()
            .disconnect_tcp(&target, self.cancel.clone())
            .await
        {
            Ok(msg) => {
                self.log("adb", OutputSeverity::Info, msg).await;
                self.handle_refresh_devices().await;
            }
            Err(err) => {
                self.log("adb", OutputSeverity::Error, err.to_string())
                    .await;
            }
        }
    }

    async fn handle_screenshot(&mut self, serial: String, output_path: PathBuf) {
        match self
            .device_manager
            .adb_client()
            .capture_screenshot(&serial, &output_path, self.cancel.clone())
            .await
        {
            Ok(()) => {
                self.log(
                    "adb",
                    OutputSeverity::Success,
                    format!("Screenshot saved to {}", output_path.display()),
                )
                .await;
            }
            Err(err) => {
                self.log("adb", OutputSeverity::Error, err.to_string())
                    .await;
            }
        }
    }

    async fn handle_install_apk(&mut self, serial: String, apk_path: PathBuf) {
        self.log(
            "deploy",
            OutputSeverity::Info,
            format!("Installing {} on {}...", apk_path.display(), serial),
        )
        .await;
        match self
            .device_manager
            .adb_client()
            .install_apk(&serial, &apk_path, true, self.cancel.clone())
            .await
        {
            Ok(msg) => {
                self.log("deploy", OutputSeverity::Success, msg).await;
            }
            Err(err) => {
                self.log("deploy", OutputSeverity::Error, err.to_string())
                    .await;
            }
        }
    }

    async fn handle_uninstall_package(&mut self, serial: String, package_name: String) {
        match self
            .device_manager
            .adb_client()
            .uninstall_package(&serial, &package_name, self.cancel.clone())
            .await
        {
            Ok(msg) => {
                self.log("deploy", OutputSeverity::Info, msg).await;
            }
            Err(err) => {
                self.log("deploy", OutputSeverity::Error, err.to_string())
                    .await;
            }
        }
    }

    async fn handle_launch_app(&mut self, serial: String, package_name: String) {
        match self
            .device_manager
            .adb_client()
            .launch_app(&serial, &package_name, self.cancel.clone())
            .await
        {
            Ok(msg) => {
                self.log(
                    "deploy",
                    OutputSeverity::Success,
                    format!("Launched {package_name} on {serial}: {msg}"),
                )
                .await;
            }
            Err(err) => {
                self.log("deploy", OutputSeverity::Error, err.to_string())
                    .await;
            }
        }
    }

    async fn handle_set_mock_mode(&mut self, enabled: bool) {
        self.settings.use_mock_adb_when_unavailable = enabled;
        if let Some(db) = &self.db {
            let _ = db.save_settings(&self.settings);
        }
        self.rebuild_device_manager(enabled);
        self.log(
            "adb",
            OutputSeverity::Info,
            if enabled {
                "Switched to explicit Mock ADB backend (no hardware data)."
            } else {
                "Switched to live CLI ADB backend."
            },
        )
        .await;
        self.emit(AppEvent::SettingsUpdated {
            settings: self.settings.clone(),
        })
        .await;
        self.handle_refresh_devices().await;
    }

    async fn handle_register_project(&mut self, path: PathBuf) {
        match self.project_manager.register_project(&path) {
            Ok(project) => {
                self.log(
                    "projects",
                    OutputSeverity::Success,
                    format!(
                        "Registered '{}' ({}) at {}",
                        project.name,
                        project.language.label(),
                        project.root_path.display()
                    ),
                )
                .await;
                let projects = self.project_manager.list_recent(50);
                self.emit(AppEvent::ProjectsUpdated { projects }).await;
            }
            Err(err) => {
                self.log("projects", OutputSeverity::Error, err.to_string())
                    .await;
                self.emit(AppEvent::Error {
                    context: "Register project".to_string(),
                    message: err.to_string(),
                })
                .await;
            }
        }
    }

    async fn handle_create_project(&mut self, req: droidforge_domain::NewProjectRequest) {
        match self.project_manager.create_and_register(&req) {
            Ok(project) => {
                self.log(
                    "projects",
                    OutputSeverity::Success,
                    format!(
                        "Created Android project '{}' at {}. Run `gradle wrapper` to generate gradlew.",
                        project.name,
                        project.root_path.display()
                    ),
                )
                .await;
                let projects = self.project_manager.list_recent(50);
                self.emit(AppEvent::ProjectsUpdated { projects }).await;
            }
            Err(err) => {
                self.log("projects", OutputSeverity::Error, err.to_string())
                    .await;
            }
        }
    }

    async fn handle_refresh_project(&mut self, id: Uuid) {
        if let Some(existing) = self.project_manager.get_by_id(id) {
            self.handle_register_project(existing.root_path).await;
        }
    }

    async fn handle_remove_project(&mut self, id: Uuid) {
        match self.project_manager.remove_project(id) {
            Ok(()) => {
                let projects = self.project_manager.list_recent(50);
                self.emit(AppEvent::ProjectsUpdated { projects }).await;
            }
            Err(err) => {
                self.log("projects", OutputSeverity::Error, err.to_string())
                    .await;
            }
        }
    }

    async fn handle_gradle_task(
        &mut self,
        project_id: Uuid,
        task: &str,
        target: BuildTarget,
        deploy_serial: Option<String>,
    ) {
        let Some(project) = self.project_manager.get_by_id(project_id) else {
            self.log(
                "build",
                OutputSeverity::Error,
                "Selected project not found.",
            )
            .await;
            return;
        };

        let cancel = CancellationToken::new();
        self.active_build_cancel = Some(cancel.clone());
        let evt_tx = self.evt_tx.clone();
        let build_engine = Arc::clone(&self.build_engine);
        let adb = self.device_manager.adb_client();
        let db = self.db.clone();
        let task_name = task.to_string();

        self.log(
            "build",
            OutputSeverity::Info,
            format!(
                "Running Gradle task '{task_name}' for '{}'...",
                project.name
            ),
        )
        .await;
        self.emit(AppEvent::BuildStateChanged {
            is_building: true,
            active_record: None,
        })
        .await;

        let (stream_tx, mut stream_rx) = mpsc::channel::<ProcessStreamLine>(256);
        let stream_evt_tx = evt_tx.clone();
        let stream_forward = tokio::spawn(async move {
            while let Some(line) = stream_rx.recv().await {
                if let Some(diag) = parse_gradle_diagnostic(&line.line) {
                    let _ = stream_evt_tx
                        .send(AppEvent::BuildDiagnosticAdded { diagnostic: diag })
                        .await;
                }
                let severity = match line.kind {
                    StreamKind::Stdout => OutputSeverity::Info,
                    StreamKind::Stderr => OutputSeverity::Warn,
                };
                let _ = stream_evt_tx
                    .send(AppEvent::OutputAppended {
                        line: OutputLogLine {
                            timestamp: Utc::now(),
                            source: "gradle".to_string(),
                            severity,
                            message: line.line,
                        },
                    })
                    .await;
            }
        });

        let result = build_engine
            .run_task(&project, &task_name, target, stream_tx, cancel)
            .await;
        let _ = stream_forward.await;
        self.active_build_cancel = None;

        match result {
            Ok(record) => {
                if let Some(db_ref) = &db
                    && let Err(err) = db_ref.upsert_build_record(&record)
                {
                    warn!(error = %err, "failed to persist build record");
                }
                let sev = match record.status {
                    BuildStatus::Succeeded => OutputSeverity::Success,
                    BuildStatus::Cancelled => OutputSeverity::Warn,
                    _ => OutputSeverity::Error,
                };
                self.log(
                    "build",
                    sev,
                    format!(
                        "Task '{task_name}' {}: {}",
                        record.status.label(),
                        record
                            .artifact_path
                            .as_ref()
                            .map(|p| p.display().to_string())
                            .or_else(|| record.error_summary.clone())
                            .unwrap_or_default()
                    ),
                )
                .await;

                if record.status == BuildStatus::Succeeded
                    && let Some(serial) = deploy_serial
                    && let Some(apk) = &record.artifact_path
                {
                    match adb
                        .install_apk(&serial, apk, true, self.cancel.clone())
                        .await
                    {
                        Ok(msg) => {
                            self.log("deploy", OutputSeverity::Success, msg).await;
                            if let Some(pkg) = &project.application_id {
                                let _ = adb.launch_app(&serial, pkg, self.cancel.clone()).await;
                                self.log(
                                    "deploy",
                                    OutputSeverity::Success,
                                    format!("Launched {pkg} on {serial}"),
                                )
                                .await;
                            }
                        }
                        Err(err) => {
                            self.log("deploy", OutputSeverity::Error, err.to_string())
                                .await;
                        }
                    }
                }

                let recent_builds = db
                    .as_ref()
                    .and_then(|d| d.list_recent_builds(20).ok())
                    .unwrap_or_default();
                self.emit(AppEvent::BuildStateChanged {
                    is_building: false,
                    active_record: Some(record),
                })
                .await;
                self.emit(AppEvent::BuildHistoryUpdated { recent_builds })
                    .await;
            }
            Err(err) => {
                self.log("build", OutputSeverity::Error, err.to_string())
                    .await;
                self.emit(AppEvent::BuildStateChanged {
                    is_building: false,
                    active_record: None,
                })
                .await;
            }
        }
    }

    async fn handle_start_logcat(&mut self, serial: String) {
        self.handle_stop_logcat().await;
        let cancel = CancellationToken::new();
        self.active_logcat_cancel = Some(cancel.clone());
        self.logcat_paused = false;

        let adb = self.device_manager.adb_client();
        let evt_tx = self.evt_tx.clone();
        let (tx, mut rx) = mpsc::channel::<ProcessStreamLine>(512);
        let serial_clone = serial.clone();

        tokio::spawn(async move {
            let _ = adb.stream_logcat(&serial_clone, tx, cancel).await;
        });

        let evt_tx_reader = evt_tx.clone();
        tokio::spawn(async move {
            let mut batch = Vec::with_capacity(32);
            while let Some(line) = rx.recv().await {
                if let Some(entry) = parse_threadtime_line(&line.line) {
                    batch.push(entry);
                    if batch.len() >= 16 {
                        let _ = evt_tx_reader
                            .send(AppEvent::LogcatBatch {
                                entries: std::mem::take(&mut batch),
                            })
                            .await;
                    }
                }
            }
            if !batch.is_empty() {
                let _ = evt_tx_reader
                    .send(AppEvent::LogcatBatch { entries: batch })
                    .await;
            }
        });

        self.emit(AppEvent::LogcatStateChanged {
            streaming_serial: Some(serial.clone()),
            paused: false,
        })
        .await;
        self.log(
            "logcat",
            OutputSeverity::Info,
            format!("Started Logcat stream for {serial}."),
        )
        .await;
    }

    async fn handle_stop_logcat(&mut self) {
        if let Some(token) = self.active_logcat_cancel.take() {
            token.cancel();
            self.emit(AppEvent::LogcatStateChanged {
                streaming_serial: None,
                paused: false,
            })
            .await;
            self.log("logcat", OutputSeverity::Info, "Stopped Logcat stream.")
                .await;
        }
    }

    async fn handle_start_scrcpy(&mut self, serial: String) {
        match self.streamer.start_session(&serial).await {
            Ok(session) => {
                self.log(
                    "scrcpy",
                    OutputSeverity::Success,
                    format!(
                        "Started scrcpy window for {serial} (v{}).",
                        session.scrcpy_version.as_deref().unwrap_or("unknown")
                    ),
                )
                .await;
                let sessions = self.streamer.active_sessions();
                self.emit(AppEvent::StreamingSessionsUpdated {
                    sessions,
                    scrcpy_version: session.scrcpy_version,
                })
                .await;
            }
            Err(err) => {
                self.log("scrcpy", OutputSeverity::Error, err.to_string())
                    .await;
                self.emit(AppEvent::Error {
                    context: "Live Studio (scrcpy)".to_string(),
                    message: err.to_string(),
                })
                .await;
            }
        }
    }

    async fn handle_stop_scrcpy(&mut self, serial: String) {
        match self.streamer.stop_session(&serial).await {
            Ok(()) => {
                self.log(
                    "scrcpy",
                    OutputSeverity::Info,
                    format!("Stopped scrcpy session for {serial}."),
                )
                .await;
            }
            Err(err) => {
                self.log("scrcpy", OutputSeverity::Warn, err.to_string())
                    .await;
            }
        }
        let scrcpy_version = self.streamer.probe_version(self.cancel.clone()).await;
        self.emit(AppEvent::StreamingSessionsUpdated {
            sessions: self.streamer.active_sessions(),
            scrcpy_version,
        })
        .await;
    }

    fn list_saved_ai_providers(&self) -> Vec<AiProviderConfig> {
        self.db
            .as_ref()
            .and_then(|d| d.list_ai_providers().ok())
            .unwrap_or_default()
    }

    fn get_saved_ai_provider(&self, id: Uuid) -> Option<AiProviderConfig> {
        self.db
            .as_ref()
            .and_then(|d| d.get_ai_provider(id).ok())
            .flatten()
    }

    fn ensure_default_ai_provider(&mut self) {
        let existing = self.list_saved_ai_providers();
        if !existing.is_empty() {
            if self.active_ai_provider_id.is_none() {
                let first = &existing[0];
                self.active_ai_provider_id = Some(first.id);
                self.active_ai_provider = first.kind;
            }
            return;
        }
        let ollama = AiProviderConfig {
            id: Uuid::new_v4(),
            name: "Local Ollama".to_string(),
            kind: AiProviderKind::Ollama,
            base_url: Some(AiProviderKind::Ollama.default_base_url().to_string()),
            default_model: AiProviderKind::Ollama.default_model().to_string(),
            secret_ref: AiProviderKind::Ollama.default_secret_ref().to_string(),
            enabled: true,
        };
        if let Some(db) = &self.db {
            let _ = db.save_ai_provider_metadata(&ollama);
            self.settings.default_ai_provider_id = Some(ollama.id);
            let _ = db.save_settings(&self.settings);
        }
        self.active_ai_provider_id = Some(ollama.id);
        self.active_ai_provider = AiProviderKind::Ollama;
    }

    async fn emit_ai_providers(&self) {
        let configs = self.list_saved_ai_providers();
        let providers = configs
            .into_iter()
            .map(|config| {
                let has_api_key = if config.kind.requires_api_key() {
                    self.secrets
                        .get_secret(&config.secret_ref)
                        .ok()
                        .flatten()
                        .is_some_and(|s| !s.trim().is_empty())
                } else {
                    false
                };
                AiProviderStatus {
                    config,
                    has_api_key,
                    last_test_ok: None,
                    last_test_message: None,
                }
            })
            .collect();
        self.emit(AppEvent::AiProvidersUpdated {
            providers,
            default_provider_id: self.settings.default_ai_provider_id,
        })
        .await;
    }

    async fn handle_save_ai_provider(
        &mut self,
        mut config: AiProviderConfig,
        api_key: Option<String>,
    ) {
        if config.secret_ref.trim().is_empty() {
            config.secret_ref = format!("droidforge_ai_{}", config.id);
        }
        if config.name.trim().is_empty() {
            config.name = config.kind.label().to_string();
        }
        if config.default_model.trim().is_empty() {
            config.default_model = config.kind.default_model().to_string();
        }

        if let Some(key) = api_key
            && !key.trim().is_empty()
            && let Err(err) = self.secrets.set_secret(&config.secret_ref, key.trim())
        {
            self.log(
                "ai",
                OutputSeverity::Error,
                format!("OS keyring error while saving API key: {err}"),
            )
            .await;
            self.emit(AppEvent::Error {
                context: "OS Keyring".to_string(),
                message: format!("Could not save API key securely: {err}"),
            })
            .await;
            return;
        }

        if let Some(db) = &self.db {
            if let Err(err) = db.save_ai_provider_metadata(&config) {
                self.log("ai", OutputSeverity::Error, err.to_string()).await;
                return;
            }
            if self.settings.default_ai_provider_id.is_none() {
                self.settings.default_ai_provider_id = Some(config.id);
                let _ = db.save_settings(&self.settings);
            }
        }
        self.active_ai_provider_id = Some(config.id);
        self.active_ai_provider = config.kind;
        self.log(
            "ai",
            OutputSeverity::Success,
            format!(
                "Saved AI provider '{}' ({}).",
                config.name, config.default_model
            ),
        )
        .await;
        self.emit_ai_providers().await;
    }

    async fn handle_delete_ai_credential(&mut self, id: Uuid) {
        if let Some(cfg) = self.get_saved_ai_provider(id) {
            match self.secrets.delete_secret(&cfg.secret_ref) {
                Ok(()) => {
                    self.log(
                        "ai",
                        OutputSeverity::Info,
                        format!("Removed API key for '{}' from OS keyring.", cfg.name),
                    )
                    .await;
                }
                Err(err) => {
                    self.log(
                        "ai",
                        OutputSeverity::Error,
                        format!("Failed to delete keyring entry: {err}"),
                    )
                    .await;
                }
            }
        }
        self.emit_ai_providers().await;
    }

    async fn handle_delete_ai_provider(&mut self, id: Uuid) {
        if let Some(cfg) = self.get_saved_ai_provider(id) {
            let _ = self.secrets.delete_secret(&cfg.secret_ref);
            if let Some(db) = &self.db {
                let _ = db.delete_ai_provider(id);
            }
            if self.settings.default_ai_provider_id == Some(id) {
                self.settings.default_ai_provider_id =
                    self.list_saved_ai_providers().first().map(|p| p.id);
                if let Some(db) = &self.db {
                    let _ = db.save_settings(&self.settings);
                }
            }
            if self.active_ai_provider_id == Some(id) {
                self.active_ai_provider_id = self.settings.default_ai_provider_id;
            }
            self.log(
                "ai",
                OutputSeverity::Info,
                format!("Deleted AI provider '{}'.", cfg.name),
            )
            .await;
        }
        self.emit_ai_providers().await;
    }

    async fn handle_test_ai_provider(&mut self, id: Uuid) {
        let Some(client) = self.ai_client.as_ref().map(Arc::clone) else {
            self.emit(AppEvent::AiProviderTestResult {
                id,
                ok: false,
                message: "AI HTTP client unavailable.".to_string(),
            })
            .await;
            return;
        };
        let Some(cfg) = self.get_saved_ai_provider(id) else {
            self.emit(AppEvent::AiProviderTestResult {
                id,
                ok: false,
                message: "Provider not saved yet. Click Save first.".to_string(),
            })
            .await;
            return;
        };
        let timeout = Duration::from_secs(self.settings.ai_request_timeout_secs.max(5));
        let evt_tx = self.evt_tx.clone();
        tokio::spawn(async move {
            match client.test_connection(&cfg, timeout).await {
                Ok(msg) => {
                    let _ = evt_tx
                        .send(AppEvent::AiProviderTestResult {
                            id,
                            ok: true,
                            message: msg.clone(),
                        })
                        .await;
                    let _ = evt_tx
                        .send(AppEvent::OutputAppended {
                            line: OutputLogLine {
                                timestamp: Utc::now(),
                                source: "ai".to_string(),
                                severity: OutputSeverity::Success,
                                message: msg,
                            },
                        })
                        .await;
                }
                Err(err) => {
                    let msg = err.to_string();
                    let _ = evt_tx
                        .send(AppEvent::AiProviderTestResult {
                            id,
                            ok: false,
                            message: msg.clone(),
                        })
                        .await;
                    let _ = evt_tx
                        .send(AppEvent::OutputAppended {
                            line: OutputLogLine {
                                timestamp: Utc::now(),
                                source: "ai".to_string(),
                                severity: OutputSeverity::Error,
                                message: msg,
                            },
                        })
                        .await;
                }
            }
        });
    }

    async fn handle_browse_ai_models(
        &mut self,
        provider: AiProviderConfig,
        transient_api_key: Option<String>,
    ) {
        let Some(client) = self.ai_client.as_ref().map(Arc::clone) else {
            self.emit(AppEvent::AiModelsListed {
                provider_id: provider.id,
                kind: provider.kind,
                base_url: provider
                    .base_url
                    .unwrap_or_else(|| provider.kind.default_base_url().to_string()),
                models: Vec::new(),
                error: Some("AI HTTP client unavailable.".to_string()),
            })
            .await;
            return;
        };
        let timeout = Duration::from_secs(self.settings.ai_request_timeout_secs.clamp(5, 30));
        let evt_tx = self.evt_tx.clone();
        let base_url = provider
            .base_url
            .clone()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| provider.kind.default_base_url().to_string());
        tokio::spawn(async move {
            match client
                .list_models(&provider, transient_api_key.as_deref(), timeout)
                .await
            {
                Ok(models) => {
                    let count = models.len();
                    let _ = evt_tx
                        .send(AppEvent::AiModelsListed {
                            provider_id: provider.id,
                            kind: provider.kind,
                            base_url: base_url.clone(),
                            models,
                            error: None,
                        })
                        .await;
                    let _ = evt_tx
                        .send(AppEvent::OutputAppended {
                            line: OutputLogLine {
                                timestamp: Utc::now(),
                                source: "ai".to_string(),
                                severity: OutputSeverity::Info,
                                message: format!(
                                    "Loaded {count} model(s) from {} ({base_url}).",
                                    provider.name
                                ),
                            },
                        })
                        .await;
                }
                Err(err) => {
                    let _ = evt_tx
                        .send(AppEvent::AiModelsListed {
                            provider_id: provider.id,
                            kind: provider.kind,
                            base_url,
                            models: Vec::new(),
                            error: Some(err.to_string()),
                        })
                        .await;
                }
            }
        });
    }

    async fn handle_update_ai_provider_model(&mut self, id: Uuid, model: String) {
        let trimmed = model.trim();
        if trimmed.is_empty() {
            return;
        }
        let Some(mut cfg) = self.get_saved_ai_provider(id) else {
            return;
        };
        cfg.default_model = trimmed.to_string();
        if let Some(db) = &self.db
            && let Err(err) = db.save_ai_provider_metadata(&cfg)
        {
            self.log("ai", OutputSeverity::Error, err.to_string()).await;
            return;
        }
        self.log(
            "ai",
            OutputSeverity::Success,
            format!("Selected model '{}' for '{}'.", cfg.default_model, cfg.name),
        )
        .await;
        self.emit_ai_providers().await;
    }

    async fn handle_refresh_ollama_models(&mut self, base_url: String) {
        let Some(client) = self.ai_client.as_ref().map(Arc::clone) else {
            return;
        };
        let timeout = Duration::from_secs(self.settings.ai_request_timeout_secs.clamp(5, 30));
        let evt_tx = self.evt_tx.clone();
        tokio::spawn(async move {
            match client.list_ollama_models(&base_url, timeout).await {
                Ok(models) => {
                    let _ = evt_tx
                        .send(AppEvent::OllamaModelsUpdated {
                            base_url,
                            models,
                            error: None,
                        })
                        .await;
                }
                Err(err) => {
                    let _ = evt_tx
                        .send(AppEvent::OllamaModelsUpdated {
                            base_url,
                            models: Vec::new(),
                            error: Some(err.to_string()),
                        })
                        .await;
                }
            }
        });
    }

    async fn handle_save_settings(&mut self, new_settings: AppSettings) {
        let adb_changed = new_settings.adb_path_override != self.settings.adb_path_override
            || new_settings.use_mock_adb_when_unavailable
                != self.settings.use_mock_adb_when_unavailable;
        let sdk_changed = new_settings.sdk_root_override != self.settings.sdk_root_override;
        let scrcpy_changed =
            new_settings.scrcpy_path_override != self.settings.scrcpy_path_override;
        let logcat_cap_changed =
            new_settings.logcat_buffer_capacity != self.settings.logcat_buffer_capacity;

        self.settings = new_settings.clone();
        if let Some(db) = &self.db
            && let Err(err) = db.save_settings(&self.settings)
        {
            self.log(
                "settings",
                OutputSeverity::Error,
                format!("Failed to persist settings: {err}"),
            )
            .await;
        }
        if adb_changed {
            self.rebuild_device_manager(self.settings.use_mock_adb_when_unavailable);
        }
        if sdk_changed {
            self.sdk_manager = SdkManager::with_runner(
                self.settings.sdk_root_override.clone(),
                Arc::clone(&self.process_runner),
            );
        }
        if scrcpy_changed {
            self.streamer = Arc::new(ScrcpyManager::new(
                self.settings.scrcpy_path_override.clone(),
                Arc::clone(&self.process_runner),
            ));
        }
        if logcat_cap_changed {
            self.logcat_buffer =
                BoundedLogBuffer::new(self.settings.logcat_buffer_capacity.max(500));
        }
        self.emit(AppEvent::SettingsUpdated {
            settings: self.settings.clone(),
        })
        .await;
        if adb_changed || sdk_changed || scrcpy_changed {
            self.handle_refresh_sdk().await;
        }
    }

    async fn handle_ai_request(&mut self, prompt: String, context: String, user_consented: bool) {
        let Some(client) = self.ai_client.as_ref().map(Arc::clone) else {
            self.log("ai", OutputSeverity::Error, "AI HTTP client unavailable.")
                .await;
            return;
        };

        let saved = self.list_saved_ai_providers();
        let provider = self
            .active_ai_provider_id
            .and_then(|id| saved.iter().find(|p| p.id == id).cloned())
            .or_else(|| {
                self.settings
                    .default_ai_provider_id
                    .and_then(|id| saved.iter().find(|p| p.id == id).cloned())
            })
            .or_else(|| {
                saved
                    .into_iter()
                    .find(|p| p.kind == self.active_ai_provider)
            })
            .unwrap_or_else(|| {
                let kind = self.active_ai_provider;
                AiProviderConfig {
                    id: Uuid::new_v4(),
                    name: kind.label().to_string(),
                    kind,
                    base_url: Some(kind.default_base_url().to_string()),
                    default_model: kind.default_model().to_string(),
                    secret_ref: kind.default_secret_ref().to_string(),
                    enabled: true,
                }
            });

        let timeout = Duration::from_secs(self.settings.ai_request_timeout_secs.max(5));
        let cancel = CancellationToken::new();
        self.active_ai_cancel = Some(cancel.clone());
        let evt_tx = self.evt_tx.clone();
        self.emit(AppEvent::AiStateChanged { loading: true }).await;

        tokio::spawn(async move {
            let req = AiRequest {
                prompt,
                context,
                user_consented,
            };
            tokio::select! {
                _ = cancel.cancelled() => {}
                result = client.explain_with_timeout(&provider, req, timeout) => {
                    match result {
                        Ok(answer) => {
                            let _ = evt_tx.send(AppEvent::AiResponseReceived {
                                provider_name: provider.name,
                                model: provider.default_model,
                                response: answer,
                            }).await;
                        }
                        Err(err) => {
                            let _ = evt_tx.send(AppEvent::Error {
                                context: "AI Assistant".to_string(),
                                message: err.to_string(),
                            }).await;
                        }
                    }
                    let _ = evt_tx.send(AppEvent::AiStateChanged { loading: false }).await;
                }
            }
        });
    }

    async fn handle_start_terminal(&mut self, working_dir: Option<PathBuf>) {
        if let Some(old) = self.active_terminal.take() {
            old.kill();
        }
        let (tx, mut rx) = mpsc::channel::<String>(256);
        match PtyTerminalSession::spawn(working_dir.as_deref(), 100, 24, tx) {
            Ok(session) => {
                let shell = session.shell_name().to_string();
                self.active_terminal = Some(session);
                let evt_tx = self.evt_tx.clone();
                tokio::spawn(async move {
                    while let Some(chunk) = rx.recv().await {
                        if evt_tx
                            .send(AppEvent::TerminalOutput { chunk })
                            .await
                            .is_err()
                        {
                            break;
                        }
                    }
                    let _ = evt_tx
                        .send(AppEvent::TerminalStateChanged {
                            active: false,
                            shell: None,
                        })
                        .await;
                });
                self.emit(AppEvent::TerminalStateChanged {
                    active: true,
                    shell: Some(shell.clone()),
                })
                .await;
                self.log(
                    "terminal",
                    OutputSeverity::Success,
                    format!("Started PTY shell: {shell}"),
                )
                .await;
            }
            Err(err) => {
                self.log("terminal", OutputSeverity::Error, err.to_string())
                    .await;
            }
        }
    }
    async fn handle_start_kotlin_lsp(&mut self, project_root: Option<PathBuf>) {
        if !self.settings.kotlin_lsp_enabled {
            self.emit(AppEvent::LspStatusChanged {
                status: LspServerStatus::Stopped,
            })
            .await;
            return;
        }

        // Cleanly stop any existing server when switching roots or restarting.
        if self.active_lsp.is_some() {
            self.handle_stop_kotlin_lsp().await;
        }

        let Some(executable) =
            discover_kotlin_lsp_executable(self.settings.kotlin_lsp_path_override.as_deref())
        else {
            let msg = "Kotlin LSP executable not found. Install JetBrains kotlin-lsp (https://github.com/Kotlin/kotlin-lsp) or set its path in Settings → Editor. Falling back to lightweight syntax highlighting.".to_string();
            self.log("lsp", OutputSeverity::Warn, &msg).await;
            self.emit(AppEvent::LspStatusChanged {
                status: LspServerStatus::Error { message: msg },
            })
            .await;
            return;
        };

        self.emit(AppEvent::LspStatusChanged {
            status: LspServerStatus::Starting,
        })
        .await;
        self.log(
            "lsp",
            OutputSeverity::Info,
            format!("Starting Kotlin LSP ({})...", executable.display()),
        )
        .await;

        let (notify_tx, mut notify_rx) = mpsc::channel::<LspNotification>(128);
        let evt_tx = self.evt_tx.clone();
        tokio::spawn(async move {
            while let Some(notif) = notify_rx.recv().await {
                match notif {
                    LspNotification::Status(status) => {
                        let _ = evt_tx.send(AppEvent::LspStatusChanged { status }).await;
                    }
                    LspNotification::Diagnostics { path, diagnostics } => {
                        let _ = evt_tx
                            .send(AppEvent::LspDiagnosticsUpdated { path, diagnostics })
                            .await;
                    }
                    LspNotification::LogMessage { level, message } => {
                        let sev = match level.as_str() {
                            "error" => OutputSeverity::Error,
                            "warn" => OutputSeverity::Warn,
                            _ => OutputSeverity::Info,
                        };
                        let _ = evt_tx
                            .send(AppEvent::OutputAppended {
                                line: OutputLogLine {
                                    timestamp: Utc::now(),
                                    source: "kotlin-lsp".to_string(),
                                    severity: sev,
                                    message,
                                },
                            })
                            .await;
                    }
                    LspNotification::ShowMessage { level, message } => {
                        let sev = match level.as_str() {
                            "error" => OutputSeverity::Error,
                            "warn" => OutputSeverity::Warn,
                            _ => OutputSeverity::Info,
                        };
                        let _ = evt_tx
                            .send(AppEvent::OutputAppended {
                                line: OutputLogLine {
                                    timestamp: Utc::now(),
                                    source: "kotlin-lsp".to_string(),
                                    severity: sev,
                                    message,
                                },
                            })
                            .await;
                    }
                    LspNotification::Exited { reason } => {
                        let _ = evt_tx
                            .send(AppEvent::LspStatusChanged {
                                status: LspServerStatus::Error {
                                    message: format!("Kotlin LSP exited ({reason}). Click Restart LSP to recover."),
                                },
                            })
                            .await;
                    }
                }
            }
        });

        let java_home = self.settings.jdk_path_override.as_deref();
        match LspClient::spawn_stdio(&executable, project_root.clone(), java_home, notify_tx).await
        {
            Ok(client) => {
                let status = client.ready_status();
                self.active_lsp = Some(Arc::new(client));
                self.active_lsp_root = project_root;
                self.log(
                    "lsp",
                    OutputSeverity::Success,
                    "Kotlin Language Server ready (Android Gradle Plugin import is experimental).",
                )
                .await;
                self.emit(AppEvent::LspStatusChanged { status }).await;
            }
            Err(err) => {
                let msg = err.to_string();
                self.log("lsp", OutputSeverity::Error, &msg).await;
                self.emit(AppEvent::LspStatusChanged {
                    status: LspServerStatus::Error { message: msg },
                })
                .await;
            }
        }
    }

    async fn handle_stop_kotlin_lsp(&mut self) {
        if let Some(lsp) = self.active_lsp.take() {
            lsp.shutdown().await;
            self.log(
                "lsp",
                OutputSeverity::Info,
                "Stopped Kotlin Language Server.",
            )
            .await;
        }
        self.active_lsp_root = None;
        self.emit(AppEvent::LspStatusChanged {
            status: LspServerStatus::Stopped,
        })
        .await;
    }

    fn spawn_lsp_completion(&self, path: PathBuf, line: u32, character: u32) {
        let Some(lsp) = self.active_lsp.clone() else {
            return;
        };
        let evt_tx = self.evt_tx.clone();
        tokio::spawn(async move {
            match lsp.completion(&path, line, character).await {
                Ok(items) => {
                    let _ = evt_tx
                        .send(AppEvent::LspCompletionReceived { path, items })
                        .await;
                }
                Err(err) => debug!(error = %err, "LSP completion failed"),
            }
        });
    }

    fn spawn_lsp_signature_help(&self, path: PathBuf, line: u32, character: u32) {
        let Some(lsp) = self.active_lsp.clone() else {
            return;
        };
        let evt_tx = self.evt_tx.clone();
        tokio::spawn(async move {
            match lsp.signature_help(&path, line, character).await {
                Ok(signature_help) => {
                    let _ = evt_tx
                        .send(AppEvent::LspSignatureHelpReceived {
                            path,
                            signature_help,
                        })
                        .await;
                }
                Err(err) => debug!(error = %err, "LSP signatureHelp failed"),
            }
        });
    }

    fn spawn_lsp_hover(&self, path: PathBuf, line: u32, character: u32) {
        let Some(lsp) = self.active_lsp.clone() else {
            return;
        };
        let evt_tx = self.evt_tx.clone();
        tokio::spawn(async move {
            match lsp.hover(&path, line, character).await {
                Ok(hover) => {
                    let _ = evt_tx
                        .send(AppEvent::LspHoverReceived { path, hover })
                        .await;
                }
                Err(err) => debug!(error = %err, "LSP hover failed"),
            }
        });
    }

    fn spawn_lsp_definition(&self, path: PathBuf, line: u32, character: u32) {
        let Some(lsp) = self.active_lsp.clone() else {
            return;
        };
        let evt_tx = self.evt_tx.clone();
        tokio::spawn(async move {
            match lsp.definition(&path, line, character).await {
                Ok(locations) => {
                    let _ = evt_tx
                        .send(AppEvent::LspDefinitionReceived { path, locations })
                        .await;
                }
                Err(err) => debug!(error = %err, "LSP definition failed"),
            }
        });
    }

    fn spawn_lsp_references(&self, path: PathBuf, line: u32, character: u32) {
        let Some(lsp) = self.active_lsp.clone() else {
            return;
        };
        let evt_tx = self.evt_tx.clone();
        tokio::spawn(async move {
            match lsp.references(&path, line, character).await {
                Ok(locations) => {
                    let _ = evt_tx
                        .send(AppEvent::LspReferencesReceived { path, locations })
                        .await;
                }
                Err(err) => debug!(error = %err, "LSP references failed"),
            }
        });
    }

    fn spawn_lsp_organize_imports(&self, path: PathBuf) {
        let Some(lsp) = self.active_lsp.clone() else {
            return;
        };
        let evt_tx = self.evt_tx.clone();
        tokio::spawn(async move {
            match lsp.organize_imports(&path).await {
                Ok(edits) => {
                    let _ = evt_tx
                        .send(AppEvent::LspOrganizeImportsResult { path, edits })
                        .await;
                }
                Err(err) => debug!(error = %err, "LSP organizeImports failed"),
            }
        });
    }

    fn spawn_lsp_semantic_tokens(&self, path: PathBuf) {
        let Some(lsp) = self.active_lsp.clone() else {
            return;
        };
        if !lsp.supports_semantic_tokens() {
            return;
        }
        let evt_tx = self.evt_tx.clone();
        tokio::spawn(async move {
            match lsp.semantic_tokens_full(&path).await {
                Ok(tokens) => {
                    let _ = evt_tx
                        .send(AppEvent::LspSemanticTokensReceived { path, tokens })
                        .await;
                }
                Err(err) => debug!(error = %err, "LSP semanticTokens failed"),
            }
        });
    }

    async fn handle_sync_gradle_project(&mut self, project_id: Uuid) {
        let Some(project) = self.project_manager.get_by_id(project_id) else {
            self.emit(AppEvent::Error {
                context: "gradle-sync".to_string(),
                message: "Selected project could not be found.".to_string(),
            })
            .await;
            return;
        };

        if let Some(prev) = self.active_sync_cancel.take() {
            prev.cancel();
        }
        let cancel = CancellationToken::new();
        self.active_sync_cancel = Some(cancel.clone());

        let mut status = GradleSyncStatus {
            phase: GradleSyncPhase::Inspecting,
            project_id: Some(project.id),
            project_name: Some(project.name.clone()),
            message: "Inspecting Gradle project structure...".to_string(),
            ..Default::default()
        };
        self.emit(AppEvent::GradleSyncStatusChanged {
            status: status.clone(),
        })
        .await;

        let inspection = match inspect_gradle_project(&project.root_path) {
            Ok(insp) => insp,
            Err(err) => {
                status.phase = GradleSyncPhase::Failed;
                status.message = "Gradle inspection failed".to_string();
                status.error = Some(err.to_string());
                self.emit(AppEvent::GradleSyncStatusChanged { status })
                    .await;
                return;
            }
        };

        status.agp_version = inspection.agp_version.clone();
        status.kotlin_version = inspection.kotlin_version.clone();
        status.gradle_version = inspection.gradle_version.clone();
        status.modules = inspection.modules.clone();
        status.android_app_modules = inspection.android_app_modules.clone();
        status.uses_version_catalog = inspection.version_catalog_path.is_some();

        if inspection.settings_file.is_none() || inspection.root_build_file.is_none() {
            status.warnings.push(
                "Missing settings.gradle(.kts) or root build.gradle(.kts); project may not be a standard Gradle root."
                    .to_string(),
            );
        }
        if inspection.android_app_modules.is_empty() {
            status.warnings.push(
                "No Android application module (com.android.application) detected in included modules."
                    .to_string(),
            );
        }

        // Notify Kotlin LSP of changed build files (experimental AGP import).
        status.phase = GradleSyncPhase::ImportingLsp;
        status.message = "Triggering Kotlin LSP workspace refresh...".to_string();
        self.emit(AppEvent::GradleSyncStatusChanged {
            status: status.clone(),
        })
        .await;

        if let Some(lsp) = &self.active_lsp {
            let mut watched = Vec::new();
            if let Some(s) = &inspection.settings_file {
                watched.push(s.clone());
            }
            if let Some(b) = &inspection.root_build_file {
                watched.push(b.clone());
            }
            if let Some(c) = &inspection.version_catalog_path {
                watched.push(c.clone());
            }
            if let Some(w) = &inspection.wrapper_properties {
                watched.push(w.clone());
            }
            if !watched.is_empty() {
                let _ = lsp.notify_watched_files_changed(&watched).await;
                status.lsp_import_active = true;
            }
            status.warnings.push(
                "JetBrains Kotlin LSP Android Gradle Plugin import is experimental; verify R-class and variant resolution on complex projects."
                    .to_string(),
            );
        } else {
            status.warnings.push(
                "Kotlin LSP is not running; Gradle metadata was inspected without live IDE symbol import."
                    .to_string(),
            );
        }

        // Validate JDK & Gradle Wrapper before running dependency resolution.
        if !inspection.has_wrapper {
            status.phase = GradleSyncPhase::Failed;
            status.message = "Gradle Wrapper missing".to_string();
            status.error = Some(
                "No gradlew / gradlew.bat found at project root. Run `gradle wrapper` or add the Gradle Wrapper to enable dependency resolution."
                    .to_string(),
            );
            self.log(
                "gradle",
                OutputSeverity::Error,
                status.error.clone().unwrap_or_default(),
            )
            .await;
            self.emit(AppEvent::GradleSyncStatusChanged { status })
                .await;
            return;
        }

        let Some(wrapper) = project.gradle_wrapper_path.clone() else {
            return;
        };

        status.phase = GradleSyncPhase::ResolvingDependencies;
        status.message = "Resolving Android Gradle dependencies...".to_string();
        self.emit(AppEvent::GradleSyncStatusChanged {
            status: status.clone(),
        })
        .await;

        let app_mod = inspection
            .android_app_modules
            .first()
            .filter(|m| {
                !m.trim().is_empty()
                    && !m.trim().starts_with('-')
                    && m.chars()
                        .all(|c| c.is_ascii_alphanumeric() || matches!(c, ':' | '-' | '_' | '.'))
            })
            .cloned()
            .unwrap_or_else(|| ":app".to_string());
        let dep_task = format!("{app_mod}:dependencies");
        let spec = ProcessSpec::new(wrapper)
            .working_dir(&project.root_path)
            .arg(dep_task)
            .arg("--configuration")
            .arg("debugCompileClasspath")
            .arg("--console=plain")
            .timeout(Some(Duration::from_secs(180)));

        let runner = Arc::clone(&self.process_runner);
        let evt_tx = self.evt_tx.clone();
        let (line_tx, mut line_rx) = mpsc::channel::<ProcessStreamLine>(256);
        let evt_tx_stream = evt_tx.clone();
        tokio::spawn(async move {
            while let Some(item) = line_rx.recv().await {
                let sev = match item.kind {
                    StreamKind::Stderr => OutputSeverity::Warn,
                    StreamKind::Stdout => OutputSeverity::Info,
                };
                let _ = evt_tx_stream
                    .send(AppEvent::OutputAppended {
                        line: OutputLogLine {
                            timestamp: Utc::now(),
                            source: "gradle-sync".to_string(),
                            severity: sev,
                            message: item.line,
                        },
                    })
                    .await;
            }
        });

        tokio::spawn(async move {
            match runner.run_streaming(spec, line_tx, cancel).await {
                Ok(output) if output.success => {
                    status.phase = GradleSyncPhase::Succeeded;
                    status.synced_at = Some(Utc::now());
                    status.message = if status.lsp_import_active {
                        "Dependencies resolved & Kotlin LSP notified (experimental AGP import)"
                            .to_string()
                    } else {
                        "Gradle metadata & dependencies resolved (LSP offline)".to_string()
                    };
                }
                Ok(output) => {
                    let detail = output
                        .stderr
                        .lines()
                        .chain(output.stdout.lines())
                        .find(|l| {
                            l.contains("FAILURE:")
                                || l.contains("Could not resolve")
                                || l.contains("error:")
                        })
                        .map(|l| l.trim().to_string())
                        .unwrap_or_else(|| {
                            format!("Gradle exited with code {:?}", output.exit_code)
                        });
                    status.phase = GradleSyncPhase::Failed;
                    status.message = "Dependency resolution failed".to_string();
                    status.error = Some(detail);
                }
                Err(err) => {
                    status.phase = GradleSyncPhase::Failed;
                    status.message = "Gradle sync interrupted".to_string();
                    status.error = Some(err.to_string());
                }
            }
            let _ = evt_tx
                .send(AppEvent::GradleSyncStatusChanged { status })
                .await;
        });
    }
}
