//! Production-grade Gradle build engine with dynamic multi-module task resolution,
//! real-time output streaming, cancellation, stale-artifact rejection, release
//! signing detection, actionable error classification, and compiler diagnostic parsing.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Instant, SystemTime};

use async_trait::async_trait;
use chrono::Utc;
use droidforge_domain::{
    BuildArtifact, BuildDiagnostic, BuildRecord, BuildStatus, BuildTarget, DiagnosticSeverity,
    Project, SigningState,
};
use droidforge_process::{ProcessError, ProcessRunner, ProcessSpec, ProcessStreamLine};
use thiserror::Error;
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

#[derive(Debug, Error)]
pub enum BuildError {
    #[error(
        "project '{0}' does not contain a Gradle Wrapper (gradlew / gradlew.bat) and system gradle fallback is disabled"
    )]
    MissingGradleWrapper(String),
    #[error("build process error: {0}")]
    Process(#[from] ProcessError),
    #[error("build cancelled")]
    Cancelled,
}

/// Classification of common Android/Gradle build failures with actionable guidance.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuildErrorKind {
    MissingJdk,
    MissingAndroidSdk,
    MissingPlatformSdk,
    MissingBuildTools,
    MissingGradleWrapper,
    GradleSyncFailure,
    DependencyDownloadFailure,
    KotlinCompileError,
    JavaCompileError,
    ResourceLinkingError,
    ManifestError,
    InsufficientDiskSpace,
    ReleaseSigningError,
    CancelledOrTimeout,
    Unknown,
}

impl BuildErrorKind {
    pub fn hint(self) -> &'static str {
        match self {
            Self::MissingJdk => {
                "Install JDK 17+ or set JAVA_HOME / JDK path in Settings -> Android SDK."
            }
            Self::MissingAndroidSdk => {
                "Set ANDROID_HOME / ANDROID_SDK_ROOT or configure the SDK path in Settings."
            }
            Self::MissingPlatformSdk => {
                "Install the required Android SDK platform (compileSdk) via sdkmanager."
            }
            Self::MissingBuildTools => {
                "Install the required Android SDK build-tools version via sdkmanager."
            }
            Self::MissingGradleWrapper => {
                "Run `gradle wrapper` in the project root to generate gradlew/gradlew.bat."
            }
            Self::GradleSyncFailure => {
                "Inspect build.gradle(.kts) / settings.gradle(.kts) for plugin or DSL errors."
            }
            Self::DependencyDownloadFailure => {
                "Check internet connectivity, proxy settings, and Maven repository access."
            }
            Self::KotlinCompileError => {
                "Fix the Kotlin compiler error reported in Diagnostics above."
            }
            Self::JavaCompileError => "Fix the Java compiler error reported in Diagnostics above.",
            Self::ResourceLinkingError => {
                "Check XML layouts, drawables, and strings for invalid resource references."
            }
            Self::ManifestError => "Inspect AndroidManifest.xml and manifest merger conflicts.",
            Self::InsufficientDiskSpace => {
                "Free disk space on the project/Gradle cache drive and retry."
            }
            Self::ReleaseSigningError => {
                "Configure release signingConfig (storeFile, keyAlias, passwords) via env/keystore."
            }
            Self::CancelledOrTimeout => "The build was cancelled or exceeded its timeout.",
            Self::Unknown => "Inspect the full Gradle output in the Build log dock.",
        }
    }
}

/// Result returned by [`BuildEngine::run_module_task`], pairing the persisted
/// [`BuildRecord`] with the verified [`BuildArtifact`] (when produced).
#[derive(Debug, Clone)]
pub struct BuildRunOutcome {
    pub record: BuildRecord,
    pub artifact: Option<BuildArtifact>,
    pub error_kind: Option<BuildErrorKind>,
}

