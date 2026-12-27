//! Gradle Wrapper build engine with real-time output streaming, cancellation,
//! compiler diagnostic parsing, and APK/AAB artifact discovery.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use async_trait::async_trait;
use chrono::Utc;
use droidforge_domain::{
    BuildDiagnostic, BuildRecord, BuildStatus, BuildTarget, DiagnosticSeverity, Project,
};
use droidforge_process::{ProcessError, ProcessRunner, ProcessSpec, ProcessStreamLine};
use thiserror::Error;
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

#[derive(Debug, Error)]
pub enum BuildError {
    #[error("project '{0}' does not contain a Gradle Wrapper (gradlew / gradlew.bat)")]
    MissingGradleWrapper(String),
    #[error(
        "invalid Gradle task '{0}': task names cannot be empty, contain whitespace/control chars, or start with '-'"
    )]
    InvalidTask(String),
    #[error("build process error: {0}")]
    Process(#[from] ProcessError),
    #[error("build cancelled")]
    Cancelled,
}

/// Trait implemented by Gradle Wrapper build runners.
#[async_trait]
pub trait BuildEngine: Send + Sync + std::fmt::Debug {
    async fn run_task(
        &self,
        project: &Project,
        task: &str,
        target: BuildTarget,
        stream_tx: mpsc::Sender<ProcessStreamLine>,
        cancel: CancellationToken,
    ) -> Result<BuildRecord, BuildError>;
}

/// Real build engine executing the project's Gradle Wrapper through [`ProcessRunner`].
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
        let spec = plan_gradle_task(project, task)?;
        let started_at = Utc::now();
        let timer = Instant::now();
        let id = Uuid::new_v4();

        match self.runner.run_streaming(spec, stream_tx, cancel).await {
            Ok(output) => {
                let duration_ms = timer.elapsed().as_millis() as u64;
                if output.success {
                    let artifact_path = discover_artifact(&project.root_path, target);
                    Ok(BuildRecord {
                        id,
                        project_id: project.id,
                        project_name: project.name.clone(),
                        target,
                        status: BuildStatus::Succeeded,
                        started_at,
                        duration_ms: Some(duration_ms),
                        artifact_path,
                        error_summary: None,
                    })
                } else {
                    let summary = output
                        .stderr
                        .lines()
                        .chain(output.stdout.lines())
                        .find(|l| {
                            l.contains("FAILURE:") || l.starts_with("e: ") || l.contains("error:")
                        })
                        .map(|l| l.trim().to_string())
                        .or_else(|| {
                            Some(format!("Gradle exited with code {:?}", output.exit_code))
                        });
                    Ok(BuildRecord {
                        id,
                        project_id: project.id,
                        project_name: project.name.clone(),
                        target,
                        status: BuildStatus::Failed,
                        started_at,
                        duration_ms: Some(duration_ms),
                        artifact_path: None,
                        error_summary: summary,
                    })
                }
            }
            Err(ProcessError::Cancelled { .. }) => Ok(BuildRecord {
                id,
                project_id: project.id,
                project_name: project.name.clone(),
                target,
                status: BuildStatus::Cancelled,
                started_at,
                duration_ms: Some(timer.elapsed().as_millis() as u64),
                artifact_path: None,
                error_summary: Some("Build cancelled by user".to_string()),
            }),
            Err(err) => Err(BuildError::Process(err)),
        }
    }
}

/// Plan the explicit `ProcessSpec` for invoking a Gradle Wrapper task.
pub fn plan_gradle_task(project: &Project, task: &str) -> Result<ProcessSpec, BuildError> {
    let trimmed = task.trim();
    if trimmed.is_empty()
        || trimmed.starts_with('-')
        || trimmed.chars().any(|c| c.is_whitespace() || c.is_control())
    {
        return Err(BuildError::InvalidTask(trimmed.to_string()));
    }

    let wrapper = project
        .gradle_wrapper_path
        .as_ref()
        .ok_or_else(|| BuildError::MissingGradleWrapper(project.name.clone()))?;

    Ok(ProcessSpec::new(wrapper)
        .working_dir(&project.root_path)
        .arg(trimmed)
        .arg("--console=plain")
        .timeout(None))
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
    // Kotlin format: file:///path/MainActivity.kt:12:5 Unresolved reference: foo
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

/// Discover the newest generated APK or AAB matching `target`.
pub fn discover_artifact(project_root: &Path, target: BuildTarget) -> Option<PathBuf> {
    let (search_dir, ext) = match target {
        BuildTarget::DebugApk => (project_root.join("app/build/outputs/apk/debug"), "apk"),
        BuildTarget::ReleaseApk => (project_root.join("app/build/outputs/apk/release"), "apk"),
        BuildTarget::ReleaseAab => (project_root.join("app/build/outputs/bundle/release"), "aab"),
    };

    let entries = std::fs::read_dir(search_dir).ok()?;
    let mut matches: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_file() && p.extension().and_then(|e| e.to_str()) == Some(ext))
        .collect();
    matches.sort();
    matches.into_iter().next()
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
    fn rejects_flag_and_shell_injection_in_gradle_tasks() {
        let project = Project {
            id: Uuid::new_v4(),
            name: "Demo".to_string(),
            root_path: PathBuf::from("."),
            gradle_wrapper_path: Some(PathBuf::from("./gradlew")),
            language: droidforge_domain::ProjectLanguage::Kotlin,
            application_id: None,
            compile_sdk: None,
            min_sdk: None,
            target_sdk: None,
            modules: vec![],
            last_opened_at: Utc::now(),
            is_android_project: true,
        };
        assert!(plan_gradle_task(&project, "assembleDebug").is_ok());
        assert!(plan_gradle_task(&project, ":app:testDebugUnitTest").is_ok());
        assert!(matches!(
            plan_gradle_task(&project, "--init-script=/tmp/evil.gradle"),
            Err(BuildError::InvalidTask(_))
        ));
        assert!(matches!(
            plan_gradle_task(&project, "assembleDebug && calc"),
            Err(BuildError::InvalidTask(_))
        ));
    }
}
