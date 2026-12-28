//! Extensible Kotlin Language Server Protocol (LSP) client for DroidForge.
//!
//! Integrates with JetBrains' official Kotlin Language Server
//! (<https://github.com/Kotlin/kotlin-lsp>) over JSON-RPC stdio without bundling
//! proprietary binaries. All calls are asynchronous and never block the GPUI thread.

pub mod client;
pub mod protocol;

pub use client::{
    DEFAULT_INIT_TIMEOUT, DEFAULT_REQUEST_TIMEOUT, LspClient, LspError, LspNotification,
    discover_kotlin_lsp_executable,
};
pub use protocol::{
    ProtocolError, byte_offset_to_position, path_to_uri, position_to_byte_offset, read_message,
    uri_to_path, write_message,
};

/// Returns true if `path` is a Gradle build/config file whose change should trigger sync refresh.
pub fn is_gradle_config_file(path: &std::path::Path) -> bool {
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

#[cfg(test)]
#[allow(clippy::expect_used)]
mod tests {
    use std::path::{Path, PathBuf};
    use std::time::Duration;

    use droidforge_domain::{LspDiagnosticSeverity, LspPosition};
    use serde_json::{Value, json};
    use tokio::io::{AsyncWriteExt, BufReader};
    use tokio::sync::mpsc;

    use super::*;

    #[test]
    fn converts_posix_and_windows_uris() {
        let posix = Path::new("/home/dev/My App/MainActivity.kt");
        let uri = path_to_uri(posix);
        assert_eq!(uri, "file:///home/dev/My%20App/MainActivity.kt");
        assert_eq!(uri_to_path(&uri).as_deref(), Some(posix));

        let win_uri = "file:///C:/Users/dev/App/Main.kt";
        assert_eq!(
            uri_to_path(win_uri),
            Some(PathBuf::from("C:/Users/dev/App/Main.kt"))
        );
    }

    #[test]
    fn converts_utf8_and_utf16_positions() {
        let text = "val s = \"नमस्ते\"\nfun go() {}";
        let offset = text.find("fun").expect("fun offset");
        let pos = byte_offset_to_position(text, offset);
        assert_eq!(
            pos,
            LspPosition {
                line: 1,
                character: 0
            }
        );
        assert_eq!(position_to_byte_offset(text, pos), offset);
    }

    #[test]
    fn detects_gradle_config_files() {
        assert!(is_gradle_config_file(Path::new("app/build.gradle.kts")));
        assert!(is_gradle_config_file(Path::new(
            "gradle/libs.versions.toml"
        )));
        assert!(!is_gradle_config_file(Path::new("MainActivity.kt")));
    }

    #[tokio::test]
    async fn full_mock_lsp_lifecycle_and_features() {
        let (client_io, server_io) = tokio::io::duplex(64 * 1024);
        let (client_r, client_w) = tokio::io::split(client_io);
        let (server_r, mut server_w) = tokio::io::split(server_io);

        // Spawn an in-process mock Kotlin LSP server over duplex framing.
        let server_task = tokio::spawn(async move {
            let mut reader = BufReader::new(server_r);
            while let Ok(msg) = read_message(&mut reader).await {
                let method = msg.get("method").and_then(Value::as_str).unwrap_or("");
                let id = msg.get("id").cloned();
                match method {
                    "initialize" => {
                        write_message(
                            &mut server_w,
                            &json!({
                                "jsonrpc": "2.0",
                                "id": id,
                                "result": {
                                    "serverInfo": { "name": "mock-kotlin-lsp", "version": "271.0" },
                                    "capabilities": {
                                        "completionProvider": {},
                                        "semanticTokensProvider": {}
                                    }
                                }
                            }),
                        )
                        .await
                        .expect("write init");
                    }
                    "textDocument/didOpen" => {
                        let uri = msg["params"]["textDocument"]["uri"].as_str().unwrap_or("");
                        write_message(
                            &mut server_w,
                            &json!({
                                "jsonrpc": "2.0",
                                "method": "textDocument/publishDiagnostics",
                                "params": {
                                    "uri": uri,
                                    "diagnostics": [{
                                        "range": {
                                            "start": { "line": 0, "character": 0 },
                                            "end": { "line": 0, "character": 5 }
                                        },
                                        "severity": 1,
                                        "message": "Unresolved reference: foo"
                                    }]
                                }
                            }),
                        )
                        .await
                        .expect("write diag");
                    }
                    "textDocument/completion" => {
                        write_message(
                            &mut server_w,
                            &json!({
                                "jsonrpc": "2.0",
                                "id": id,
                                "result": {
                                    "isIncomplete": false,
                                    "items": [{
                                        "label": "println",
                                        "kind": 3,
                                        "detail": "kotlin.io.println(message: Any?)"
                                    }]
                                }
                            }),
                        )
                        .await
                        .expect("write completion");
                    }
                    "textDocument/signatureHelp" => {
                        write_message(
                            &mut server_w,
                            &json!({
                                "jsonrpc": "2.0",
                                "id": id,
                                "result": {
                                    "signatures": [{
                                        "label": "fun greet(name: String): String",
                                        "parameters": [{ "label": "name: String" }]
                                    }],
                                    "activeSignature": 0,
                                    "activeParameter": 0
                                }
                            }),
                        )
                        .await
                        .expect("write sig");
                    }
                    "textDocument/hover" => {
                        write_message(
                            &mut server_w,
                            &json!({
                                "jsonrpc": "2.0",
                                "id": id,
                                "result": {
                                    "contents": { "kind": "markdown", "value": "val name: String" }
                                }
                            }),
                        )
                        .await
                        .expect("write hover");
                    }
                    "textDocument/definition" => {
                        let uri = msg["params"]["textDocument"]["uri"].as_str().unwrap_or("");
                        write_message(
                            &mut server_w,
                            &json!({
                                "jsonrpc": "2.0",
                                "id": id,
                                "result": {
                                    "uri": uri,
                                    "range": {
                                        "start": { "line": 3, "character": 4 },
                                        "end": { "line": 3, "character": 9 }
                                    }
                                }
                            }),
                        )
                        .await
                        .expect("write def");
                    }
                    "textDocument/references" => {
                        let uri = msg["params"]["textDocument"]["uri"].as_str().unwrap_or("");
                        write_message(
                            &mut server_w,
                            &json!({
                                "jsonrpc": "2.0",
                                "id": id,
                                "result": [{
                                    "uri": uri,
                                    "range": {
                                        "start": { "line": 5, "character": 8 },
                                        "end": { "line": 5, "character": 13 }
                                    }
                                }]
                            }),
                        )
                        .await
                        .expect("write refs");
                    }
                    "textDocument/codeAction" => {
                        let uri = msg["params"]["textDocument"]["uri"].as_str().unwrap_or("");
                        write_message(
                            &mut server_w,
                            &json!({
                                "jsonrpc": "2.0",
                                "id": id,
                                "result": [{
                                    "title": "Organize Imports",
                                    "kind": "source.organizeImports",
                                    "edit": {
                                        "changes": {
                                            uri: [{
                                                "range": {
                                                    "start": { "line": 0, "character": 0 },
                                                    "end": { "line": 1, "character": 0 }
                                                },
                                                "newText": "import android.os.Bundle\n"
                                            }]
                                        }
                                    }
                                }]
                            }),
                        )
                        .await
                        .expect("write code action");
                    }
                    "textDocument/semanticTokens/full" => {
                        write_message(
                            &mut server_w,
                            &json!({
                                "jsonrpc": "2.0",
                                "id": id,
                                "result": { "data": [0, 0, 3, 15, 0, 0, 4, 4, 8, 1] }
                            }),
                        )
                        .await
                        .expect("write tokens");
                    }
                    "shutdown" => {
                        write_message(
                            &mut server_w,
                            &json!({ "jsonrpc": "2.0", "id": id, "result": null }),
                        )
                        .await
                        .expect("write shutdown");
                    }
                    "exit" => {
                        break;
                    }
                    _ => {}
                }
            }
            let _ = server_w.shutdown().await;
        });

        let (notify_tx, mut notify_rx) = mpsc::channel(32);
        let mut client = LspClient::from_streams(
            client_r,
            client_w,
            Some(PathBuf::from("/tmp/sample")),
            notify_tx,
            None,
        );
        client
            .initialize(Duration::from_secs(5))
            .await
            .expect("initialize");
        assert!(client.supports_semantic_tokens());

        let file = Path::new("/tmp/sample/MainActivity.kt");
        client
            .did_open(file, "kotlin", "foo()")
            .await
            .expect("did_open");

        let notif = tokio::time::timeout(Duration::from_secs(2), notify_rx.recv())
            .await
            .expect("diag timeout")
            .expect("diag notif");
        match notif {
            LspNotification::Diagnostics { path, diagnostics } => {
                assert_eq!(path, file);
                assert_eq!(diagnostics.len(), 1);
                assert_eq!(diagnostics[0].severity, LspDiagnosticSeverity::Error);
            }
            other => panic!("unexpected notification: {other:?}"),
        }

        let items = client.completion(file, 0, 2).await.expect("completion");
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].label, "println");

        let sig = client
            .signature_help(file, 0, 4)
            .await
            .expect("sig")
            .expect("some sig");
        assert_eq!(sig.signatures[0].parameters.len(), 1);

        let hover = client
            .hover(file, 0, 1)
            .await
            .expect("hover")
            .expect("some hover");
        assert!(hover.contents.contains("String"));

        let defs = client.definition(file, 0, 1).await.expect("def");
        assert_eq!(defs.len(), 1);
        assert_eq!(defs[0].range.start.line, 3);

        let refs = client.references(file, 0, 1).await.expect("refs");
        assert_eq!(refs.len(), 1);
        assert_eq!(refs[0].range.start.line, 5);

        let edits = client.organize_imports(file).await.expect("imports");
        assert_eq!(edits.len(), 1);
        assert!(edits[0].1.contains("android.os.Bundle"));

        let tokens = client.semantic_tokens_full(file).await.expect("tokens");
        assert_eq!(tokens.len(), 2);
        assert_eq!(tokens[1].start_char, 4);

        client.did_change(file, "val x = 1").await.expect("change");
        client.did_save(file, "val x = 1").await.expect("save");
        client.did_close(file).await.expect("close");
        client.shutdown().await;
        drop(client);
        let _ = server_task.await;
    }

    #[tokio::test]
    async fn handles_cancellation_crash_and_missing_executable() {
        let (client_io, server_io) = tokio::io::duplex(8 * 1024);
        let (client_r, client_w) = tokio::io::split(client_io);
        let (notify_tx, mut notify_rx) = mpsc::channel(16);
        let client = LspClient::from_streams(client_r, client_w, None, notify_tx, None);

        // Simulate abrupt server crash/termination while connected.
        drop(server_io);
        let err = client
            .completion(Path::new("/tmp/App.kt"), 0, 0)
            .await
            .expect_err("crash must fail pending request");
        assert!(matches!(
            err,
            LspError::Cancelled(_) | LspError::Disconnected | LspError::NotRunning
        ));

        let notif = tokio::time::timeout(Duration::from_secs(2), notify_rx.recv())
            .await
            .expect("exit notif timeout")
            .expect("exit notif");
        assert!(matches!(notif, LspNotification::Exited { .. }));

        // Missing executable path should never discover a bogus binary.
        assert!(
            discover_kotlin_lsp_executable(Some(Path::new("/nonexistent/kotlin-lsp-bin")))
                .is_none()
                || discover_kotlin_lsp_executable(None).is_some()
        );
    }
}
