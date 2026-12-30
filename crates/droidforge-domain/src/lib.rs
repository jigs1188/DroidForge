//! Core domain models and typed command/event contracts for DroidForge.

use std::path::PathBuf;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Top-level navigation sections in the desktop shell.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum NavSection {
    Overview,
    Projects,
    Devices,
    BuildManager,
    Logcat,
    LiveStudio,
    Inspector,
    SdkManager,
    AiAssistant,
    Settings,
}

impl NavSection {
    pub const ALL: [NavSection; 10] = [
        NavSection::Overview,
        NavSection::Projects,
        NavSection::Devices,
        NavSection::BuildManager,
        NavSection::Logcat,
        NavSection::LiveStudio,
        NavSection::Inspector,
        NavSection::SdkManager,
        NavSection::AiAssistant,
        NavSection::Settings,
    ];

    pub fn label(self) -> &'static str {
        match self {
            NavSection::Overview => "Overview",
            NavSection::Projects => "Projects",
            NavSection::Devices => "Devices",
            NavSection::BuildManager => "Build Manager",
            NavSection::Logcat => "Logcat",
            NavSection::LiveStudio => "Live Studio",
            NavSection::Inspector => "Inspector",
            NavSection::SdkManager => "SDK Manager",
            NavSection::AiAssistant => "AI Assistant",
            NavSection::Settings => "Settings",
        }
    }

    pub fn is_implemented(self) -> bool {
        matches!(
            self,
            NavSection::Overview
                | NavSection::Projects
                | NavSection::Devices
                | NavSection::BuildManager
                | NavSection::Logcat
                | NavSection::LiveStudio
                | NavSection::Inspector
                | NavSection::SdkManager
                | NavSection::AiAssistant
                | NavSection::Settings
        )
    }

    pub fn status_tag(self) -> &'static str {
        match self {
            NavSection::Overview
            | NavSection::Projects
            | NavSection::Devices
            | NavSection::BuildManager
            | NavSection::Logcat
            | NavSection::LiveStudio
            | NavSection::SdkManager
            | NavSection::AiAssistant
            | NavSection::Inspector
            | NavSection::Settings => "Core",
        }
    }

    pub fn milestone_label(self) -> &'static str {
        match self {
            NavSection::Overview | NavSection::Projects | NavSection::Devices => "Core IDE",
            NavSection::BuildManager => "Build Engine",
            NavSection::Logcat => "Logcat",
            NavSection::LiveStudio | NavSection::Inspector => "Milestone 3 (scrcpy)",
            NavSection::SdkManager => "SDK Manager",
            NavSection::AiAssistant => "Milestone 5 (AI Assistant)",
            NavSection::Settings => "Settings",
        }
    }
}

/// Application color theme preference.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ThemeMode {
    #[default]
    Dark,
    Light,
}

/// Connection state reported by ADB.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum DeviceState {
    Online,
    Offline,
    Unauthorized,
    Bootloader,
    Recovery,
    Unknown(String),
}

impl DeviceState {
    pub fn from_adb_token(token: &str) -> Self {
        match token.trim() {
            "device" => Self::Online,
            "offline" => Self::Offline,
            "unauthorized" => Self::Unauthorized,
            "bootloader" => Self::Bootloader,
            "recovery" => Self::Recovery,
            other => Self::Unknown(other.to_string()),
        }
    }

    pub fn label(&self) -> String {
        match self {
            Self::Online => "Online".to_string(),
            Self::Offline => "Offline".to_string(),
            Self::Unauthorized => "Unauthorized".to_string(),
            Self::Bootloader => "Bootloader".to_string(),
            Self::Recovery => "Recovery".to_string(),
            Self::Unknown(raw) => format!("Unknown ({raw})"),
        }
    }
}

/// Transport type inferred from the ADB serial or metadata.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DeviceTransport {
    Usb,
    TcpIp,
    Emulator,
    Unknown,
}

/// Representation of a discovered Android device.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Device {
    pub serial: String,
    pub state: DeviceState,
    pub transport: DeviceTransport,
    pub model: Option<String>,
    pub manufacturer: Option<String>,
    pub product: Option<String>,
    pub device_codename: Option<String>,
    pub android_version: Option<String>,
    pub sdk_level: Option<u32>,
    pub transport_id: Option<String>,
    pub last_seen_at: DateTime<Utc>,
    /// True only when explicitly produced by the mock backend for development/testing.
    pub is_mock: bool,
}