/// Trait implemented by Gradle build runners.
#[async_trait]
pub trait BuildEngine: Send + Sync + std::fmt::Debug {
    /// Run a whole-project task (module = None).
    async fn run_task(
        &self,
        project: &Project,
        task: &str,
        target: BuildTarget,
        stream_tx: mpsc::Sender<ProcessStreamLine>,
        cancel: CancellationToken,
    ) -> Result<BuildRecord, BuildError>;

    /// Run a task for a specific module.
    ///
    // Plugin-style interface with many independent knobs (module, task, target,
    // verification, streaming, cancellation).
    #[allow(clippy::too_many_arguments)]
    async fn run_module_task(
        &self,
        project: &Project,
        module: Option<&str>,
        task: &str,
        target: BuildTarget,
        verify_artifact: bool,
        stream_tx: mpsc::Sender<ProcessStreamLine>,
        cancel: CancellationToken,
    ) -> Result<BuildRunOutcome, BuildError>;
}

/// Real build engine executing the project's Gradle Wrapper (or system `gradle` fallback)
/// through [`ProcessRunner`].
#[derive(Debug, Clone)]
pub struct GradleBuildEngine {
    runner: Arc<dyn ProcessRunner>,
}

impl GradleBuildEngine {
    pub fn new(runner: Arc<dyn ProcessRunner>) -> Self {
        Self { runner }
    }
}

#[async_trait]
impl BuildEngine for GradleBuildEngine {
    async fn run_task(
        &self,
        project: &Project,
        task: &str,
        target: BuildTarget,
        stream_tx: mpsc::Sender<ProcessStreamLine>,
        cancel: CancellationToken,
    ) -> Result<BuildRecord, BuildError> {
        let verify = matches!(
            task,
            "assembleDebug" | "assembleRelease" | "bundleDebug" | "bundleRelease"
        );
        let outcome = self
            .run_module_task(project, None, task, target, verify, stream_tx, cancel)
            .await?;
        Ok(outcome.record)
    }

