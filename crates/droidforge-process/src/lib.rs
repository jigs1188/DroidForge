//! Asynchronous process execution service for DroidForge.
//!
//! Guarantees:
//! - Explicit executable path and argument arrays (never shell string interpolation).
//! - Explicit working directory and environment overrides.
//! - Streaming stdout and stderr over bounded channels.
//! - Cancellation via `CancellationToken`, timeouts, and `kill_on_drop(true)` cleanup.
//! - Structured errors and a `MockProcessRunner` for unit testing.

pub mod terminal;

use std::collections::HashMap;
use std::path::PathBuf;
use std::process::Stdio;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use async_trait::async_trait;
use thiserror::Error;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;
use tracing::{debug, instrument, warn};

/// Default timeout for short tooling probes such as `adb version`.
pub const DEFAULT_PROBE_TIMEOUT: Duration = Duration::from_secs(15);

/// Default bounded capacity for stdout/stderr streaming channels.
pub const DEFAULT_STREAM_CAPACITY: usize = 512;

/// Structured specification for spawning a child process without a shell.
#[derive(Debug, Clone)]
pub struct ProcessSpec {
    pub program: PathBuf,
    pub args: Vec<String>,
    pub working_dir: Option<PathBuf>,
    pub env: HashMap<String, String>,
    pub timeout: Option<Duration>,
    pub clear_env: bool,
}

impl ProcessSpec {
    pub fn new(program: impl Into<PathBuf>) -> Self {
        Self {
            program: program.into(),
            args: Vec::new(),
            working_dir: None,
            env: HashMap::new(),
            timeout: Some(DEFAULT_PROBE_TIMEOUT),
            clear_env: false,
        }
    }

    pub fn arg(mut self, arg: impl Into<String>) -> Self {
        self.args.push(arg.into());
        self
    }

    pub fn args<I, S>(mut self, args: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.args.extend(args.into_iter().map(Into::into));
        self
    }

    pub fn working_dir(mut self, dir: impl Into<PathBuf>) -> Self {
        self.working_dir = Some(dir.into());
        self
    }

    pub fn env(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.env.insert(key.into(), value.into());
        self
    }

    pub fn timeout(mut self, timeout: Option<Duration>) -> Self {
        self.timeout = timeout;
        self
    }
}

/// Which output stream emitted a line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StreamKind {
    Stdout,
    Stderr,
}

/// A single line streamed from a running child process.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcessStreamLine {
    pub kind: StreamKind,
    pub line: String,
}

/// Collected outcome of a completed process execution.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcessOutput {
    pub exit_code: Option<i32>,
    pub success: bool,
    pub stdout: String,
    pub stderr: String,
    pub duration: Duration,
}

/// Structured errors returned by the process runner.
#[derive(Debug, Error)]
pub enum ProcessError {
    #[error("failed to spawn executable '{program}': {source}")]
    Spawn {
        program: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("I/O error while reading output of '{program}': {source}")]
    Io {
        program: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("process '{program}' timed out after {timeout:?}")]
    TimedOut { program: PathBuf, timeout: Duration },
    #[error("process '{program}' was cancelled")]
    Cancelled { program: PathBuf },
    #[error("mock process runner had no stub matching '{program}' with args {args:?}")]
    UnmatchedMock { program: PathBuf, args: Vec<String> },
}

/// Abstraction for executing external processes asynchronously.
#[async_trait]
pub trait ProcessRunner: Send + Sync + std::fmt::Debug {
    /// Execute a process, collect its full stdout/stderr, and respect cancellation and timeout.
    async fn run(
        &self,
        spec: ProcessSpec,
        cancel: CancellationToken,
    ) -> Result<ProcessOutput, ProcessError>;

    /// Execute a process while streaming stdout/stderr lines through a bounded channel.
    async fn run_streaming(
        &self,
        spec: ProcessSpec,
        stream_tx: mpsc::Sender<ProcessStreamLine>,
        cancel: CancellationToken,
    ) -> Result<ProcessOutput, ProcessError>;
}

/// Production process runner backed by `tokio::process::Command`.
#[derive(Debug, Default, Clone)]
pub struct TokioProcessRunner;

impl TokioProcessRunner {
    pub fn new() -> Self {
        Self
    }