impl Device {
    pub fn display_name(&self) -> String {
        match (&self.manufacturer, &self.model) {
            (Some(mfg), Some(model)) => {
                if model.to_lowercase().starts_with(&mfg.to_lowercase()) {
                    model.clone()
                } else {
                    format!("{mfg} {model}")
                }
            }
            (None, Some(model)) => model.clone(),
            _ => self.serial.clone(),
        }
    }
}

/// Status of the ADB executable discovery and version probe.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AdbStatus {
    pub available: bool,
    pub executable_path: Option<PathBuf>,
    pub version: Option<String>,
    pub is_mock: bool,
    pub error: Option<String>,
}

impl AdbStatus {
    pub fn unavailable(reason: impl Into<String>) -> Self {
        Self {
            available: false,
            executable_path: None,
            version: None,
            is_mock: false,
            error: Some(reason.into()),
        }
    }
}

/// Language composition detected inside an Android project.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProjectLanguage {
    Kotlin,
    Java,
    Mixed,
    Unknown,
}

impl ProjectLanguage {
    pub fn label(self) -> &'static str {
        match self {
            Self::Kotlin => "Kotlin",
            Self::Java => "Java",
            Self::Mixed => "Kotlin + Java",
            Self::Unknown => "Unknown",
        }
    }
}

/// Metadata for a registered Android project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Project {
    pub id: Uuid,
    pub name: String,
    pub root_path: PathBuf,
    pub gradle_wrapper_path: Option<PathBuf>,
    pub language: ProjectLanguage,
    pub application_id: Option<String>,
    pub compile_sdk: Option<u32>,
    pub min_sdk: Option<u32>,
    pub target_sdk: Option<u32>,
    pub modules: Vec<String>,
    pub last_opened_at: DateTime<Utc>,
    pub is_android_project: bool,
}

/// Parameters for generating a new Android Gradle project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NewProjectRequest {
    pub parent_dir: PathBuf,
    pub name: String,
    pub package_name: String,
    pub min_sdk: u32,
    pub target_sdk: u32,
    pub use_kotlin: bool,
}

/// Target artifact type for Gradle builds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BuildTarget {
    DebugApk,
    ReleaseApk,
    ReleaseAab,
}

impl BuildTarget {
    pub fn gradle_task(self) -> &'static str {
        match self {
            Self::DebugApk => "assembleDebug",
            Self::ReleaseApk => "assembleRelease",
            Self::ReleaseAab => "bundleRelease",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::DebugApk => "Debug APK",
            Self::ReleaseApk => "Release APK",
            Self::ReleaseAab => "Release AAB",
        }
    }
}

/// Recorded status of a build invocation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BuildStatus {
    Queued,
    Running,
    Succeeded,
    Failed,
    Cancelled,
}

impl BuildStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::Queued => "Queued",
            Self::Running => "Running",
            Self::Succeeded => "Succeeded",
            Self::Failed => "Failed",
            Self::Cancelled => "Cancelled",
        }
    }
}

/// Severity of a parsed compiler/Gradle diagnostic line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DiagnosticSeverity {
    Warning,
    Error,
}

/// Parsed compiler error or warning emitted during a Gradle build.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BuildDiagnostic {
    pub severity: DiagnosticSeverity,
    pub file: Option<String>,
    pub line: Option<u32>,
    pub column: Option<u32>,
    pub message: String,
}

/// Persisted build history entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BuildRecord {
    pub id: Uuid,
    pub project_id: Uuid,
    pub project_name: String,
    pub target: BuildTarget,
    pub status: BuildStatus,
    pub started_at: DateTime<Utc>,
    pub duration_ms: Option<u64>,
    pub artifact_path: Option<PathBuf>,
    pub error_summary: Option<String>,
}

/// Actionable diagnostic for missing/misconfigured SDK or tooling dependencies.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SdkValidationIssue {
    pub component: String,
    pub message: String,
    pub remediation: String,
}

/// Summary of locally discovered Android SDK, JDK, Gradle, and emulator tooling.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SdkStatus {
    pub sdk_root: Option<PathBuf>,
    pub has_platform_tools: bool,
    pub has_cmdline_tools: bool,
    pub sdkmanager_path: Option<PathBuf>,
    pub has_build_tools: bool,
    pub build_tools_versions: Vec<String>,
    pub installed_platforms: Vec<String>,
    pub has_emulator: bool,
    pub emulator_path: Option<PathBuf>,
    pub java_home: Option<PathBuf>,
    pub java_version: Option<String>,
    pub gradle_path: Option<PathBuf>,
    pub gradle_version: Option<String>,
    pub issues: Vec<SdkValidationIssue>,
}

