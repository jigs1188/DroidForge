//! Cross-platform PTY terminal session manager backed by `portable-pty`.
//!
//! Spawns a real OS shell (PowerShell on Windows, `$SHELL` or `/bin/sh` on Linux/macOS).
//! Note: `portable-pty` 0.9.0 on crates.io has a known inverted `Result` on
//! `WinChildKiller::kill` (wezterm/wezterm#8338). On Windows, `kill()` also
//! runs `taskkill /PID <pid> /T /F` against the captured child PID as a fallback
//! to guarantee the full PowerShell process tree is terminated on Stop/shutdown.

use std::io::{Read, Write};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::thread;

use portable_pty::{CommandBuilder, MasterPty, PtySize, native_pty_system};
use thiserror::Error;
use tokio::sync::mpsc;
use tracing::{debug, info};

#[derive(Debug, Error)]
pub enum TerminalError {
    #[error("failed to open PTY: {0}")]
    OpenPty(String),
    #[error("failed to spawn shell '{shell}': {reason}")]
    SpawnShell { shell: String, reason: String },
    #[error("failed to resize PTY: {0}")]
    Resize(String),
    #[error("failed to write to PTY: {0}")]
    Write(#[from] std::io::Error),
    #[error("terminal state lock poisoned")]
    LockPoisoned,
}

/// Detect the default interactive shell for the current operating system.
pub fn default_shell() -> String {
    #[cfg(windows)]
    {
        if let Ok(explicit) = std::env::var("DROIDFORGE_SHELL")
            && !explicit.trim().is_empty()
        {
            return explicit;
        }
        "powershell.exe".to_string()
    }
    #[cfg(not(windows))]
    {
        std::env::var("SHELL")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| "/bin/sh".to_string())
    }
}

/// Handle to a live PTY shell session.
pub struct PtyTerminalSession {
    shell: String,
    child_pid: Option<u32>,
    master: Arc<Mutex<Box<dyn MasterPty + Send>>>,
    writer: Arc<Mutex<Box<dyn Write + Send>>>,
    killer: Arc<Mutex<Box<dyn portable_pty::ChildKiller + Send + Sync>>>,
}

impl std::fmt::Debug for PtyTerminalSession {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PtyTerminalSession")
            .field("shell", &self.shell)
            .field("child_pid", &self.child_pid)
            .finish_non_exhaustive()
    }
}

impl PtyTerminalSession {
    /// Spawn a new interactive shell bound to `working_dir`.
    /// Streams raw output chunks over the bounded `output_tx` channel.
    pub fn spawn(
        working_dir: Option<&Path>,
        cols: u16,
        rows: u16,
        output_tx: mpsc::Sender<String>,
    ) -> Result<Self, TerminalError> {
        let shell = default_shell();
        let pty_system = native_pty_system();
        let pair = pty_system
            .openpty(PtySize {
                rows: rows.max(8),
                cols: cols.max(20),
                pixel_width: 0,
                pixel_height: 0,
            })
            .map_err(|e| TerminalError::OpenPty(e.to_string()))?;

        let mut cmd = CommandBuilder::new(&shell);
        if cfg!(windows) && shell.to_lowercase().contains("powershell") {
            cmd.arg("-NoLogo");
        }
        if let Some(dir) = working_dir
            && dir.is_dir()
        {
            cmd.cwd(dir);
        }

        let child = pair
            .slave
            .spawn_command(cmd)
            .map_err(|e| TerminalError::SpawnShell {
                shell: shell.clone(),
                reason: e.to_string(),
            })?;
        let child_pid = child.process_id();
        let killer = child.clone_killer();
        let mut reader = pair
            .master
            .try_clone_reader()
            .map_err(|e| TerminalError::OpenPty(e.to_string()))?;
        let writer = pair
            .master
            .take_writer()
            .map_err(|e| TerminalError::OpenPty(e.to_string()))?;

        info!(shell = %shell, pid = ?child_pid, cols, rows, "spawned PTY terminal session");

        thread::Builder::new()
            .name("droidforge-pty-reader".to_string())
            .spawn(move || {
                let mut buf = [0u8; 4096];
                loop {
                    match reader.read(&mut buf) {
                        Ok(0) => {
                            let _ = output_tx.blocking_send("\n[shell exited]\n".to_string());
                            break;
                        }
                        Ok(n) => {
                            let chunk = String::from_utf8_lossy(&buf[..n]).to_string();
                            if output_tx.blocking_send(chunk).is_err() {
                                break;
                            }
                        }
                        Err(err) => {
                            debug!(error = %err, "PTY reader exited");
                            break;
                        }
                    }
                }
            })
            .map_err(|e| TerminalError::OpenPty(e.to_string()))?;

        Ok(Self {
            shell,
            child_pid,
            master: Arc::new(Mutex::new(pair.master)),
            writer: Arc::new(Mutex::new(writer)),
            killer: Arc::new(Mutex::new(killer)),
        })
    }

    pub fn shell_name(&self) -> &str {
        &self.shell
    }

    pub fn child_pid(&self) -> Option<u32> {
        self.child_pid
    }

    pub fn write_input(&self, input: &str) -> Result<(), TerminalError> {
        let mut writer = self
            .writer
            .lock()
            .map_err(|_| TerminalError::LockPoisoned)?;
        writer.write_all(input.as_bytes())?;
        writer.flush()?;
        Ok(())
    }

    pub fn resize(&self, cols: u16, rows: u16) -> Result<(), TerminalError> {
        let master = self
            .master
            .lock()
            .map_err(|_| TerminalError::LockPoisoned)?;
        master
            .resize(PtySize {
                rows: rows.max(8),
                cols: cols.max(20),
                pixel_width: 0,
                pixel_height: 0,
            })
            .map_err(|e| TerminalError::Resize(e.to_string()))
    }

    pub fn kill(&self) {
        if let Ok(mut killer) = self.killer.lock()
            && let Err(err) = killer.kill()
        {
            debug!(error = %err, "PTY kill returned error");
        }
        #[cfg(windows)]
        if let Some(pid) = self.child_pid
            && pid > 4
        {
            // Fallback for portable-pty 0.9.0 WinChildKiller::kill bug (wezterm#8338).
            // Guard against invalid/system PIDs (<= 4). Only run once while alive.
            let status = std::process::Command::new("taskkill")
                .args(["/PID", &pid.to_string(), "/T", "/F"])
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .status();
            debug!(pid, ?status, "Windows taskkill fallback executed");
        }
    }
}

impl Drop for PtyTerminalSession {
    fn drop(&mut self) {
        self.kill();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_shell_is_non_empty() {
        let sh = default_shell();
        assert!(!sh.trim().is_empty());
        if cfg!(windows) {
            assert!(
                sh.to_lowercase().contains("powershell")
                    || std::env::var("DROIDFORGE_SHELL").is_ok()
            );
        }
    }
}
