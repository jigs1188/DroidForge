//! LSP JSON-RPC 2.0 framing, URI encoding/decoding, UTF-16 position helpers,
//! and typed payload parsers for Kotlin Language Server communication.

use std::path::{Path, PathBuf};

use droidforge_domain::{
    LspCompletionItem, LspDiagnostic, LspDiagnosticSeverity, LspHoverInfo, LspLocation,
    LspParameterInfo, LspPosition, LspRange, LspSemanticToken, LspSignatureHelp, LspSignatureInfo,
};
use serde_json::{Value, json};
use thiserror::Error;
use tokio::io::{AsyncBufRead, AsyncBufReadExt, AsyncReadExt, AsyncWrite, AsyncWriteExt};

/// Maximum accepted LSP message body size (32 MiB) to guard against corrupt headers.
pub const MAX_LSP_MESSAGE_BYTES: usize = 32 * 1024 * 1024;

#[derive(Debug, Error)]
pub enum ProtocolError {
    #[error("LSP stream closed (EOF)")]
    Eof,
    #[error("invalid LSP header: {0}")]
    InvalidHeader(String),
    #[error("LSP message exceeds limit ({0} bytes)")]
    MessageTooLarge(usize),
    #[error("LSP I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("LSP JSON error: {0}")]
    Json(#[from] serde_json::Error),
}

/// Write a single JSON-RPC message framed with `Content-Length` and CRLF headers.
pub async fn write_message<W: AsyncWrite + Unpin>(
    writer: &mut W,
    message: &Value,
) -> Result<(), ProtocolError> {
    let body = serde_json::to_vec(message)?;
    let header = format!("Content-Length: {}\r\n\r\n", body.len());
    writer.write_all(header.as_bytes()).await?;
    writer.write_all(&body).await?;
    writer.flush().await?;
    Ok(())
}

/// Read a single JSON-RPC message framed with `Content-Length` headers.
pub async fn read_message<R: AsyncBufRead + Unpin>(reader: &mut R) -> Result<Value, ProtocolError> {
    let mut content_length: Option<usize> = None;
    let mut line = String::new();
    let mut saw_any_header = false;

    loop {
        line.clear();
        let bytes = reader.read_line(&mut line).await?;
        if bytes == 0 {
            if !saw_any_header {
                return Err(ProtocolError::Eof);
            }
            return Err(ProtocolError::InvalidHeader(
                "unexpected EOF inside LSP headers".to_string(),
            ));
        }

        let trimmed = line.trim_end_matches(['\r', '\n']);
        if trimmed.is_empty() {
            break;
        }
        saw_any_header = true;

        if let Some((name, value)) = trimmed.split_once(':')
            && name.eq_ignore_ascii_case("content-length")
        {
            let len = value.trim().parse::<usize>().map_err(|_| {
                ProtocolError::InvalidHeader(format!("invalid Content-Length: '{value}'"))
            })?;
            content_length = Some(len);
        }
    }

    let len = content_length
        .ok_or_else(|| ProtocolError::InvalidHeader("missing Content-Length header".to_string()))?;
    if len > MAX_LSP_MESSAGE_BYTES {
        return Err(ProtocolError::MessageTooLarge(len));
    }

    let mut body = vec![0u8; len];
    reader.read_exact(&mut body).await?;
    Ok(serde_json::from_slice(&body)?)
}

/// Convert a local filesystem path into a `file://` URI (Windows and POSIX safe).
pub fn path_to_uri(path: &Path) -> String {
    let raw = path.to_string_lossy().replace('\\', "/");
    let mut encoded = String::with_capacity(raw.len() + 16);
    encoded.push_str("file://");
    // Windows drive paths like `C:/foo/bar` require a leading slash: `file:///C:/foo/bar`.
    let bytes = raw.as_bytes();
    let is_windows_drive = bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':';
    if is_windows_drive || !raw.starts_with('/') {
        encoded.push('/');
    }
    for byte in raw.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' | b'/' | b':' => {
                encoded.push(byte as char)
            }
            _ => {
                encoded.push('%');
                let hex = b"0123456789ABCDEF";
                encoded.push(hex[(byte >> 4) as usize] as char);
                encoded.push(hex[(byte & 0x0F) as usize] as char);
            }
        }
    }
    encoded
}

/// Convert a `file://` URI back into a local filesystem `PathBuf`.
pub fn uri_to_path(uri: &str) -> Option<PathBuf> {
    let rest = uri.strip_prefix("file://")?;
    let path_part = rest.strip_prefix("localhost").unwrap_or(rest);
    let decoded = percent_decode(path_part);
    // Strip leading slash before Windows drive letter (e.g. `/C:/foo` -> `C:/foo`).
    let bytes = decoded.as_bytes();
    let normalized = if bytes.len() >= 3
        && bytes[0] == b'/'
        && bytes[1].is_ascii_alphabetic()
        && bytes[2] == b':'
    {
        &decoded[1..]
    } else {
        decoded.as_str()
    };
    Some(PathBuf::from(normalized))
}

