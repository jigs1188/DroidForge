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
use droidforge_projects::resolve_gradle_root;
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
    #[error("Gradle process failed (exit code {code:?}): {detail}")]
    CommandFailed { code: Option<i32>, detail: String },
    #[error("operation blocked: {0}")]
    OperationBusy(String),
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

    async fn run_task_with_java_home(
        &self,
        project: &Project,
        task: &str,
        target: BuildTarget,
        java_home: Option<&Path>,
        stream_tx: mpsc::Sender<ProcessStreamLine>,
        cancel: CancellationToken,
    ) -> Result<BuildRecord, BuildError> {
        let _ = java_home;
        self.run_task(project, task, target, stream_tx, cancel)
            .await
    }

    async fn stop_daemons(
        &self,
        project: &Project,
        cancel: CancellationToken,
    ) -> Result<String, BuildError>;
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
        self.run_task_with_java_home(project, task, target, None, stream_tx, cancel)
            .await
    }

    async fn run_task_with_java_home(
        &self,
        project: &Project,
        task: &str,
        target: BuildTarget,
        java_home: Option<&Path>,
        stream_tx: mpsc::Sender<ProcessStreamLine>,
        cancel: CancellationToken,
    ) -> Result<BuildRecord, BuildError> {
        let mut spec = plan_gradle_task(project, task)?;
        if let Some(jdk) = java_home {
            spec = spec.env("JAVA_HOME", jdk.display().to_string());
        }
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

    async fn stop_daemons(
        &self,
        project: &Project,
        cancel: CancellationToken,
    ) -> Result<String, BuildError> {
        let spec = plan_stop_gradle_daemons(project)?;
        let output = self.runner.run(spec, cancel).await?;
        if !output.success {
            let detail = output
                .stderr
                .lines()
                .chain(output.stdout.lines())
                .map(str::trim)
                .find(|l| !l.is_empty())
                .unwrap_or("Gradle wrapper exited unsuccessfully")
                .to_string();
            return Err(BuildError::CommandFailed {
                code: output.exit_code,
                detail,
            });
        }

        let summary = output
            .stdout
            .lines()
            .chain(output.stderr.lines())
            .map(str::trim)
            .find(|l| !l.is_empty())
            .unwrap_or("Gradle Daemon(s) stopped.")
            .to_string();
        Ok(summary)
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

    let gradle_root = resolve_gradle_root(&project.root_path);
    let wrapper = project
        .gradle_wrapper_path
        .as_ref()
        .ok_or_else(|| BuildError::MissingGradleWrapper(project.name.clone()))?;

    Ok(ProcessSpec::new(wrapper)
        .working_dir(gradle_root)
        .arg(trimmed)
        .arg("--console=plain")
        .timeout(None))
}

/// Plan the explicit `ProcessSpec` for invoking `<wrapper> --stop` in the Gradle root.
pub fn plan_stop_gradle_daemons(project: &Project) -> Result<ProcessSpec, BuildError> {
    let gradle_root = resolve_gradle_root(&project.root_path);
    let wrapper = project
        .gradle_wrapper_path
        .as_ref()
        .ok_or_else(|| BuildError::MissingGradleWrapper(project.name.clone()))?;

    Ok(ProcessSpec::new(wrapper)
        .working_dir(gradle_root)
        .arg("--stop")
        .timeout(Some(std::time::Duration::from_secs(30))))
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
    let gradle_root = resolve_gradle_root(project_root);
    let subdir = match target {
        BuildTarget::DebugApk => ("app/build/outputs/apk/debug", "apk"),
        BuildTarget::ReleaseApk => ("app/build/outputs/apk/release", "apk"),
        BuildTarget::ReleaseAab => ("app/build/outputs/bundle/release", "aab"),
    };
    let search_dir = gradle_root.join(subdir.0);
    let ext = subdir.1;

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

    #[derive(Debug, Default)]
    struct SpyRunner {
        specs: std::sync::Mutex<Vec<ProcessSpec>>,
        inner: droidforge_process::MockProcessRunner,
    }

    impl SpyRunner {
        fn new(inner: droidforge_process::MockProcessRunner) -> Self {
            Self {
                specs: std::sync::Mutex::new(Vec::new()),
                inner,
            }
        }

        fn recorded(&self) -> Vec<ProcessSpec> {
            self.specs.lock().expect("spy lock").clone()
        }
    }

    #[async_trait]
    impl ProcessRunner for SpyRunner {
        async fn run(
            &self,
            spec: ProcessSpec,
            cancel: CancellationToken,
        ) -> Result<droidforge_process::ProcessOutput, ProcessError> {
            self.specs.lock().expect("spy lock").push(spec.clone());
            self.inner.run(spec, cancel).await
        }

        async fn run_streaming(
            &self,
            spec: ProcessSpec,
            stream_tx: mpsc::Sender<ProcessStreamLine>,
            cancel: CancellationToken,
        ) -> Result<droidforge_process::ProcessOutput, ProcessError> {
            self.specs.lock().expect("spy lock").push(spec.clone());
            self.inner.run_streaming(spec, stream_tx, cancel).await
        }
    }

    fn sample_project(root: &str, wrapper: Option<&str>) -> Project {
        Project {
            id: Uuid::new_v4(),
            name: "SkyDive".to_string(),
            root_path: PathBuf::from(root),
            gradle_wrapper_path: wrapper.map(PathBuf::from),
            language: droidforge_domain::ProjectLanguage::Kotlin,
            application_id: Some("ai.valen.openskydive".to_string()),
            compile_sdk: Some(35),
            min_sdk: Some(26),
            target_sdk: Some(35),
            modules: vec![":app".to_string()],
            last_opened_at: Utc::now(),
            is_android_project: true,
        }
    }

    #[tokio::test]
    async fn stop_daemons_invokes_windows_wrapper_with_stop_and_working_dir() {
        let spy = Arc::new(SpyRunner::new(
            droidforge_process::MockProcessRunner::new().with_stub(
                &["--stop"],
                "Stopping Daemon(s)\n1 Daemon stopped\n",
                "",
                0,
            ),
        ));
        let engine = GradleBuildEngine::new(spy.clone());
        let project = sample_project(
            "D:\\Projects\\SkyDive",
            Some("D:\\Projects\\SkyDive\\gradlew.bat"),
        );

        let msg = engine
            .stop_daemons(&project, CancellationToken::new())
            .await
            .expect("stop should succeed");
        assert!(msg.contains("Stopping Daemon"));

        let specs = spy.recorded();
        assert_eq!(specs.len(), 1);
        assert_eq!(
            specs[0].program,
            PathBuf::from("D:\\Projects\\SkyDive\\gradlew.bat")
        );
        assert_eq!(specs[0].args, vec!["--stop".to_string()]);
        assert_eq!(
            specs[0].working_dir.as_deref(),
            Some(Path::new("D:\\Projects\\SkyDive"))
        );
    }

    #[tokio::test]
    async fn stop_daemons_invokes_unix_wrapper_with_stop_and_working_dir() {
        let spy = Arc::new(SpyRunner::new(
            droidforge_process::MockProcessRunner::new().with_stub(
                &["--stop"],
                "No Gradle daemons are running.\n",
                "",
                0,
            ),
        ));
        let engine = GradleBuildEngine::new(spy.clone());
        let project = sample_project("/home/dev/skydive", Some("/home/dev/skydive/gradlew"));

        let msg = engine
            .stop_daemons(&project, CancellationToken::new())
            .await
            .expect("stop should succeed on unix wrapper");
        assert!(msg.contains("No Gradle daemons"));

        let specs = spy.recorded();
        assert_eq!(specs.len(), 1);
        assert_eq!(specs[0].program, PathBuf::from("/home/dev/skydive/gradlew"));
        assert_eq!(specs[0].args, vec!["--stop".to_string()]);
        assert_eq!(
            specs[0].working_dir.as_deref(),
            Some(Path::new("/home/dev/skydive"))
        );
    }

    #[tokio::test]
    async fn stop_daemons_fails_when_wrapper_missing() {
        let spy = Arc::new(SpyRunner::new(droidforge_process::MockProcessRunner::new()));
        let engine = GradleBuildEngine::new(spy.clone());
        let project = sample_project("/home/dev/skydive", None);

        let err = engine
            .stop_daemons(&project, CancellationToken::new())
            .await
            .expect_err("missing wrapper must fail");
        assert!(matches!(err, BuildError::MissingGradleWrapper(_)));
        assert!(spy.recorded().is_empty());
    }

    #[tokio::test]
    async fn stop_daemons_reports_process_failure() {
        let spy = Arc::new(SpyRunner::new(
            droidforge_process::MockProcessRunner::new().with_stub(
                &["--stop"],
                "",
                "FAILURE: Could not connect to daemon",
                1,
            ),
        ));
        let engine = GradleBuildEngine::new(spy);
        let project = sample_project("/home/dev/skydive", Some("/home/dev/skydive/gradlew"));

        let err = engine
            .stop_daemons(&project, CancellationToken::new())
            .await
            .expect_err("non-zero exit must error");
        assert!(matches!(
            err,
            BuildError::CommandFailed { code: Some(1), .. }
        ));
        assert!(err.to_string().contains("Could not connect to daemon"));
    }
}