    async fn run_module_task(
        &self,
        project: &Project,
        module: Option<&str>,
        task: &str,
        target: BuildTarget,
        verify_artifact: bool,
        stream_tx: mpsc::Sender<ProcessStreamLine>,
        cancel: CancellationToken,
    ) -> Result<BuildRunOutcome, BuildError> {
        let resolved_module = module
            .map(str::trim)
            .filter(|m| !m.is_empty())
            .map(ToString::to_string)
            .unwrap_or_else(|| resolve_primary_app_module(&project.root_path, &project.modules));

        let qualified_task = qualify_module_task(&resolved_module, task);
        let spec = plan_gradle_task_for_module(project, &qualified_task, true)?;

        let started_at = Utc::now();
        let fs_started_at = SystemTime::now();
        let timer = Instant::now();
        let id = Uuid::new_v4();

        match self.runner.run_streaming(spec, stream_tx, cancel).await {
            Ok(output) => {
                let duration_ms = timer.elapsed().as_millis() as u64;
                if output.success {
                    if verify_artifact {
                        let signing_state = if target.is_release() {
                            detect_release_signing(&project.root_path, &resolved_module)
                        } else {
                            SigningState::DebugSigned
                        };
                        match discover_artifact_since(
                            &project.root_path,
                            &resolved_module,
                            target,
                            fs_started_at,
                            duration_ms,
                            signing_state,
                        ) {
                            Some(artifact) => Ok(BuildRunOutcome {
                                record: BuildRecord {
                                    id,
                                    project_id: project.id,
                                    project_name: project.name.clone(),
                                    target,
                                    status: BuildStatus::Succeeded,
                                    started_at,
                                    duration_ms: Some(duration_ms),
                                    artifact_path: Some(artifact.path.clone()),
                                    error_summary: None,
                                },
                                artifact: Some(artifact),
                                error_kind: None,
                            }),
                            None => {
                                let msg = format!(
                                    "Gradle task '{qualified_task}' finished, but no fresh non-empty .{} artifact was found in module '{resolved_module}'.",
                                    target.extension()
                                );
                                Ok(BuildRunOutcome {
                                    record: BuildRecord {
                                        id,
                                        project_id: project.id,
                                        project_name: project.name.clone(),
                                        target,
                                        status: BuildStatus::Failed,
                                        started_at,
                                        duration_ms: Some(duration_ms),
                                        artifact_path: None,
                                        error_summary: Some(msg),
                                    },
                                    artifact: None,
                                    error_kind: Some(BuildErrorKind::Unknown),
                                })
                            }
                        }
                    } else {
                        Ok(BuildRunOutcome {
                            record: BuildRecord {
                                id,
                                project_id: project.id,
                                project_name: project.name.clone(),
                                target,
                                status: BuildStatus::Succeeded,
                                started_at,
                                duration_ms: Some(duration_ms),
                                artifact_path: None,
                                error_summary: None,
                            },
                            artifact: None,
                            error_kind: None,
                        })
                    }
                } else {
                    let combined = format!("{}\n{}", output.stderr, output.stdout);
                    let kind = classify_build_error(&combined);
                    let primary_line = output
                        .stderr
                        .lines()
                        .chain(output.stdout.lines())
                        .find(|l| {
                            l.contains("FAILURE:")
                                || l.starts_with("e: ")
                                || l.contains("error:")
                                || l.contains("Could not")
                        })
                        .map(|l| l.trim().to_string())
                        .unwrap_or_else(|| {
                            format!("Gradle exited with code {:?}", output.exit_code)
                        });
                    let summary = format!("{primary_line} — {}", kind.hint());
                    Ok(BuildRunOutcome {
                        record: BuildRecord {
                            id,
                            project_id: project.id,
                            project_name: project.name.clone(),
                            target,
                            status: BuildStatus::Failed,
                            started_at,
                            duration_ms: Some(duration_ms),
                            artifact_path: None,
                            error_summary: Some(summary),
                        },
                        artifact: None,
                        error_kind: Some(kind),
                    })
                }
            }
            Err(ProcessError::Cancelled { .. }) => Ok(BuildRunOutcome {
                record: BuildRecord {
                    id,
                    project_id: project.id,
                    project_name: project.name.clone(),
                    target,
                    status: BuildStatus::Cancelled,
                    started_at,
                    duration_ms: Some(timer.elapsed().as_millis() as u64),
                    artifact_path: None,
                    error_summary: Some("Build cancelled by user".to_string()),
                },
                artifact: None,
                error_kind: Some(BuildErrorKind::CancelledOrTimeout),
            }),
            Err(err) => Err(BuildError::Process(err)),
        }
    }
}

/// Read the configured Gradle version from `gradle/wrapper/gradle-wrapper.properties`.
pub fn read_gradle_wrapper_version(project_root: &Path) -> Option<String> {
    let props = project_root.join("gradle/wrapper/gradle-wrapper.properties");
    let content = std::fs::read_to_string(props).ok()?;
    for line in content.lines() {
        let trimmed = line.trim();
        if let Some(url) = trimmed.strip_prefix("distributionUrl=") {
            // e.g. https\://services.gradle.org/distributions/gradle-8.9-bin.zip
            if let Some(idx) = url.rfind("gradle-") {
                let tail = &url[idx + "gradle-".len()..];
                let version = tail.split(['-', '/']).next().filter(|s| !s.is_empty())?;
                return Some(version.to_string());
            }
        }
    }
    None
}

/// Identify all Android application modules (`com.android.application`) in a multi-module project.
pub fn discover_app_modules(project_root: &Path, declared_modules: &[String]) -> Vec<String> {
    let mut apps = Vec::new();
    for module in declared_modules {
        let rel = module.trim_start_matches(':').replace(':', "/");
        let mod_dir = project_root.join(rel);
        for gradle_file in ["build.gradle.kts", "build.gradle"] {
            let path = mod_dir.join(gradle_file);
            let Ok(text) = std::fs::read_to_string(path) else {
                continue;
            };
            if text.contains("com.android.application")
                || text.contains("android.application")
                || text.contains("apply plugin: 'com.android.application'")
            {
                apps.push(module.clone());
                break;
            }
        }
    }
    apps
}

