//! Asynchronous Kotlin LSP client running JSON-RPC over stdio with lifecycle
//! management, document synchronization, request cancellation, timeouts, and restart.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::time::Duration;

use droidforge_domain::{
    LspCompletionItem, LspDiagnostic, LspHoverInfo, LspLocation, LspRange, LspSemanticToken,
    LspServerStatus, LspSignatureHelp,
};
use serde_json::{Value, json};
use thiserror::Error;
use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncWrite, BufReader};
use tokio::process::{Child, Command};
use tokio::sync::{Mutex, mpsc, oneshot};
use tokio::time::timeout;
use tracing::{debug, info, warn};

use crate::protocol::{
    ProtocolError, build_initialize_params, parse_completion_response,
    parse_diagnostics_notification, parse_hover, parse_locations, parse_organize_imports_edits,
    parse_semantic_tokens, parse_signature_help, path_to_uri, read_message, write_message,
};

/// Default timeout for interactive LSP requests (completion, hover, definition).
pub const DEFAULT_REQUEST_TIMEOUT: Duration = Duration::from_secs(15);

/// Default timeout for initial Kotlin LSP startup/import handshake.
pub const DEFAULT_INIT_TIMEOUT: Duration = Duration::from_secs(120);

#[derive(Debug, Error)]
pub enum LspError {
    #[error(
        "Kotlin Language Server executable not found. Install kotlin-lsp or set the path in Settings."
    )]
    ExecutableNotFound,
    #[error("failed to start Kotlin Language Server '{0}': {1}")]
    SpawnFailed(PathBuf, std::io::Error),
    #[error("Kotlin Language Server is not running")]
    NotRunning,
    #[error("LSP request '{0}' timed out after {1:?}")]
    Timeout(String, Duration),
    #[error("LSP request '{0}' was cancelled")]
    Cancelled(String),
    #[error("LSP server error ({code}): {message}")]
    ServerError { code: i64, message: String },
    #[error("LSP protocol error: {0}")]
    Protocol(#[from] ProtocolError),
    #[error("LSP connection closed unexpectedly")]
    Disconnected,
}

/// Notifications pushed asynchronously from the LSP reader task.
#[derive(Debug, Clone)]
pub enum LspNotification {
    Status(LspServerStatus),
    Diagnostics {
        path: PathBuf,
        diagnostics: Vec<LspDiagnostic>,
    },
    LogMessage {
        level: String,
        message: String,
    },
    ShowMessage {
        level: String,
        message: String,
    },
    Exited {
        reason: String,
    },
}

/// Locate JetBrains Kotlin LSP (`kotlin-lsp` / `intellij-server`) without bundling it.
pub fn discover_kotlin_lsp_executable(override_path: Option<&Path>) -> Option<PathBuf> {
    if let Some(p) = override_path
        && p.is_file()
    {
        return Some(p.to_path_buf());
    }

    let candidate_names: &[&str] = if cfg!(windows) {
        &[
            "intellij-server.exe",
            "intellij-server.cmd",
            "kotlin-lsp.exe",
            "kotlin-lsp.cmd",
            "kotlin-lsp.bat",
        ]
    } else {
        &["kotlin-lsp", "intellij-server", "kotlin-lsp.sh"]
    };

    if let Some(path_var) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path_var) {
            for name in candidate_names {
                let candidate = dir.join(name);
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
        }
    }

    let mut extra_dirs = Vec::new();
    if let Some(home) = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")) {
        let home = PathBuf::from(home);
        extra_dirs.push(home.join(".local/bin"));
        extra_dirs.push(home.join("kotlin-lsp/bin"));
    }
    #[cfg(target_os = "macos")]
    {
        extra_dirs.push(PathBuf::from("/opt/homebrew/bin"));
        extra_dirs.push(PathBuf::from("/usr/local/bin"));
    }

    for dir in extra_dirs {
        for name in candidate_names {
            let candidate = dir.join(name);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }

    None
}