fn percent_decode(input: &str) -> String {
    let mut out = Vec::with_capacity(input.len());
    let bytes = input.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2]))
        {
            out.push((hi << 4) | lo);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// Convert a UTF-8 byte offset inside `text` to a zero-based LSP UTF-16 position.
pub fn byte_offset_to_position(text: &str, byte_offset: usize) -> LspPosition {
    let clamped = byte_offset.min(text.len());
    let safe_end = text
        .char_indices()
        .map(|(i, _)| i)
        .chain(std::iter::once(text.len()))
        .take_while(|&i| i <= clamped)
        .last()
        .unwrap_or(0);

    let mut line: u32 = 0;
    let mut character: u32 = 0;
    for ch in text[..safe_end].chars() {
        if ch == '\n' {
            line += 1;
            character = 0;
        } else if ch != '\r' {
            character += ch.len_utf16() as u32;
        }
    }
    LspPosition { line, character }
}

/// Convert a zero-based LSP UTF-16 position to a UTF-8 byte offset in `text`.
pub fn position_to_byte_offset(text: &str, pos: LspPosition) -> usize {
    let mut cur_line: u32 = 0;
    let mut cur_utf16: u32 = 0;
    for (idx, ch) in text.char_indices() {
        if cur_line == pos.line && cur_utf16 >= pos.character {
            return idx;
        }
        if ch == '\n' {
            if cur_line == pos.line {
                return idx;
            }
            cur_line += 1;
            cur_utf16 = 0;
        } else if ch != '\r' {
            cur_utf16 += ch.len_utf16() as u32;
        }
    }
    text.len()
}

pub fn build_initialize_params(root_path: Option<&Path>) -> Value {
    let root_uri = root_path.map(path_to_uri);
    let workspace_folders = root_path.map(|root| {
        let name = root
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "workspace".to_string());
        json!([{
            "uri": path_to_uri(root),
            "name": name,
        }])
    });

    json!({
        "processId": std::process::id(),
        "clientInfo": {
            "name": "DroidForge",
            "version": env!("CARGO_PKG_VERSION"),
        },
        "rootUri": root_uri,
        "workspaceFolders": workspace_folders,
        "capabilities": {
            "textDocument": {
                "synchronization": {
                    "didSave": true,
                    "willSave": false,
                    "willSaveWaitUntil": false,
                },
                "completion": {
                    "completionItem": {
                        "snippetSupport": false,
                        "documentationFormat": ["plaintext", "markdown"],
                    }
                },
                "signatureHelp": {
                    "signatureInformation": {
                        "documentationFormat": ["plaintext", "markdown"],
                        "parameterInformation": {
                            "labelOffsetSupport": false,
                        }
                    }
                },
                "hover": {
                    "contentFormat": ["markdown", "plaintext"],
                },
                "definition": { "linkSupport": false },
                "references": {},
                "codeAction": {
                    "codeActionLiteralSupport": {
                        "codeActionKind": {
                            "valueSet": ["source.organizeImports", "quickfix"]
                        }
                    }
                },
                "publishDiagnostics": {
                    "relatedInformation": true,
                },
                "semanticTokens": {
                    "requests": { "full": true },
                    "tokenTypes": [
                        "namespace", "type", "class", "enum", "interface", "struct",
                        "typeParameter", "parameter", "variable", "property", "enumMember",
                        "event", "function", "method", "macro", "keyword", "modifier",
                        "comment", "string", "number", "regexp", "operator"
                    ],
                    "tokenModifiers": ["declaration", "definition", "readonly", "static", "deprecated"],
                    "formats": ["relative"]
                }
            },
            "workspace": {
                "workspaceFolders": true,
                "didChangeWatchedFiles": { "dynamicRegistration": false },
                "configuration": true,
            },
            "window": {
                "workDoneProgress": true,
            }
        }
    })
}

pub fn parse_range(value: &Value) -> Option<LspRange> {
    let start = value.get("start")?;
    let end = value.get("end")?;
    Some(LspRange {
        start: LspPosition {
            line: start.get("line")?.as_u64()? as u32,
            character: start.get("character")?.as_u64()? as u32,
        },
        end: LspPosition {
            line: end.get("line")?.as_u64()? as u32,
            character: end.get("character")?.as_u64()? as u32,
        },
    })
}