/// Resolve the primary Android application module without blindly assuming `:app`.
pub fn resolve_primary_app_module(project_root: &Path, declared_modules: &[String]) -> String {
    let apps = discover_app_modules(project_root, declared_modules);
    if let Some(first) = apps.first() {
        return first.clone();
    }
    if let Some(first_declared) = declared_modules.first() {
        return first_declared.clone();
    }
    ":app".to_string()
}

/// Qualify a Gradle task name with an explicit module path (e.g. `:mobile:assembleDebug`).
pub fn qualify_module_task(module: &str, task: &str) -> String {
    let task = task.trim();
    if task.starts_with(':') {
        return task.to_string();
    }
    let m = module.trim();
    if m.is_empty() || m == ":" {
        return task.to_string();
    }
    let normalized = if m.starts_with(':') {
        m.to_string()
    } else {
        format!(":{m}")
    };
    format!("{normalized}:{task}")
}

/// Plan the explicit `ProcessSpec` for invoking a Gradle task using safe argument arrays.
/// Prefers the project's Gradle Wrapper and falls back to system `gradle` only when requested.
pub fn plan_gradle_task_for_module(
    project: &Project,
    task: &str,
    allow_system_fallback: bool,
) -> Result<ProcessSpec, BuildError> {
    let exe = if let Some(wrapper) = &project.gradle_wrapper_path {
        wrapper.clone()
    } else if allow_system_fallback {
        PathBuf::from("gradle")
    } else {
        return Err(BuildError::MissingGradleWrapper(project.name.clone()));
    };

    Ok(ProcessSpec::new(exe)
        .working_dir(&project.root_path)
        .arg(task)
        .arg("--console=plain")
        .arg("--stacktrace")
        .timeout(None))
}

/// Backwards-compatible helper used by existing callers.
pub fn plan_gradle_task(project: &Project, task: &str) -> Result<ProcessSpec, BuildError> {
    plan_gradle_task_for_module(project, task, false)
}

/// Check whether a module's Gradle file declares a release signing configuration.
/// Never modifies the project's files or generates/overwrites a keystore.
pub fn detect_release_signing(project_root: &Path, module: &str) -> SigningState {
    let rel = module.trim_start_matches(':').replace(':', "/");
    let mod_dir = project_root.join(rel);
    for gradle_file in ["build.gradle.kts", "build.gradle"] {
        let Ok(text) = std::fs::read_to_string(mod_dir.join(gradle_file)) else {
            continue;
        };
        let has_signing_block = text.contains("signingConfigs");
        let has_store_file = text.contains("storeFile");
        if has_signing_block && has_store_file {
            return SigningState::ReleaseConfigured;
        }
        return SigningState::ReleaseMissing;
    }
    SigningState::Unknown
}