impl SdkStatus {
    pub fn not_found() -> Self {
        Self {
            sdk_root: None,
            has_platform_tools: false,
            has_cmdline_tools: false,
            sdkmanager_path: None,
            has_build_tools: false,
            build_tools_versions: Vec::new(),
            installed_platforms: Vec::new(),
            has_emulator: false,
            emulator_path: None,
            java_home: None,
            java_version: None,
            gradle_path: None,
            gradle_version: None,
            issues: Vec::new(),
        }
    }
}

/// Logcat severity levels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum LogLevel {
    Verbose,
    Debug,
    Info,
    Warn,
    Error,
    Fatal,
}

impl LogLevel {
    pub fn from_adb_char(ch: char) -> Self {
        match ch.to_ascii_uppercase() {
            'V' => Self::Verbose,
            'D' => Self::Debug,
            'I' => Self::Info,
            'W' => Self::Warn,
            'E' => Self::Error,
            'F' | 'A' => Self::Fatal,
            _ => Self::Info,
        }
    }

    pub fn short(self) -> &'static str {
        match self {
            Self::Verbose => "V",
            Self::Debug => "D",
            Self::Info => "I",
            Self::Warn => "W",
            Self::Error => "E",
            Self::Fatal => "F",
        }
    }
}

/// Single parsed Logcat line stored in bounded buffers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LogEntry {
    pub timestamp_raw: String,
    pub timestamp: DateTime<Utc>,
    pub pid: u32,
    pub tid: u32,
    pub level: LogLevel,
    pub tag: String,
    pub message: String,
    pub is_crash: bool,
    pub is_anr: bool,
}

/// Active screen streaming session summary (Milestone 3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StreamingSession {
    pub id: Uuid,
    pub device_serial: String,
    pub scrcpy_version: Option<String>,
    pub started_at: DateTime<Utc>,
    pub is_active: bool,
}

/// Supported AI provider kinds (Milestone 5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AiProviderKind {
    OpenAi,
    Gemini,
    Anthropic,
    Ollama,
    OpenAiCompatible,
}

impl AiProviderKind {
    pub const ALL: &'static [AiProviderKind] = &[
        Self::OpenAi,
        Self::Anthropic,
        Self::Gemini,
        Self::Ollama,
        Self::OpenAiCompatible,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::OpenAi => "OpenAI",
            Self::Gemini => "Google Gemini",
            Self::Anthropic => "Anthropic",
            Self::Ollama => "Ollama (Local)",
            Self::OpenAiCompatible => "OpenAI-Compatible",
        }
    }

    pub fn default_base_url(self) -> &'static str {
        match self {
            Self::OpenAi => "https://api.openai.com",
            Self::Gemini => "https://generativelanguage.googleapis.com",
            Self::Anthropic => "https://api.anthropic.com",
            Self::Ollama => "http://localhost:11434",
            Self::OpenAiCompatible => "http://localhost:8000",
        }
    }

    pub fn default_model(self) -> &'static str {
        match self {
            Self::OpenAi => "gpt-4o-mini",
            Self::Gemini => "gemini-2.5-flash",
            Self::Anthropic => "claude-3-5-sonnet-latest",
            Self::Ollama => "llama3.2",
            Self::OpenAiCompatible => "default-model",
        }
    }

    pub fn default_secret_ref(self) -> &'static str {
        match self {
            Self::OpenAi => "droidforge_openai_key",
            Self::Gemini => "droidforge_gemini_key",
            Self::Anthropic => "droidforge_anthropic_key",
            Self::Ollama => "droidforge_ollama_unused",
            Self::OpenAiCompatible => "droidforge_openai_compat_key",
        }
    }

    pub fn requires_api_key(self) -> bool {
        self != Self::Ollama
    }

    pub fn is_local(self) -> bool {
        self == Self::Ollama
    }

    pub fn suggested_models(self) -> &'static [&'static str] {
        match self {
            Self::OpenAi => &["gpt-4o-mini", "gpt-4o", "o3-mini"],
            Self::Gemini => &["gemini-2.5-flash", "gemini-2.5-pro", "gemini-2.0-flash"],
            Self::Anthropic => &[
                "claude-3-5-sonnet-latest",
                "claude-3-7-sonnet-latest",
                "claude-3-5-haiku-latest",
            ],
            Self::Ollama => &["llama3.2", "qwen2.5-coder:7b", "codellama"],
            Self::OpenAiCompatible => &["default-model"],
        }
    }
}