pub fn parse_diagnostics_notification(params: &Value) -> Option<(PathBuf, Vec<LspDiagnostic>)> {
    let uri = params.get("uri")?.as_str()?;
    let path = uri_to_path(uri)?;
    let list = params.get("diagnostics")?.as_array()?;
    let diagnostics = list
        .iter()
        .filter_map(|item| {
            let range = parse_range(item.get("range")?)?;
            let severity = item
                .get("severity")
                .and_then(Value::as_u64)
                .map(LspDiagnosticSeverity::from_lsp)
                .unwrap_or(LspDiagnosticSeverity::Error);
            let message = item.get("message")?.as_str()?.to_string();
            let code = item.get("code").map(|c| {
                c.as_str()
                    .map(ToString::to_string)
                    .unwrap_or_else(|| c.to_string())
            });
            let source = item
                .get("source")
                .and_then(Value::as_str)
                .map(ToString::to_string);
            Some(LspDiagnostic {
                path: path.clone(),
                range,
                severity,
                code,
                source,
                message,
            })
        })
        .collect();
    Some((path, diagnostics))
}

pub fn parse_completion_response(result: &Value) -> Vec<LspCompletionItem> {
    let items_val = if let Some(arr) = result.as_array() {
        arr
    } else if let Some(arr) = result.get("items").and_then(Value::as_array) {
        arr
    } else {
        return Vec::new();
    };

    items_val
        .iter()
        .filter_map(|item| {
            let label = item.get("label")?.as_str()?.to_string();
            let kind_label = completion_kind_label(item.get("kind").and_then(Value::as_u64));
            let detail = item
                .get("detail")
                .and_then(Value::as_str)
                .map(ToString::to_string);
            let documentation = item.get("documentation").and_then(extract_markup_text);
            let insert_text = item
                .get("insertText")
                .and_then(Value::as_str)
                .or_else(|| {
                    item.get("textEdit")
                        .and_then(|te| te.get("newText"))
                        .and_then(Value::as_str)
                })
                .unwrap_or(&label)
                .to_string();
            let sort_text = item
                .get("sortText")
                .and_then(Value::as_str)
                .map(ToString::to_string);
            Some(LspCompletionItem {
                label,
                kind_label: kind_label.to_string(),
                detail,
                documentation,
                insert_text,
                sort_text,
            })
        })
        .collect()
}

fn completion_kind_label(kind: Option<u64>) -> &'static str {
    match kind {
        Some(1) => "Text",
        Some(2) => "Method",
        Some(3) => "Func",
        Some(4) => "Ctor",
        Some(5) => "Field",
        Some(6) => "Var",
        Some(7) => "Class",
        Some(8) => "Iface",
        Some(9) => "Mod",
        Some(10) => "Prop",
        Some(13) => "Enum",
        Some(14) => "Key",
        Some(15) => "Snip",
        Some(18) => "Val",
        Some(20) => "Const",
        _ => "Sym",
    }
}

pub fn parse_signature_help(result: &Value) -> Option<LspSignatureHelp> {
    if result.is_null() {
        return None;
    }
    let sigs = result.get("signatures")?.as_array()?;
    let signatures: Vec<LspSignatureInfo> = sigs
        .iter()
        .filter_map(|sig| {
            let label = sig.get("label")?.as_str()?.to_string();
            let documentation = sig.get("documentation").and_then(extract_markup_text);
            let parameters = sig
                .get("parameters")
                .and_then(Value::as_array)
                .map(|arr| {
                    arr.iter()
                        .filter_map(|p| {
                            let lbl = match p.get("label")? {
                                Value::String(s) => s.clone(),
                                Value::Array(range) if range.len() == 2 => {
                                    format!("{}-{}", range[0], range[1])
                                }
                                _ => return None,
                            };
                            Some(LspParameterInfo { label: lbl })
                        })
                        .collect()
                })
                .unwrap_or_default();
            let active_parameter = sig
                .get("activeParameter")
                .and_then(Value::as_u64)
                .map(|n| n as u32);
            Some(LspSignatureInfo {
                label,
                documentation,
                parameters,
                active_parameter,
            })
        })
        .collect();
    if signatures.is_empty() {
        return None;
    }
    Some(LspSignatureHelp {
        signatures,
        active_signature: result
            .get("activeSignature")
            .and_then(Value::as_u64)
            .unwrap_or(0) as usize,
        active_parameter: result
            .get("activeParameter")
            .and_then(Value::as_u64)
            .unwrap_or(0) as usize,
    })
}

pub fn parse_hover(result: &Value) -> Option<LspHoverInfo> {
    if result.is_null() {
        return None;
    }
    let contents = result.get("contents").and_then(extract_hover_contents)?;
    if contents.trim().is_empty() {
        return None;
    }
    let range = result.get("range").and_then(parse_range);
    Some(LspHoverInfo { contents, range })
}