/// Classify raw Gradle/compiler output into an actionable [`BuildErrorKind`].
pub fn classify_build_error(output: &str) -> BuildErrorKind {
    let lower = output.to_lowercase();
    if lower.contains("java_home is not set") || lower.contains("java_home is set to an invalid") {
        BuildErrorKind::MissingJdk
    } else if lower.contains("sdk location not found") || lower.contains("android_home") {
        BuildErrorKind::MissingAndroidSdk
    } else if lower.contains("failed to find target with hash string")
        || lower.contains("compile sdk") && lower.contains("not installed")
    {
        BuildErrorKind::MissingPlatformSdk
    } else if lower.contains("failed to find build tools revision") {
        BuildErrorKind::MissingBuildTools
    } else if lower.contains("no space left on device") || lower.contains("not enough space") {
        BuildErrorKind::InsufficientDiskSpace
    } else if lower.contains("keystore")
        || lower.contains("signingconfig")
        || lower.contains("key password")
    {
        BuildErrorKind::ReleaseSigningError
    } else if lower.contains("manifest merger failed")
        || lower.contains("androidmanifest.xml") && lower.contains("error")
    {
        BuildErrorKind::ManifestError
    } else if lower.contains("aapt") || lower.contains("resource linking failed") {
        BuildErrorKind::ResourceLinkingError
    } else if lower.contains("could not resolve all")
        || lower.contains("could not download")
        || lower.contains("unknownhostexception")
    {
        BuildErrorKind::DependencyDownloadFailure
    } else if lower.contains("e: file://")
        || lower.contains("compiledebugkotlin") && lower.contains("failed")
    {
        BuildErrorKind::KotlinCompileError
    } else if lower.contains(".java:") && lower.contains(": error:") {
        BuildErrorKind::JavaCompileError
    } else if lower.contains("gradlew") && lower.contains("not found") {
        BuildErrorKind::MissingGradleWrapper
    } else if lower.contains("a problem occurred configuring")
        || lower.contains("plugin with id") && lower.contains("not found")
    {
        BuildErrorKind::GradleSyncFailure
    } else {
        BuildErrorKind::Unknown
    }
}

/// Parse Kotlin (`e: file:///...`) and Java (`File.java:42: error: ...`) compiler diagnostics.
pub fn parse_gradle_diagnostic(line: &str) -> Option<BuildDiagnostic> {
    let trimmed = line.trim();
    if let Some(rest) = trimmed.strip_prefix("e: ") {
        return Some(parse_kotlinc_line(rest, DiagnosticSeverity::Error));
    }
    if let Some(rest) = trimmed.strip_prefix("w: ") {
        return Some(parse_kotlinc_line(rest, DiagnosticSeverity::Warning));
    }
    if let Some((loc, msg)) = trimmed.split_once(": error: ") {
        let (file, line_no) = split_file_line(loc);
        return Some(BuildDiagnostic {
            severity: DiagnosticSeverity::Error,
            file,
            line: line_no,
            column: None,
            message: msg.trim().to_string(),
        });
    }
    if let Some((loc, msg)) = trimmed.split_once(": warning: ") {
        let (file, line_no) = split_file_line(loc);
        return Some(BuildDiagnostic {
            severity: DiagnosticSeverity::Warning,
            file,
            line: line_no,
            column: None,
            message: msg.trim().to_string(),
        });
    }
    None
}

fn parse_kotlinc_line(rest: &str, severity: DiagnosticSeverity) -> BuildDiagnostic {
    if let Some((loc, msg)) = rest.split_once(' ') {
        let parts: Vec<&str> = loc.rsplitn(3, ':').collect();
        if parts.len() == 3
            && let (Ok(col), Ok(line_no)) = (parts[0].parse::<u32>(), parts[1].parse::<u32>())
        {
            return BuildDiagnostic {
                severity,
                file: Some(parts[2].trim_start_matches("file://").to_string()),
                line: Some(line_no),
                column: Some(col),
                message: msg.trim().to_string(),
            };
        }
    }
    BuildDiagnostic {
        severity,
        file: None,
        line: None,
        column: None,
        message: rest.trim().to_string(),
    }
}

fn split_file_line(loc: &str) -> (Option<String>, Option<u32>) {
    if let Some((file, line_str)) = loc.rsplit_once(':')
        && let Ok(line_no) = line_str.parse::<u32>()
    {
        return (Some(file.trim().to_string()), Some(line_no));
    }
    (Some(loc.trim().to_string()), None)
}