/// Discovered model returned by a provider's live model-listing endpoint.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiModelInfo {
    pub id: String,
    pub display_name: Option<String>,
    pub owned_by: Option<String>,
    pub is_chat_capable: bool,
}

/// Non-secret status view of a configured AI provider sent to the UI.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiProviderStatus {
    pub config: AiProviderConfig,
    pub has_api_key: bool,
    pub last_test_ok: Option<bool>,
    pub last_test_message: Option<String>,
}

/// Single message in an AI Assistant conversation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiChatMessage {
    pub role: String,
    pub provider_name: String,
    pub model: String,
    pub content: String,
    pub timestamp: DateTime<Utc>,
}

/// Non-secret metadata for a configured AI provider.
/// API keys are NEVER stored in SQLite; they live in the OS credential vault.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiProviderConfig {
    pub id: Uuid,
    pub name: String,
    pub kind: AiProviderKind,
    pub base_url: Option<String>,
    pub default_model: String,
    pub secret_ref: String,
    pub enabled: bool,
}

fn default_ai_timeout_secs() -> u64 {
    45
}

fn default_editor_font_size() -> u16 {
    13
}

fn default_editor_tab_size() -> usize {
    4
}

fn default_true() -> bool {
    true
}

fn default_terminal_font_size() -> u16 {
    12
}

fn default_startup_section() -> NavSection {
    NavSection::Overview
}

/// Runtime status of the Kotlin Language Server.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum LspServerStatus {
    Stopped,
    Starting,
    Indexing {
        message: String,
        percentage: Option<u8>,
    },
    Ready {
        server_name: String,
        server_version: Option<String>,
        experimental_agp: bool,
    },
    Error {
        message: String,
    },
}

impl LspServerStatus {
    pub fn short_label(&self) -> String {
        match self {
            Self::Stopped => "LSP: Off".to_string(),
            Self::Starting => "LSP: Starting".to_string(),
            Self::Indexing {
                percentage: Some(pct),
                ..
            } => format!("LSP: Indexing {pct}%"),
            Self::Indexing { .. } => "LSP: Indexing".to_string(),
            Self::Ready { .. } => "LSP: Ready".to_string(),
            Self::Error { .. } => "LSP: Error".to_string(),
        }
    }

    pub fn is_ready(&self) -> bool {
        matches!(self, Self::Ready { .. })
    }
}

/// Zero-based LSP character position (UTF-16 code units per LSP spec).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct LspPosition {
    pub line: u32,
    pub character: u32,
}

/// Zero-based half-open LSP range.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct LspRange {
    pub start: LspPosition,
    pub end: LspPosition,
}

/// Source location returned by definition/references requests.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LspLocation {
    pub path: PathBuf,
    pub range: LspRange,
}

/// Severity of an LSP diagnostic.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LspDiagnosticSeverity {
    Error,
    Warning,
    Information,
    Hint,
}

impl LspDiagnosticSeverity {
    pub fn from_lsp(code: u64) -> Self {
        match code {
            1 => Self::Error,
            2 => Self::Warning,
            3 => Self::Information,
            _ => Self::Hint,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Error => "Error",
            Self::Warning => "Warning",
            Self::Information => "Info",
            Self::Hint => "Hint",
        }
    }
}

/// Live language diagnostic published by the Kotlin Language Server.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LspDiagnostic {
    pub path: PathBuf,
    pub range: LspRange,
    pub severity: LspDiagnosticSeverity,
    pub code: Option<String>,
    pub source: Option<String>,
    pub message: String,
}

/// Code completion item returned by the Kotlin Language Server.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LspCompletionItem {
    pub label: String,
    pub kind_label: String,
    pub detail: Option<String>,
    pub documentation: Option<String>,
    pub insert_text: String,
    pub sort_text: Option<String>,
}

/// Parameter entry inside signature help.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LspParameterInfo {
    pub label: String,
}

/// Signature entry inside signature help.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LspSignatureInfo {
    pub label: String,
    pub documentation: Option<String>,
    pub parameters: Vec<LspParameterInfo>,
    pub active_parameter: Option<u32>,
}

/// Active function/method signature help payload.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LspSignatureHelp {
    pub signatures: Vec<LspSignatureInfo>,
    pub active_signature: usize,
    pub active_parameter: usize,
}

/// Hover documentation and type info payload.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LspHoverInfo {
    pub contents: String,
    pub range: Option<LspRange>,
}

/// Single decoded semantic token (absolute line/character coordinates).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LspSemanticToken {
    pub line: u32,
    pub start_char: u32,
    pub length: u32,
    pub token_type: u32,
    pub modifiers: u32,
}