fn extract_hover_contents(value: &Value) -> Option<String> {
    match value {
        Value::String(s) => Some(s.clone()),
        Value::Array(arr) => {
            let parts: Vec<String> = arr.iter().filter_map(extract_hover_contents).collect();
            if parts.is_empty() {
                None
            } else {
                Some(parts.join("\n\n"))
            }
        }
        Value::Object(map) => map
            .get("value")
            .and_then(Value::as_str)
            .map(ToString::to_string),
        _ => None,
    }
}

fn extract_markup_text(value: &Value) -> Option<String> {
    match value {
        Value::String(s) => Some(s.clone()),
        Value::Object(map) => map
            .get("value")
            .and_then(Value::as_str)
            .map(ToString::to_string),
        _ => None,
    }
}

pub fn parse_locations(result: &Value) -> Vec<LspLocation> {
    if result.is_null() {
        return Vec::new();
    }
    if let Some(arr) = result.as_array() {
        return arr.iter().filter_map(parse_single_location).collect();
    }
    parse_single_location(result).into_iter().collect()
}

fn parse_single_location(value: &Value) -> Option<LspLocation> {
    // Handles both `Location` and `LocationLink`.
    if let (Some(uri), Some(range)) = (
        value.get("uri").and_then(Value::as_str),
        value.get("range").and_then(parse_range),
    ) {
        return Some(LspLocation {
            path: uri_to_path(uri)?,
            range,
        });
    }
    if let (Some(uri), Some(range)) = (
        value.get("targetUri").and_then(Value::as_str),
        value
            .get("targetSelectionRange")
            .or_else(|| value.get("targetRange"))
            .and_then(parse_range),
    ) {
        return Some(LspLocation {
            path: uri_to_path(uri)?,
            range,
        });
    }
    None
}

/// Extract text edits for a target document from a `textDocument/codeAction` response.
pub fn parse_organize_imports_edits(result: &Value, target_uri: &str) -> Vec<(LspRange, String)> {
    let Some(actions) = result.as_array() else {
        return Vec::new();
    };
    let mut edits = Vec::new();
    for action in actions {
        let Some(ws_edit) = action.get("edit") else {
            continue;
        };
        if let Some(changes) = ws_edit.get("changes").and_then(Value::as_object)
            && let Some(arr) = changes.get(target_uri).and_then(Value::as_array)
        {
            for edit in arr {
                if let (Some(range), Some(new_text)) = (
                    edit.get("range").and_then(parse_range),
                    edit.get("newText").and_then(Value::as_str),
                ) {
                    edits.push((range, new_text.to_string()));
                }
            }
        }
        if let Some(doc_changes) = ws_edit.get("documentChanges").and_then(Value::as_array) {
            for dc in doc_changes {
                let uri = dc
                    .get("textDocument")
                    .and_then(|td| td.get("uri"))
                    .and_then(Value::as_str);
                if uri == Some(target_uri)
                    && let Some(arr) = dc.get("edits").and_then(Value::as_array)
                {
                    for edit in arr {
                        if let (Some(range), Some(new_text)) = (
                            edit.get("range").and_then(parse_range),
                            edit.get("newText").and_then(Value::as_str),
                        ) {
                            edits.push((range, new_text.to_string()));
                        }
                    }
                }
            }
        }
        if !edits.is_empty() {
            break;
        }
    }
    edits
}

/// Decode LSP delta-encoded `semanticTokens/full` integer array into absolute tokens.
pub fn parse_semantic_tokens(result: &Value) -> Vec<LspSemanticToken> {
    let Some(data) = result.get("data").and_then(Value::as_array) else {
        return Vec::new();
    };
    let mut tokens = Vec::with_capacity(data.len() / 5);
    let mut line: u32 = 0;
    let mut start_char: u32 = 0;
    for chunk in data.as_chunks::<5>().0 {
        let delta_line = chunk[0].as_u64().unwrap_or(0) as u32;
        let delta_start = chunk[1].as_u64().unwrap_or(0) as u32;
        let length = chunk[2].as_u64().unwrap_or(0) as u32;
        let token_type = chunk[3].as_u64().unwrap_or(0) as u32;
        let modifiers = chunk[4].as_u64().unwrap_or(0) as u32;
        if delta_line > 0 {
            line += delta_line;
            start_char = delta_start;
        } else {
            start_char += delta_start;
        }
        tokens.push(LspSemanticToken {
            line,
            start_char,
            length,
            token_type,
            modifiers,
        });
    }
    tokens
}