    fn build_command(spec: &ProcessSpec) -> Command {
        let mut cmd = Command::new(&spec.program);
        cmd.args(&spec.args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);

        if let Some(dir) = &spec.working_dir {
            cmd.current_dir(dir);
        }
        if spec.clear_env {
            cmd.env_clear();
        }
        if !spec.env.is_empty() {
            cmd.envs(&spec.env);
        }

        #[cfg(windows)]
        {
            // CREATE_NO_WINDOW prevents flashing console windows for background ADB/Gradle calls.
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }

        cmd
    }

    async fn execute_internal(
        &self,
        spec: ProcessSpec,
        stream_tx: Option<mpsc::Sender<ProcessStreamLine>>,
        cancel: CancellationToken,
    ) -> Result<ProcessOutput, ProcessError> {
        let started = Instant::now();
        let program = spec.program.clone();
        let mut child = Self::build_command(&spec)
            .spawn()
            .map_err(|source| ProcessError::Spawn {
                program: program.clone(),
                source,
            })?;

        let stdout_handle = child.stdout.take().map(|stdout| {
            let tx = stream_tx.clone();
            tokio::spawn(async move {
                let mut reader = BufReader::new(stdout).lines();
                let mut buf = String::new();
                while let Ok(Some(line)) = reader.next_line().await {
                    if let Some(tx) = &tx {
                        let _ = tx
                            .send(ProcessStreamLine {
                                kind: StreamKind::Stdout,
                                line: line.clone(),
                            })
                            .await;
                    }
                    buf.push_str(&line);
                    buf.push('\n');
                }
                buf
            })
        });

        let stderr_handle = child.stderr.take().map(|stderr| {
            let tx = stream_tx;
            tokio::spawn(async move {
                let mut reader = BufReader::new(stderr).lines();
                let mut buf = String::new();
                while let Ok(Some(line)) = reader.next_line().await {
                    if let Some(tx) = &tx {
                        let _ = tx
                            .send(ProcessStreamLine {
                                kind: StreamKind::Stderr,
                                line: line.clone(),
                            })
                            .await;
                    }
                    buf.push_str(&line);
                    buf.push('\n');
                }
                buf
            })
        });

        let wait_result = match spec.timeout {
            Some(timeout) => {
                tokio::select! {
                    biased;
                    _ = cancel.cancelled() => {
                        warn!(program = %program.display(), "cancelling child process");
                        let _ = child.kill().await;
                        let _ = child.wait().await;
                        return Err(ProcessError::Cancelled { program });
                    }
                    res = tokio::time::timeout(timeout, child.wait()) => {
                        match res {
                            Ok(status_res) => status_res,
                            Err(_) => {
                                warn!(program = %program.display(), ?timeout, "killing timed-out child process");
                                let _ = child.kill().await;
                                let _ = child.wait().await;
                                return Err(ProcessError::TimedOut { program, timeout });
                            }
                        }
                    }
                }
            }
            None => {
                tokio::select! {
                    biased;
                    _ = cancel.cancelled() => {
                        warn!(program = %program.display(), "cancelling child process");
                        let _ = child.kill().await;
                        let _ = child.wait().await;
                        return Err(ProcessError::Cancelled { program });
                    }
                    status_res = child.wait() => status_res,
                }
            }
        };

        let status = wait_result.map_err(|source| ProcessError::Io {
            program: program.clone(),
            source,
        })?;

        let stdout = match stdout_handle {
            Some(handle) => handle.await.unwrap_or_default(),
            None => String::new(),
        };
        let stderr = match stderr_handle {
            Some(handle) => handle.await.unwrap_or_default(),
            None => String::new(),
        };

        debug!(
            program = %program.display(),
            exit_code = ?status.code(),
            duration_ms = started.elapsed().as_millis(),
            "process exited"
        );

        Ok(ProcessOutput {
            exit_code: status.code(),
            success: status.success(),
            stdout,
            stderr,
            duration: started.elapsed(),
        })
    }
}

#[async_trait]
impl ProcessRunner for TokioProcessRunner {
    #[instrument(skip(self, cancel), fields(program = %spec.program.display(), args = ?spec.args))]
    async fn run(
        &self,
        spec: ProcessSpec,
        cancel: CancellationToken,
    ) -> Result<ProcessOutput, ProcessError> {
        self.execute_internal(spec, None, cancel).await
    }