/// Lifecycle phase of Gradle project synchronization.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GradleSyncPhase {
    Idle,
    Inspecting,
    ImportingLsp,
    ResolvingDependencies,
    Succeeded,
    Failed,
    Cancelled,
}

impl GradleSyncPhase {
    pub fn label(self) -> &'static str {
        match self {
            Self::Idle => "Idle",
            Self::Inspecting => "Inspecting",
            Self::ImportingLsp => "Importing (LSP)",
            Self::ResolvingDependencies => "Resolving deps",
            Self::Succeeded => "Synced",
            Self::Failed => "Sync failed",
            Self::Cancelled => "Cancelled",
        }
    }

    pub fn is_busy(self) -> bool {
        matches!(
            self,
            Self::Inspecting | Self::ImportingLsp | Self::ResolvingDependencies
        )
    }
}

/// Lifecycle state of user-triggered `gradlew --stop` execution.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum GradleDaemonStopPhase {
    #[default]
    Ready,
    Stopping,
    Succeeded,
    Failed,
}

impl GradleDaemonStopPhase {
    pub fn label(self) -> &'static str {
        match self {
            Self::Ready => "Ready",
            Self::Stopping => "Stopping Gradle daemons",
            Self::Succeeded => "Successfully stopped",
            Self::Failed => "Failed",
        }
    }

    pub fn is_stopping(self) -> bool {
        matches!(self, Self::Stopping)
    }
}

/// Status of the most recent Gradle daemon stop operation reported to the UI.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GradleDaemonStatus {
    pub phase: GradleDaemonStopPhase,
    pub project_id: Option<Uuid>,
    pub project_name: Option<String>,
    pub message: String,
    pub error: Option<String>,
    pub updated_at: Option<DateTime<Utc>>,
}

impl Default for GradleDaemonStatus {
    fn default() -> Self {
        Self {
            phase: GradleDaemonStopPhase::Ready,
            project_id: None,
            project_name: None,
            message: "Ready".to_string(),
            error: None,
            updated_at: None,
        }
    }
}

/// Metadata extracted by inspecting Gradle project files before sync.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GradleProjectInspection {
    pub root_path: PathBuf,
    pub settings_file: Option<PathBuf>,
    pub root_build_file: Option<PathBuf>,
    pub wrapper_properties: Option<PathBuf>,
    pub gradle_version: Option<String>,
    pub version_catalog_path: Option<PathBuf>,
    pub modules: Vec<String>,
    pub android_app_modules: Vec<String>,
    pub agp_version: Option<String>,
    pub kotlin_version: Option<String>,
    pub has_wrapper: bool,
}

/// Current Gradle project synchronization state reported to the UI.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GradleSyncStatus {
    pub phase: GradleSyncPhase,
    pub project_id: Option<Uuid>,
    pub project_name: Option<String>,
    pub message: String,
    pub agp_version: Option<String>,
    pub kotlin_version: Option<String>,
    pub gradle_version: Option<String>,
    pub modules: Vec<String>,
    pub android_app_modules: Vec<String>,
    pub uses_version_catalog: bool,
    pub lsp_import_active: bool,
    pub warnings: Vec<String>,
    pub error: Option<String>,
    pub synced_at: Option<DateTime<Utc>>,
}

impl Default for GradleSyncStatus {
    fn default() -> Self {
        Self {
            phase: GradleSyncPhase::Idle,
            project_id: None,
            project_name: None,
            message: "Not synced".to_string(),
            agp_version: None,
            kotlin_version: None,
            gradle_version: None,
            modules: Vec::new(),
            android_app_modules: Vec::new(),
            uses_version_catalog: false,
            lsp_import_active: false,
            warnings: Vec::new(),
            error: None,
            synced_at: None,
        }
    }
}