/// Discover the newest non-empty APK or AAB generated for `module` and `target`,
/// rejecting stale artifacts older than `not_before` (with a 2s filesystem clock slack).
pub fn discover_artifact_since(
    project_root: &Path,
    module: &str,
    target: BuildTarget,
    not_before: SystemTime,
    duration_ms: u64,
    signing_state: SigningState,
) -> Option<BuildArtifact> {
    let rel = module.trim_start_matches(':').replace(':', "/");
    let variant = target.variant_name();
    let ext = target.extension();
    let sub = if target.is_aab() { "bundle" } else { "apk" };
    let search_root = project_root
        .join(rel)
        .join("build/outputs")
        .join(sub)
        .join(variant);

    let threshold = not_before
        .checked_sub(std::time::Duration::from_secs(2))
        .unwrap_or(not_before);

    let mut candidates: Vec<(SystemTime, u64, PathBuf)> = Vec::new();
    collect_artifacts(&search_root, ext, 0, &mut candidates);

    let mut fresh: Vec<_> = candidates
        .into_iter()
        .filter(|(mtime, size, _)| *size > 0 && *mtime >= threshold)
        .collect();
    fresh.sort_by_key(|(mtime, _, _)| std::cmp::Reverse(*mtime));

    let (_mtime, size_bytes, path) = fresh.into_iter().next()?;
    let filename = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| format!("app-{variant}.{ext}"));

    Some(BuildArtifact {
        path,
        filename,
        size_bytes,
        is_aab: target.is_aab(),
        module: module.to_string(),
        variant: variant.to_string(),
        duration_ms,
        signing_state,
    })
}

fn collect_artifacts(
    dir: &Path,
    ext: &str,
    depth: usize,
    out: &mut Vec<(SystemTime, u64, PathBuf)>,
) {
    if depth > 3 {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_artifacts(&path, ext, depth + 1, out);
        } else if path.is_file()
            && path.extension().and_then(|e| e.to_str()) == Some(ext)
            && let Ok(meta) = path.metadata()
        {
            let mtime = meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);
            out.push((mtime, meta.len(), path));
        }
    }
}

/// Discover any APK or AAB for `:app` (legacy helper kept for backwards compatibility).
pub fn discover_artifact(project_root: &Path, target: BuildTarget) -> Option<PathBuf> {
    discover_artifact_since(
        project_root,
        ":app",
        target,
        SystemTime::UNIX_EPOCH,
        0,
        SigningState::Unknown,
    )
    .map(|a| a.path)
}