    #[instrument(skip(self, stream_tx, cancel), fields(program = %spec.program.display(), args = ?spec.args))]
    async fn run_streaming(
        &self,
        spec: ProcessSpec,
        stream_tx: mpsc::Sender<ProcessStreamLine>,
        cancel: CancellationToken,
    ) -> Result<ProcessOutput, ProcessError> {
        self.execute_internal(spec, Some(stream_tx), cancel).await
    }
}

/// Canned response used by [`MockProcessRunner`] in tests.
#[derive(Debug, Clone)]
pub struct MockProcessStub {
    pub args_match: Vec<String>,
    pub output: ProcessOutput,
}

/// Deterministic mock process runner that never spawns OS processes.
#[derive(Debug, Default, Clone)]
pub struct MockProcessRunner {
    stubs: Arc<Mutex<Vec<MockProcessStub>>>,
}

impl MockProcessRunner {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_stub(self, args: &[&str], stdout: &str, stderr: &str, exit_code: i32) -> Self {
        let stub = MockProcessStub {
            args_match: args.iter().map(|s| (*s).to_string()).collect(),
            output: ProcessOutput {
                exit_code: Some(exit_code),
                success: exit_code == 0,
                stdout: stdout.to_string(),
                stderr: stderr.to_string(),
                duration: Duration::from_millis(1),
            },
        };
        if let Ok(mut guard) = self.stubs.lock() {
            guard.push(stub);
        }
        self
    }

    fn find_stub(&self, spec: &ProcessSpec) -> Result<ProcessOutput, ProcessError> {
        let guard = self
            .stubs
            .lock()
            .map_err(|_| ProcessError::UnmatchedMock {
                program: spec.program.clone(),
                args: spec.args.clone(),
            })?;
        guard
            .iter()
            .find(|stub| stub.args_match == spec.args)
            .map(|stub| stub.output.clone())
            .ok_or_else(|| ProcessError::UnmatchedMock {
                program: spec.program.clone(),
                args: spec.args.clone(),
            })
    }
}

#[async_trait]
impl ProcessRunner for MockProcessRunner {
    async fn run(
        &self,
        spec: ProcessSpec,
        cancel: CancellationToken,
    ) -> Result<ProcessOutput, ProcessError> {
        if cancel.is_cancelled() {
            return Err(ProcessError::Cancelled {
                program: spec.program,
            });
        }
        self.find_stub(&spec)
    }

    async fn run_streaming(
        &self,
        spec: ProcessSpec,
        stream_tx: mpsc::Sender<ProcessStreamLine>,
        cancel: CancellationToken,
    ) -> Result<ProcessOutput, ProcessError> {
        let output = self.run(spec, cancel).await?;
        for line in output.stdout.lines() {
            let _ = stream_tx
                .send(ProcessStreamLine {
                    kind: StreamKind::Stdout,
                    line: line.to_string(),
                })
                .await;
        }
        for line in output.stderr.lines() {
            let _ = stream_tx
                .send(ProcessStreamLine {
                    kind: StreamKind::Stderr,
                    line: line.to_string(),
                })
                .await;
        }
        Ok(output)
    }
}

#[cfg(test)]
#[allow(clippy::expect_used)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn mock_runner_streams_stdout_and_stderr() {
        let runner = MockProcessRunner::new().with_stub(&["version"], "line1\nline2\n", "warn1\n", 0);
        let (tx, mut rx) = mpsc::channel(16);
        let spec = ProcessSpec::new("adb").arg("version");
        let output = runner
            .run_streaming(spec, tx, CancellationToken::new())
            .await
            .expect("stub should succeed");
        assert!(output.success);

        let mut lines = Vec::new();
        while let Ok(line) = rx.try_recv() {
            lines.push(line);
        }
        assert_eq!(lines.len(), 3);
        assert_eq!(lines[0].kind, StreamKind::Stdout);
        assert_eq!(lines[2].kind, StreamKind::Stderr);
    }

    #[tokio::test]
    async fn mock_runner_respects_cancellation() {
        let runner = MockProcessRunner::new().with_stub(&["devices"], "", "", 0);
        let token = CancellationToken::new();
        token.cancel();
        let err = runner
            .run(ProcessSpec::new("adb").arg("devices"), token)
            .await
            .expect_err("cancelled token must fail");
        assert!(matches!(err, ProcessError::Cancelled { .. }));
    }
}