/// Application-wide persisted settings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppSettings {
    pub theme: ThemeMode,
    pub use_mock_adb_when_unavailable: bool,
    pub sdk_root_override: Option<PathBuf>,
    pub adb_path_override: Option<PathBuf>,
    pub scrcpy_path_override: Option<PathBuf>,
    pub auto_refresh_devices_secs: u64,
    pub logcat_buffer_capacity: usize,
    #[serde(default)]
    pub jdk_path_override: Option<PathBuf>,
    #[serde(default)]
    pub emulator_path_override: Option<PathBuf>,
    #[serde(default)]
    pub default_ai_provider_id: Option<Uuid>,
    #[serde(default = "default_ai_timeout_secs")]
    pub ai_request_timeout_secs: u64,
    #[serde(default = "default_editor_font_size")]
    pub editor_font_size: u16,
    #[serde(default = "default_editor_tab_size")]
    pub editor_tab_size: usize,
    #[serde(default)]
    pub editor_word_wrap: bool,
    #[serde(default = "default_true")]
    pub editor_show_line_numbers: bool,
    #[serde(default)]
    pub editor_autosave: bool,
    #[serde(default)]
    pub terminal_default_shell: Option<String>,
    #[serde(default = "default_terminal_font_size")]
    pub terminal_font_size: u16,
    #[serde(default = "default_true")]
    pub ui_compact: bool,
    #[serde(default = "default_startup_section")]
    pub startup_section: NavSection,
    #[serde(default)]
    pub kotlin_lsp_path_override: Option<PathBuf>,
    #[serde(default = "default_true")]
    pub kotlin_lsp_enabled: bool,
    #[serde(default)]
    pub stop_gradle_daemons_after_build: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            theme: ThemeMode::Dark,
            use_mock_adb_when_unavailable: false,
            sdk_root_override: None,
            adb_path_override: None,
            scrcpy_path_override: None,
            auto_refresh_devices_secs: 15,
            logcat_buffer_capacity: 10_000,
            jdk_path_override: None,
            emulator_path_override: None,
            default_ai_provider_id: None,
            ai_request_timeout_secs: default_ai_timeout_secs(),
            editor_font_size: default_editor_font_size(),
            editor_tab_size: default_editor_tab_size(),
            editor_word_wrap: false,
            editor_show_line_numbers: true,
            editor_autosave: false,
            terminal_default_shell: None,
            terminal_font_size: default_terminal_font_size(),
            ui_compact: true,
            startup_section: default_startup_section(),
            kotlin_lsp_path_override: None,
            kotlin_lsp_enabled: true,
            stop_gradle_daemons_after_build: false,
        }
    }
}

/// Aggregate snapshot powering the Overview dashboard and SDK Manager.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SystemReadiness {
    pub adb: AdbStatus,
    pub sdk: SdkStatus,
    pub avds: Vec<String>,
    pub scrcpy_available: bool,
    pub database_ready: bool,
    pub using_mock_backend: bool,
}

/// Severity of an entry shown in the bottom output panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum OutputSeverity {
    Info,
    Success,
    Warn,
    Error,
}

/// Line item displayed in the bottom output panel.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OutputLogLine {
    pub timestamp: DateTime<Utc>,
    pub source: String,
    pub severity: OutputSeverity,
    pub message: String,
}