type PendingMap =
    Arc<Mutex<HashMap<i64, (Option<PathBuf>, oneshot::Sender<Result<Value, LspError>>)>>>;

/// Low-level JSON-RPC client speaking LSP over arbitrary async streams or stdio child process.
#[derive(Debug)]
pub struct LspClient {
    writer_tx: mpsc::Sender<Value>,
    connected: Arc<AtomicBool>,
    pending: PendingMap,
    next_id: AtomicI64,
    open_docs: Mutex<HashMap<PathBuf, i32>>,
    child: Mutex<Option<Child>>,
    server_name: String,
    server_version: Option<String>,
    root_path: Option<PathBuf>,
    supports_semantic_tokens: bool,
}

impl LspClient {
    /// Spawn a real Kotlin LSP child process communicating over stdio.
    pub async fn spawn_stdio(
        executable: &Path,
        root_path: Option<PathBuf>,
        java_home: Option<&Path>,
        notify_tx: mpsc::Sender<LspNotification>,
    ) -> Result<Self, LspError> {
        let mut cmd = Command::new(executable);
        cmd.arg("--stdio")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);

        if let Some(root) = &root_path {
            cmd.current_dir(root);
        }
        if let Some(jdk) = java_home {
            cmd.env("JAVA_HOME", jdk);
        }

        #[cfg(windows)]
        {
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }

        let mut child = cmd
            .spawn()
            .map_err(|err| LspError::SpawnFailed(executable.to_path_buf(), err))?;

        let stdin = child.stdin.take().ok_or_else(|| {
            LspError::SpawnFailed(
                executable.to_path_buf(),
                std::io::Error::other("missing stdin pipe"),
            )
        })?;
        let stdout = child.stdout.take().ok_or_else(|| {
            LspError::SpawnFailed(
                executable.to_path_buf(),
                std::io::Error::other("missing stdout pipe"),
            )
        })?;

        // Drain stderr separately so JVM warnings never corrupt JSON-RPC framing on stdout.
        if let Some(stderr) = child.stderr.take() {
            let log_tx = notify_tx.clone();
            tokio::spawn(async move {
                let mut lines = BufReader::new(stderr).lines();
                while let Ok(Some(line)) = lines.next_line().await {
                    let trimmed = line.trim();
                    if !trimmed.is_empty() {
                        let _ = log_tx
                            .send(LspNotification::LogMessage {
                                level: "stderr".to_string(),
                                message: trimmed.to_string(),
                            })
                            .await;
                    }
                }
            });
        }

