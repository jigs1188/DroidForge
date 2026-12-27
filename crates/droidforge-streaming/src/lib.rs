//! Screen streaming integration backed by official `scrcpy`.
//!
//! Design note: Because embedding an arbitrary native `scrcpy` SDL window reliably
//! inside GPUI across Windows, macOS, and Linux is not currently guaranteed,
//! DroidForge launches `scrcpy` as a managed separate window and tracks its full
//! process lifecycle per device serial.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use chrono::Utc;
use droidforge_domain::StreamingSession;
use droidforge_process::{ProcessRunner, ProcessSpec};
use droidforge_util::{find_in_path, is_executable_file};
use thiserror::Error;
use tokio::process::Command;
use tokio_util::sync::CancellationToken;
use tracing::{info, warn};
use uuid::Uuid;

#[derive(Debug, Error)]
pub enum StreamingError {
    #[error(
        "scrcpy executable was not found in override or PATH. Install scrcpy (https://github.com/Genymobile/scrcpy) to enable Live Studio."
    )]
    ScrcpyNotFound,
    #[error("a scrcpy session is already running for device '{0}'")]
    AlreadyStreaming(String),
    #[error("no active scrcpy session found for '{0}'")]
    SessionNotFound(String),
    #[error("failed to launch scrcpy process: {0}")]
    Spawn(#[from] std::io::Error),
    #[error("session lock poisoned")]
    LockPoisoned,
}

/// Locate the official `scrcpy` binary without hardcoding platform paths.
pub fn discover_scrcpy_executable(override_path: Option<&Path>) -> Option<PathBuf> {
    if let Some(path) = override_path
        && is_executable_file(path)
    {
        return Some(path.to_path_buf());
    }
    find_in_path("scrcpy")
}

/// Parse the version string from `scrcpy --version` output.
pub fn parse_scrcpy_version(stdout: &str) -> Option<String> {
    for line in stdout.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("scrcpy ") {
            let ver = rest.split_whitespace().next()?;
            return Some(ver.to_string());
        }
    }
    None
}

/// Trait for managing `scrcpy` mirroring sessions.
#[async_trait]
pub trait ScreenStreamer: Send + Sync + std::fmt::Debug {
    async fn probe_version(&self, cancel: CancellationToken) -> Option<String>;
    async fn start_session(&self, device_serial: &str) -> Result<StreamingSession, StreamingError>;
    async fn stop_session(&self, device_serial: &str) -> Result<(), StreamingError>;
    async fn stop_all(&self);
    fn active_sessions(&self) -> Vec<StreamingSession>;
}

#[derive(Debug)]
struct RunningSession {
    info: StreamingSession,
    cancel: CancellationToken,
}

/// Production `scrcpy` session manager launching separate native windows per device.
#[derive(Debug, Clone)]
pub struct ScrcpyManager {
    override_path: Option<PathBuf>,
    runner: Arc<dyn ProcessRunner>,
    sessions: Arc<Mutex<HashMap<String, RunningSession>>>,
}

impl ScrcpyManager {
    pub fn new(override_path: Option<PathBuf>, runner: Arc<dyn ProcessRunner>) -> Self {
        Self {
            override_path,
            runner,
            sessions: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    fn resolve_exe(&self) -> Result<PathBuf, StreamingError> {
        discover_scrcpy_executable(self.override_path.as_deref())
            .ok_or(StreamingError::ScrcpyNotFound)
    }
}

#[async_trait]
impl ScreenStreamer for ScrcpyManager {
    async fn probe_version(&self, cancel: CancellationToken) -> Option<String> {
        let exe = self.resolve_exe().ok()?;
        let spec = ProcessSpec::new(exe)
            .arg("--version")
            .timeout(Some(Duration::from_secs(8)));
        let output = self.runner.run(spec, cancel).await.ok()?;
        if !output.success {
            return None;
        }
        parse_scrcpy_version(&output.stdout)
    }

    async fn start_session(&self, device_serial: &str) -> Result<StreamingSession, StreamingError> {
        let clean_serial = device_serial.trim();
        if clean_serial.is_empty()
            || clean_serial.starts_with('-')
            || clean_serial
                .chars()
                .any(|c| c.is_whitespace() || c.is_control())
        {
            return Err(StreamingError::SessionNotFound(device_serial.to_string()));
        }
        let exe = self.resolve_exe()?;
        {
            let guard = self
                .sessions
                .lock()
                .map_err(|_| StreamingError::LockPoisoned)?;
            if guard.contains_key(clean_serial) {
                return Err(StreamingError::AlreadyStreaming(clean_serial.to_string()));
            }
        }

        let version = self.probe_version(CancellationToken::new()).await;
        let mut cmd = Command::new(&exe);
        cmd.args([
            "-s",
            clean_serial,
            "--window-title",
            &format!("DroidForge Live Studio — {clean_serial}"),
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true);

        let mut child = cmd.spawn()?;
        let cancel = CancellationToken::new();
        let session = StreamingSession {
            id: Uuid::new_v4(),
            device_serial: device_serial.to_string(),
            scrcpy_version: version,
            started_at: Utc::now(),
            is_active: true,
        };

        {
            let mut guard = self
                .sessions
                .lock()
                .map_err(|_| StreamingError::LockPoisoned)?;
            guard.insert(
                device_serial.to_string(),
                RunningSession {
                    info: session.clone(),
                    cancel: cancel.clone(),
                },
            );
        }

        let sessions_ref = Arc::clone(&self.sessions);
        let serial_owned = device_serial.to_string();
        tokio::spawn(async move {
            tokio::select! {
                _ = cancel.cancelled() => {
                    info!(serial = %serial_owned, "stopping scrcpy session");
                    let _ = child.kill().await;
                    let _ = child.wait().await;
                }
                status = child.wait() => {
                    match status {
                        Ok(s) => info!(serial = %serial_owned, code = ?s.code(), "scrcpy exited"),
                        Err(e) => warn!(serial = %serial_owned, error = %e, "scrcpy wait error"),
                    }
                }
            }
            if let Ok(mut guard) = sessions_ref.lock() {
                guard.remove(&serial_owned);
            }
        });

        Ok(session)
    }

    async fn stop_session(&self, device_serial: &str) -> Result<(), StreamingError> {
        let cancel = {
            let mut guard = self
                .sessions
                .lock()
                .map_err(|_| StreamingError::LockPoisoned)?;
            guard
                .remove(device_serial)
                .map(|s| s.cancel)
                .ok_or_else(|| StreamingError::SessionNotFound(device_serial.to_string()))?
        };
        cancel.cancel();
        Ok(())
    }

    async fn stop_all(&self) {
        let tokens: Vec<CancellationToken> = {
            let Ok(mut guard) = self.sessions.lock() else {
                return;
            };
            guard.drain().map(|(_, s)| s.cancel).collect()
        };
        for token in tokens {
            token.cancel();
        }
    }

    fn active_sessions(&self) -> Vec<StreamingSession> {
        let Ok(guard) = self.sessions.lock() else {
            return Vec::new();
        };
        guard.values().map(|s| s.info.clone()).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_scrcpy_version_output() {
        let sample = "scrcpy 3.1 <https://github.com/Genymobile/scrcpy>\n";
        assert_eq!(parse_scrcpy_version(sample).as_deref(), Some("3.1"));
    }
}