/// Typed commands dispatched from the GPUI interface to `AppCore`.
#[derive(Debug, Clone)]
pub enum AppCommand {
    /// Run initial startup discovery (ADB, SDK, JDK, Gradle, scrcpy, AVDs, recent projects, build history).
    Initialize,
    /// Re-run full SDK & environment validation.
    RefreshSdk,
    /// Refresh connected Android devices via the active ADB backend.
    RefreshDevices,
    /// Restart the local ADB server (`adb kill-server` + `adb start-server`).
    RestartAdbServer,
    /// Connect to a wireless debugging device (`adb connect <host:port>`).
    ConnectTcpDevice { address: String },
    /// Disconnect a wireless debugging device (`adb disconnect <target>`).
    DisconnectTcpDevice { target: String },
    /// Capture a PNG screenshot from a connected device.
    CaptureScreenshot {
        serial: String,
        output_path: PathBuf,
    },
    /// Install an APK onto a device (`adb -s <serial> install -r <path>`).
    InstallApk { serial: String, apk_path: PathBuf },
    /// Uninstall an application package from a device.
    UninstallPackage {
        serial: String,
        package_name: String,
    },
    /// Launch an installed application using its package name.
    LaunchApp {
        serial: String,
        package_name: String,
    },
    /// Switch between live CLI ADB and explicit mock ADB for testing/demo.
    SetMockAdbMode(bool),
    /// Inspect and register an existing Android project directory.
    RegisterProject { path: PathBuf },
    /// Create a new buildable Android project directory and register it.
    CreateProject(NewProjectRequest),
    /// Re-inspect an already registered project's Gradle metadata.
    RefreshProject { id: Uuid },
    /// Remove a project from the recent projects list.
    RemoveProject { id: Uuid },
    /// Run a Gradle build (`assembleDebug`, `assembleRelease`, `bundleRelease`).
    StartBuild {
        project_id: Uuid,
        target: BuildTarget,
    },
    /// Build APK, install onto the selected device, and launch the app.
    BuildAndDeploy {
        project_id: Uuid,
        serial: String,
        target: BuildTarget,
    },
    /// Run `./gradlew clean` for a project.
    CleanProject { project_id: Uuid },
    /// Run `./gradlew testDebugUnitTest` for a project.
    RunUnitTests { project_id: Uuid },
    /// Cancel any active build task.
    CancelBuild,
    /// Start streaming live Logcat output from the given device serial.
    StartLogcat { serial: String },
    /// Stop streaming live Logcat output.
    StopLogcat,
    /// Pause UI Logcat updates while keeping stream alive (or drop incoming).
    SetLogcatPaused(bool),
    /// Export buffered Logcat entries to a plain-text file.
    ExportLogcat { output_path: PathBuf },
    /// Launch an Android Virtual Device emulator.
    LaunchEmulator { avd_name: String },
    /// Start a scrcpy mirroring session in a separate native window.
    StartScrcpy { serial: String },
    /// Stop an active scrcpy session for the given device serial.
    StopScrcpy { serial: String },
    /// Stop all active scrcpy sessions.
    StopAllScrcpy,
    /// Refresh persisted AI provider configurations and credential presence.
    ListAiProviders,
    /// Select active AI provider kind for explanations.
    SelectAiProvider(AiProviderKind),
    /// Select a specific saved AI provider configuration by ID.
    SelectAiProviderById(Uuid),
    /// Save (create or update) an AI provider configuration; optional API key goes to OS keyring only.
    SaveAiProvider {
        config: AiProviderConfig,
        api_key: Option<String>,
    },
    /// Remove the stored API key for a provider from the OS keyring.
    DeleteAiProviderCredential { id: Uuid },
    /// Delete a saved AI provider configuration and its OS keyring credential.
    DeleteAiProvider { id: Uuid },
    /// Set the default AI provider persisted in settings.
    SetDefaultAiProvider { id: Uuid },
    /// Test connectivity and authentication for a saved AI provider.
    TestAiProvider { id: Uuid },
    /// Query a provider's live model-listing API using either a transient key or saved OS keyring entry.
    BrowseAiModels {
        provider: AiProviderConfig,
        transient_api_key: Option<String>,
    },
    /// Update and persist only the default model ID on an existing saved provider without modifying its key.
    UpdateAiProviderModel { id: Uuid, model: String },
    /// Fetch installed models from a local or remote Ollama server.
    RefreshOllamaModels { base_url: String },
    /// Send a free-form prompt (with optional source/log context) to the active AI provider.
    SendAiPrompt {
        prompt: String,
        context: String,
        user_consented: bool,
    },
    /// Ask the configured AI provider to explain recent compiler/Gradle errors.
    ExplainBuildErrors {
        diagnostics_text: String,
        user_consented: bool,
    },
    /// Ask the configured AI provider to analyze recent Logcat crash/ANR lines.
    AnalyzeLogcatCrash {
        logcat_excerpt: String,
        user_consented: bool,
    },
    /// Cancel any in-flight AI request.
    CancelAiRequest,
    /// Persist updated application settings to SQLite and apply runtime overrides.
    SaveSettings(AppSettings),
    /// Start an interactive PTY terminal session in the given working directory.
    StartTerminal { working_dir: Option<PathBuf> },
    /// Send raw keyboard/command text to the active PTY terminal session.
    SendTerminalInput { input: String },
    /// Resize the active PTY terminal session.
    ResizeTerminal { cols: u16, rows: u16 },
    /// Terminate the active PTY terminal session.
    StopTerminal,
    /// Persist a new theme preference.
    SetTheme(ThemeMode),
    /// Start or attach the Kotlin Language Server for a project root.
    StartKotlinLsp { project_root: Option<PathBuf> },
    /// Stop the active Kotlin Language Server.
    StopKotlinLsp,
    /// Restart the Kotlin Language Server cleanly.
    RestartKotlinLsp,
    /// Notify the language server that a document opened.
    LspDidOpen {
        path: PathBuf,
        language_id: String,
        text: String,
    },
    /// Notify the language server that a document's text changed.
    LspDidChange { path: PathBuf, text: String },
    /// Notify the language server that a document was saved.
    LspDidSave { path: PathBuf, text: String },
    /// Notify the language server that a document closed.
    LspDidClose { path: PathBuf },
    /// Request code completion at a zero-based LSP position.
    LspRequestCompletion {
        path: PathBuf,
        line: u32,
        character: u32,
    },
    /// Request signature help at a zero-based LSP position.
    LspRequestSignatureHelp {
        path: PathBuf,
        line: u32,
        character: u32,
    },
    /// Request hover documentation/type info at a zero-based LSP position.
    LspRequestHover {
        path: PathBuf,
        line: u32,
        character: u32,
    },
    /// Request go-to-definition locations at a zero-based LSP position.
    LspRequestDefinition {
        path: PathBuf,
        line: u32,
        character: u32,
    },
    /// Request find-references locations at a zero-based LSP position.
    LspRequestReferences {
        path: PathBuf,
        line: u32,
        character: u32,
    },
    /// Request organize imports code action for a Kotlin document.
    LspOrganizeImports { path: PathBuf },
    /// Request semantic tokens for a Kotlin document.
    LspRequestSemanticTokens { path: PathBuf },
    /// Cancel outstanding LSP requests for a document or all documents.
    LspCancelPending { path: Option<PathBuf> },
    /// Run Gradle project inspection, dependency check, and LSP workspace sync.
    SyncGradleProject { project_id: Uuid },
    /// Cancel an active Gradle project synchronization if running.
    CancelGradleSync,
    /// Stop background Gradle daemons of the selected wrapper's Gradle version for the current user.
    StopGradleDaemons { project_id: Uuid },
    /// Clear the in-memory bottom output buffer.
    ClearOutput,
    /// Request graceful core shutdown.
    Shutdown,
}