        let mut client = Self::from_streams(stdout, stdin, root_path, notify_tx, Some(child));
        client.initialize(DEFAULT_INIT_TIMEOUT).await?;
        Ok(client)
    }

    /// Construct a client over arbitrary async streams (also used for in-process mock LSP tests).
    pub fn from_streams<R, W>(
        reader: R,
        mut writer: W,
        root_path: Option<PathBuf>,
        notify_tx: mpsc::Sender<LspNotification>,
        child: Option<Child>,
    ) -> Self
    where
        R: AsyncRead + Unpin + Send + 'static,
        W: AsyncWrite + Unpin + Send + 'static,
    {
        let (writer_tx, mut writer_rx) = mpsc::channel::<Value>(256);
        let connected = Arc::new(AtomicBool::new(true));
        let pending: PendingMap = Arc::new(Mutex::new(HashMap::new()));

        // Writer task serializes outbound JSON-RPC messages with Content-Length framing.
        let writer_pending = Arc::clone(&pending);
        let writer_connected = Arc::clone(&connected);
        tokio::spawn(async move {
            while let Some(msg) = writer_rx.recv().await {
                if let Err(err) = write_message(&mut writer, &msg).await {
                    warn!(error = %err, "LSP writer error");
                    break;
                }
            }
            writer_connected.store(false, Ordering::Release);
            let mut map = writer_pending.lock().await;
            for (_, (_, tx)) in map.drain() {
                let _ = tx.send(Err(LspError::Disconnected));
            }
        });

        // Reader task routes responses, server notifications, and server->client requests.
        let reader_pending = Arc::clone(&pending);
        let reader_writer_tx = writer_tx.clone();
        let reader_connected = Arc::clone(&connected);
        tokio::spawn(async move {
            let mut buf_reader = BufReader::new(reader);
            loop {
                match read_message(&mut buf_reader).await {
                    Ok(msg) => {
                        Self::dispatch_incoming(
                            msg,
                            &reader_pending,
                            &reader_writer_tx,
                            &notify_tx,
                        )
                        .await;
                    }
                    Err(ProtocolError::Eof) => {
                        let _ = notify_tx
                            .send(LspNotification::Exited {
                                reason: "server closed stdout".to_string(),
                            })
                            .await;
                        break;
                    }
                    Err(err) => {
                        warn!(error = %err, "LSP reader error");
                        let _ = notify_tx
                            .send(LspNotification::Exited {
                                reason: err.to_string(),
                            })
                            .await;
                        break;
                    }
                }
            }
            reader_connected.store(false, Ordering::Release);
            let mut map = reader_pending.lock().await;
            for (_, (_, tx)) in map.drain() {
                let _ = tx.send(Err(LspError::Disconnected));
            }
        });

        Self {
            writer_tx,
            connected,
            pending,
            next_id: AtomicI64::new(1),
            open_docs: Mutex::new(HashMap::new()),
            child: Mutex::new(child),
            server_name: "kotlin-lsp".to_string(),
            server_version: None,
            root_path,
            supports_semantic_tokens: false,
        }
    }

    async fn dispatch_incoming(
        msg: Value,
        pending: &PendingMap,
        writer_tx: &mpsc::Sender<Value>,
        notify_tx: &mpsc::Sender<LspNotification>,
    ) {
        let method = msg.get("method").and_then(Value::as_str);
        let id = msg.get("id").cloned();

        // Response to a client-initiated request.
        if method.is_none()
            && let Some(req_id) = id.as_ref().and_then(Value::as_i64)
        {
            let waiter = pending.lock().await.remove(&req_id);
            if let Some((_, tx)) = waiter {
                if let Some(err_obj) = msg.get("error") {
                    let code = err_obj.get("code").and_then(Value::as_i64).unwrap_or(-1);
                    let message = err_obj
                        .get("message")
                        .and_then(Value::as_str)
                        .unwrap_or("unknown LSP error")
                        .to_string();
                    let _ = tx.send(Err(LspError::ServerError { code, message }));
                } else {
                    let result = msg.get("result").cloned().unwrap_or(Value::Null);
                    let _ = tx.send(Ok(result));
                }
            }
            return;
        }

        // Server->client request requiring a reply.
        if let (Some(method), Some(req_id)) = (method, id) {
            let reply_result = match method {
                "workspace/configuration" => {
                    let count = msg
                        .get("params")
                        .and_then(|p| p.get("items"))
                        .and_then(Value::as_array)
                        .map(|a| a.len())
                        .unwrap_or(1);
                    Value::Array(vec![Value::Null; count])
                }
                "client/registerCapability" | "window/workDoneProgress/create" => Value::Null,
                _ => Value::Null,
            };
            let _ = writer_tx
                .send(json!({
                    "jsonrpc": "2.0",
                    "id": req_id,
                    "result": reply_result,
                }))
                .await;
            return;
        }

        // Server->client notification.
        if let Some(method) = method {
            let params = msg.get("params").unwrap_or(&Value::Null);
            match method {
                "textDocument/publishDiagnostics" => {
                    if let Some((path, diagnostics)) = parse_diagnostics_notification(params) {
                        let _ = notify_tx
                            .send(LspNotification::Diagnostics { path, diagnostics })
                            .await;
                    }
                }
                "$/progress" => {
                    if let Some(val) = params.get("value") {
                        let kind = val.get("kind").and_then(Value::as_str).unwrap_or("");
                        let message = val
                            .get("message")
                            .or_else(|| val.get("title"))
                            .and_then(Value::as_str)
                            .unwrap_or("Indexing Kotlin project...")
                            .to_string();
                        let percentage = val
                            .get("percentage")
                            .and_then(Value::as_u64)
                            .map(|p| p.min(100) as u8);
                        if kind == "begin" || kind == "report" {
                            let _ = notify_tx
                                .send(LspNotification::Status(LspServerStatus::Indexing {
                                    message,
                                    percentage,
                                }))
                                .await;
                        }
                    }
                }
                "window/logMessage" => {
                    let level = params
                        .get("type")
                        .and_then(Value::as_u64)
                        .map(lsp_msg_type_label)
                        .unwrap_or("info")
                        .to_string();
                    let message = params
                        .get("message")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_string();
                    if !message.is_empty() {
                        let _ = notify_tx
                            .send(LspNotification::LogMessage { level, message })
                            .await;
                    }
                }
                "window/showMessage" => {
                    let level = params
                        .get("type")
                        .and_then(Value::as_u64)
                        .map(lsp_msg_type_label)
                        .unwrap_or("info")
                        .to_string();
                    let message = params
                        .get("message")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_string();
                    if !message.is_empty() {
                        let _ = notify_tx
                            .send(LspNotification::ShowMessage { level, message })
                            .await;
                    }
                }
                _ => {
                    debug!(method = method, "ignoring unhandled LSP notification");
                }
            }
        }
    }

    pub async fn initialize(&mut self, init_timeout: Duration) -> Result<(), LspError> {
        let params = build_initialize_params(self.root_path.as_deref());
        let result = self
            .send_request("initialize", params, None, init_timeout)
            .await?;
        if let Some(info_obj) = result.get("serverInfo") {
            if let Some(name) = info_obj.get("name").and_then(Value::as_str) {
                self.server_name = name.to_string();
            }
            self.server_version = info_obj
                .get("version")
                .and_then(Value::as_str)
                .map(ToString::to_string);
        }
        self.supports_semantic_tokens = result
            .get("capabilities")
            .and_then(|c| c.get("semanticTokensProvider"))
            .is_some();

        self.send_notification("initialized", json!({})).await?;
        info!(
            server = %self.server_name,
            version = ?self.server_version,
            "Kotlin LSP initialized"
        );
        Ok(())
    }

    pub fn ready_status(&self) -> LspServerStatus {
        LspServerStatus::Ready {
            server_name: self.server_name.clone(),
            server_version: self.server_version.clone(),
            experimental_agp: true,
        }
    }

    pub fn supports_semantic_tokens(&self) -> bool {
        self.supports_semantic_tokens
    }

    pub async fn send_request(
        &self,
        method: &str,
        params: Value,
        doc_path: Option<PathBuf>,
        req_timeout: Duration,
    ) -> Result<Value, LspError> {
        if !self.connected.load(Ordering::Acquire) {
            return Err(LspError::NotRunning);
        }
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let (tx, rx) = oneshot::channel();
        self.pending.lock().await.insert(id, (doc_path, tx));

        let payload = json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": method,
            "params": params,
        });
        if self.writer_tx.send(payload).await.is_err() {
            self.pending.lock().await.remove(&id);
            return Err(LspError::NotRunning);
        }

        match timeout(req_timeout, rx).await {
            Ok(Ok(res)) => res,
            Ok(Err(_)) => Err(LspError::Cancelled(method.to_string())),
            Err(_) => {
                self.pending.lock().await.remove(&id);
                let _ = self
                    .send_notification("$/cancelRequest", json!({ "id": id }))
                    .await;
                Err(LspError::Timeout(method.to_string(), req_timeout))
            }
        }
    }

    pub async fn send_notification(&self, method: &str, params: Value) -> Result<(), LspError> {
        if !self.connected.load(Ordering::Acquire) {
            return Err(LspError::NotRunning);
        }
        let payload = json!({
            "jsonrpc": "2.0",
            "method": method,
            "params": params,
        });
        self.writer_tx
            .send(payload)
            .await
            .map_err(|_| LspError::NotRunning)
    }

    /// Cancel all pending requests associated with `doc_path` (or all if `None`).
    pub async fn cancel_pending(&self, doc_path: Option<&Path>) {
        let mut to_cancel = Vec::new();
        {
            let mut map = self.pending.lock().await;
            let keys: Vec<i64> = map
                .iter()
                .filter(|(_, (p, _))| match doc_path {
                    Some(target) => p.as_deref() == Some(target),
                    None => true,
                })
                .map(|(id, _)| *id)
                .collect();
            for id in keys {
                if let Some((_, (_, tx))) = map.remove_entry(&id) {
                    let _ = tx.send(Err(LspError::Cancelled("cancelled by client".to_string())));
                    to_cancel.push(id);
                }
            }
        }
        for id in to_cancel {
            let _ = self
                .send_notification("$/cancelRequest", json!({ "id": id }))
                .await;
        }
    }

    pub async fn did_open(
        &self,
        path: &Path,
        language_id: &str,
        text: &str,
    ) -> Result<(), LspError> {
        let version = 1;
        self.open_docs
            .lock()
            .await
            .insert(path.to_path_buf(), version);
        self.send_notification(
            "textDocument/didOpen",
            json!({
                "textDocument": {
                    "uri": path_to_uri(path),
                    "languageId": language_id,
                    "version": version,
                    "text": text,
                }
            }),
        )
        .await
    }

    pub async fn did_change(&self, path: &Path, text: &str) -> Result<(), LspError> {
        let next_version = {
            let mut docs = self.open_docs.lock().await;
            let entry = docs.entry(path.to_path_buf()).or_insert(0);
            *entry += 1;
            *entry
        };
        self.send_notification(
            "textDocument/didChange",
            json!({
                "textDocument": {
                    "uri": path_to_uri(path),
                    "version": next_version,
                },
                "contentChanges": [{ "text": text }],
            }),
        )
        .await
    }

    pub async fn did_save(&self, path: &Path, text: &str) -> Result<(), LspError> {
        self.send_notification(
            "textDocument/didSave",
            json!({
                "textDocument": { "uri": path_to_uri(path) },
                "text": text,
            }),
        )
        .await
    }

    pub async fn did_close(&self, path: &Path) -> Result<(), LspError> {
        self.cancel_pending(Some(path)).await;
        self.open_docs.lock().await.remove(path);
        self.send_notification(
            "textDocument/didClose",
            json!({
                "textDocument": { "uri": path_to_uri(path) },
            }),
        )
        .await
    }

    pub async fn notify_watched_files_changed(&self, paths: &[PathBuf]) -> Result<(), LspError> {
        let changes: Vec<Value> = paths
            .iter()
            .map(|p| {
                json!({
                    "uri": path_to_uri(p),
                    "type": 2 // Changed
                })
            })
            .collect();
        self.send_notification(
            "workspace/didChangeWatchedFiles",
            json!({ "changes": changes }),
        )
        .await
    }

    pub async fn completion(
        &self,
        path: &Path,
        line: u32,
        character: u32,
    ) -> Result<Vec<LspCompletionItem>, LspError> {
        let res = self
            .send_request(
                "textDocument/completion",
                json!({
                    "textDocument": { "uri": path_to_uri(path) },
                    "position": { "line": line, "character": character },
                }),
                Some(path.to_path_buf()),
                DEFAULT_REQUEST_TIMEOUT,
            )
            .await?;
        Ok(parse_completion_response(&res))
    }

    pub async fn signature_help(
        &self,
        path: &Path,
        line: u32,
        character: u32,
    ) -> Result<Option<LspSignatureHelp>, LspError> {
        let res = self
            .send_request(
                "textDocument/signatureHelp",
                json!({
                    "textDocument": { "uri": path_to_uri(path) },
                    "position": { "line": line, "character": character },
                }),
                Some(path.to_path_buf()),
                DEFAULT_REQUEST_TIMEOUT,
            )
            .await?;
        Ok(parse_signature_help(&res))
    }

    pub async fn hover(
        &self,
        path: &Path,
        line: u32,
        character: u32,
    ) -> Result<Option<LspHoverInfo>, LspError> {
        let res = self
            .send_request(
                "textDocument/hover",
                json!({
                    "textDocument": { "uri": path_to_uri(path) },
                    "position": { "line": line, "character": character },
                }),
                Some(path.to_path_buf()),
                DEFAULT_REQUEST_TIMEOUT,
            )
            .await?;
        Ok(parse_hover(&res))
    }

    pub async fn definition(
        &self,
        path: &Path,
        line: u32,
        character: u32,
    ) -> Result<Vec<LspLocation>, LspError> {
        let res = self
            .send_request(
                "textDocument/definition",
                json!({
                    "textDocument": { "uri": path_to_uri(path) },
                    "position": { "line": line, "character": character },
                }),
                Some(path.to_path_buf()),
                DEFAULT_REQUEST_TIMEOUT,
            )
            .await?;
        Ok(parse_locations(&res))
    }

    pub async fn references(
        &self,
        path: &Path,
        line: u32,
        character: u32,
    ) -> Result<Vec<LspLocation>, LspError> {
        let res = self
            .send_request(
                "textDocument/references",
                json!({
                    "textDocument": { "uri": path_to_uri(path) },
                    "position": { "line": line, "character": character },
                    "context": { "includeDeclaration": true },
                }),
                Some(path.to_path_buf()),
                DEFAULT_REQUEST_TIMEOUT,
            )
            .await?;
        Ok(parse_locations(&res))
    }

    pub async fn organize_imports(&self, path: &Path) -> Result<Vec<(LspRange, String)>, LspError> {
        let uri = path_to_uri(path);
        let res = self
            .send_request(
                "textDocument/codeAction",
                json!({
                    "textDocument": { "uri": uri },
                    "range": {
                        "start": { "line": 0, "character": 0 },
                        "end": { "line": 0, "character": 0 },
                    },
                    "context": {
                        "diagnostics": [],
                        "only": ["source.organizeImports"],
                    }
                }),
                Some(path.to_path_buf()),
                DEFAULT_REQUEST_TIMEOUT,
            )
            .await?;
        Ok(parse_organize_imports_edits(&res, &uri))
    }

    pub async fn semantic_tokens_full(
        &self,
        path: &Path,
    ) -> Result<Vec<LspSemanticToken>, LspError> {
        let res = self
            .send_request(
                "textDocument/semanticTokens/full",
                json!({
                    "textDocument": { "uri": path_to_uri(path) },
                }),
                Some(path.to_path_buf()),
                DEFAULT_REQUEST_TIMEOUT,
            )
            .await?;
        Ok(parse_semantic_tokens(&res))
    }

    /// Graceful LSP `shutdown` + `exit` sequence with kill fallback.
    pub async fn shutdown(&self) {
        self.cancel_pending(None).await;
        let _ = self
            .send_request("shutdown", Value::Null, None, Duration::from_secs(3))
            .await;
        let _ = self.send_notification("exit", Value::Null).await;
        if let Some(mut child) = self.child.lock().await.take() {
            let _ = timeout(Duration::from_secs(2), child.wait()).await;
            let _ = child.kill().await;
        }
    }
}

fn lsp_msg_type_label(code: u64) -> &'static str {
    match code {
        1 => "error",
        2 => "warn",
        3 => "info",
        _ => "log",
    }
}