#[cfg(test)]
#[allow(clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn parses_kotlin_and_java_diagnostics() {
        let kt = parse_gradle_diagnostic(
            "e: file:///src/MainActivity.kt:14:9 Unresolved reference: binding",
        )
        .expect("kotlin diagnostic");
        assert_eq!(kt.severity, DiagnosticSeverity::Error);
        assert_eq!(kt.file.as_deref(), Some("/src/MainActivity.kt"));
        assert_eq!(kt.line, Some(14));
        assert_eq!(kt.column, Some(9));

        let java = parse_gradle_diagnostic("MainActivity.java:22: warning: deprecated API")
            .expect("java diagnostic");
        assert_eq!(java.severity, DiagnosticSeverity::Warning);
        assert_eq!(java.line, Some(22));
    }

    #[test]
    fn qualifies_module_tasks_dynamically() {
        assert_eq!(
            qualify_module_task(":mobile", "assembleDebug"),
            ":mobile:assembleDebug"
        );
        assert_eq!(
            qualify_module_task("wear", "bundleRelease"),
            ":wear:bundleRelease"
        );
        assert_eq!(qualify_module_task(":app", ":custom:task"), ":custom:task");
    }

    #[test]
    fn classifies_common_android_build_errors() {
        assert_eq!(
            classify_build_error(
                "ERROR: JAVA_HOME is not set and no 'java' command could be found"
            ),
            BuildErrorKind::MissingJdk
        );
        assert_eq!(
            classify_build_error(
                "SDK location not found. Define a valid SDK location with ANDROID_HOME"
            ),
            BuildErrorKind::MissingAndroidSdk
        );
        assert_eq!(
            classify_build_error("AAPT: error: resource linking failed"),
            BuildErrorKind::ResourceLinkingError
        );
        assert_eq!(
            classify_build_error("Manifest merger failed with multiple errors"),
            BuildErrorKind::ManifestError
        );
        assert_eq!(
            classify_build_error("java.io.IOException: No space left on device"),
            BuildErrorKind::InsufficientDiskSpace
        );
        assert_eq!(
            classify_build_error("Keystore was tampered with, or password was incorrect"),
            BuildErrorKind::ReleaseSigningError
        );
    }

    #[test]
    fn discovers_fresh_artifact_and_rejects_empty_or_stale_files() {
        let dir = std::env::temp_dir().join(format!("df_bld_test_{}", Uuid::new_v4()));
        let out_dir = dir.join("mobile/build/outputs/apk/debug");
        std::fs::create_dir_all(&out_dir).expect("mkdir");

        // Empty file must be rejected
        let empty_apk = out_dir.join("mobile-debug.apk");
        std::fs::write(&empty_apk, b"").expect("write empty");
        assert!(
            discover_artifact_since(
                &dir,
                ":mobile",
                BuildTarget::DebugApk,
                SystemTime::now(),
                1200,
                SigningState::DebugSigned,
            )
            .is_none()
        );

        // Non-empty fresh file must be discovered
        std::fs::write(&empty_apk, b"fake-apk-bytes").expect("write apk");
        let found = discover_artifact_since(
            &dir,
            ":mobile",
            BuildTarget::DebugApk,
            SystemTime::now(),
            1200,
            SigningState::DebugSigned,
        )
        .expect("should find fresh apk");
        assert_eq!(found.module, ":mobile");
        assert_eq!(found.variant, "debug");
        assert!(!found.is_aab);
        assert!(found.size_bytes > 0);

        // Future threshold rejects stale artifact
        let future = SystemTime::now() + std::time::Duration::from_secs(60);
        assert!(
            discover_artifact_since(
                &dir,
                ":mobile",
                BuildTarget::DebugApk,
                future,
                1200,
                SigningState::DebugSigned,
            )
            .is_none()
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn detects_multi_module_android_application_and_signing_state() {
        let dir = std::env::temp_dir().join(format!("df_mod_test_{}", Uuid::new_v4()));
        let lib_dir = dir.join("core");
        let app_dir = dir.join("mobile");
        std::fs::create_dir_all(&lib_dir).expect("mkdir lib");
        std::fs::create_dir_all(&app_dir).expect("mkdir app");

        std::fs::write(
            lib_dir.join("build.gradle.kts"),
            "plugins { id(\"com.android.library\") }",
        )
        .expect("write lib");
        std::fs::write(
            app_dir.join("build.gradle.kts"),
            "plugins { id(\"com.android.application\") }\nandroid { }",
        )
        .expect("write app");

        let apps = discover_app_modules(&dir, &[":core".to_string(), ":mobile".to_string()]);
        assert_eq!(apps, vec![":mobile".to_string()]);
        assert_eq!(
            detect_release_signing(&dir, ":mobile"),
            SigningState::ReleaseMissing
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn reads_gradle_wrapper_version() {
        let dir = std::env::temp_dir().join(format!("df_wrap_test_{}", Uuid::new_v4()));
        let wrap_dir = dir.join("gradle/wrapper");
        std::fs::create_dir_all(&wrap_dir).expect("mkdir");
        std::fs::write(
            wrap_dir.join("gradle-wrapper.properties"),
            "distributionUrl=https\\://services.gradle.org/distributions/gradle-8.9-bin.zip\n",
        )
        .expect("write props");
        assert_eq!(read_gradle_wrapper_version(&dir).as_deref(), Some("8.9"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