/// Typed events emitted from `AppCore` to the GPUI interface.
#[derive(Debug, Clone)]
pub enum AppEvent {
    Initialized {
        readiness: Box<SystemReadiness>,
        devices: Vec<Device>,
        projects: Vec<Project>,
        recent_builds: Vec<BuildRecord>,
        settings: AppSettings,
    },
    DevicesUpdated {
        adb: AdbStatus,
        devices: Vec<Device>,
    },
    ProjectsUpdated {
        projects: Vec<Project>,
    },
    BuildStateChanged {
        is_building: bool,
        active_record: Option<BuildRecord>,
    },
    BuildDiagnosticAdded {
        diagnostic: BuildDiagnostic,
    },
    BuildHistoryUpdated {
        recent_builds: Vec<BuildRecord>,
    },
    LogcatBatch {
        entries: Vec<LogEntry>,
    },
    LogcatStateChanged {
        streaming_serial: Option<String>,
        paused: bool,
    },
    StreamingSessionsUpdated {
        sessions: Vec<StreamingSession>,
        scrcpy_version: Option<String>,
    },
    AiProvidersUpdated {
        providers: Vec<AiProviderStatus>,
        default_provider_id: Option<Uuid>,
    },
    AiProviderTestResult {
        id: Uuid,
        ok: bool,
        message: String,
    },
    AiModelsListed {
        provider_id: Uuid,
        kind: AiProviderKind,
        base_url: String,
        models: Vec<AiModelInfo>,
        error: Option<String>,
    },
    OllamaModelsUpdated {
        base_url: String,
        models: Vec<String>,
        error: Option<String>,
    },
    AiStateChanged {
        loading: bool,
    },
    AiResponseReceived {
        provider_name: String,
        model: String,
        response: String,
    },
    TerminalOutput {
        chunk: String,
    },
    TerminalStateChanged {
        active: bool,
        shell: Option<String>,
    },
    SettingsUpdated {
        settings: AppSettings,
    },
    ReadinessUpdated {
        readiness: SystemReadiness,
    },
    LspStatusChanged {
        status: LspServerStatus,
    },
    LspDiagnosticsUpdated {
        path: PathBuf,
        diagnostics: Vec<LspDiagnostic>,
    },
    LspCompletionReceived {
        path: PathBuf,
        items: Vec<LspCompletionItem>,
    },
    LspSignatureHelpReceived {
        path: PathBuf,
        signature_help: Option<LspSignatureHelp>,
    },
    LspHoverReceived {
        path: PathBuf,
        hover: Option<LspHoverInfo>,
    },
    LspDefinitionReceived {
        path: PathBuf,
        locations: Vec<LspLocation>,
    },
    LspReferencesReceived {
        path: PathBuf,
        locations: Vec<LspLocation>,
    },
    LspOrganizeImportsResult {
        path: PathBuf,
        edits: Vec<(LspRange, String)>,
    },
    LspSemanticTokensReceived {
        path: PathBuf,
        tokens: Vec<LspSemanticToken>,
    },
    GradleSyncStatusChanged {
        status: GradleSyncStatus,
    },
    GradleDaemonStatusChanged {
        status: GradleDaemonStatus,
    },
    OutputAppended {
        line: OutputLogLine,
    },
    Error {
        context: String,
        message: String,
    },
}
