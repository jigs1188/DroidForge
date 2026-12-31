//! Code editor state abstraction with syntax tokenization, tabs, dirty tracking,
//! UTF-8-safe cursor/selection editing primitives, undo/redo stacks, and find/replace.

use std::collections::{BTreeMap, HashSet};
use std::ops::Range;
use std::path::{Path, PathBuf};

/// Supported Android project file languages for syntax highlighting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditorLanguage {
    Kotlin,
    Java,
    Xml,
    Json,
    Toml,
    Gradle,
    JavaScript,
    Web,
    PlainText,
}

impl EditorLanguage {
    pub fn from_path(path: &Path) -> Self {
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default()
            .to_lowercase();
        if name.ends_with(".gradle.kts") || name.ends_with(".gradle") {
            return Self::Gradle;
        }
        match path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or_default()
            .to_lowercase()
            .as_str()
        {
            "kt" | "kts" => Self::Kotlin,
            "java" => Self::Java,
            "xml" => Self::Xml,
            "json" => Self::Json,
            "toml" => Self::Toml,
            "js" | "jsx" | "ts" | "tsx" | "mjs" => Self::JavaScript,
            "css" | "html" => Self::Web,
            _ => Self::PlainText,
        }
    }

    pub fn lsp_language_id(self) -> &'static str {
        match self {
            Self::Kotlin | Self::Gradle => "kotlin",
            Self::Java => "java",
            Self::Xml => "xml",
            Self::Json => "json",
            Self::Toml => "toml",
            Self::JavaScript => "javascript",
            Self::Web => "html",
            Self::PlainText => "plaintext",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Kotlin => "Kotlin",
            Self::Java => "Java",
            Self::Xml => "XML",
            Self::Json => "JSON",
            Self::Toml => "TOML",
            Self::Gradle => "Gradle",
            Self::JavaScript => "JS / TS",
            Self::Web => "Web",
            Self::PlainText => "Plain Text",
        }
    }
}

/// Token classes produced by the lightweight line tokenizer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyntaxTokenKind {
    Plain,
    Keyword,
    StringLit,
    Comment,
    Number,
}

/// Single syntax-highlighted span within a line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyntaxToken {
    pub kind: SyntaxTokenKind,
    pub text: String,
}

/// Classify a single line into lightweight syntax tokens for rendering.
pub fn tokenize_line(line: &str, lang: EditorLanguage) -> Vec<SyntaxToken> {
    let trimmed = line.trim_start();
    if trimmed.starts_with("//")
        || (lang == EditorLanguage::Toml && trimmed.starts_with('#'))
        || (lang == EditorLanguage::Xml && trimmed.starts_with("<!--"))
    {
        return vec![SyntaxToken {
            kind: SyntaxTokenKind::Comment,
            text: line.to_string(),
        }];
    }

    let keywords: &[&str] = match lang {
        EditorLanguage::Kotlin | EditorLanguage::Gradle => &[
            "package",
            "import",
            "class",
            "object",
            "interface",
            "fun",
            "val",
            "var",
            "override",
            "return",
            "if",
            "else",
            "when",
            "for",
            "while",
            "private",
            "public",
            "internal",
            "plugins",
            "android",
            "defaultConfig",
            "dependencies",
            "implementation",
            "true",
            "false",
            "null",
        ],
        EditorLanguage::Java => &[
            "package",
            "import",
            "class",
            "interface",
            "public",
            "private",
            "protected",
            "static",
            "final",
            "void",
            "return",
            "if",
            "else",
            "new",
            "extends",
            "implements",
            "override",
            "true",
            "false",
            "null",
        ],
        EditorLanguage::JavaScript => &[
            "import",
            "export",
            "from",
            "default",
            "const",
            "let",
            "var",
            "function",
            "return",
            "async",
            "await",
            "if",
            "else",
            "for",
            "while",
            "switch",
            "case",
            "break",
            "try",
            "catch",
            "class",
            "new",
            "true",
            "false",
            "null",
            "undefined",
        ],
        EditorLanguage::Toml | EditorLanguage::Json => &["true", "false", "null"],
        _ => &[],
    };

    let mut tokens = Vec::new();
    let mut chars = line.char_indices().peekable();
    while let Some((idx, ch)) = chars.next() {
        if ch == '"'
            || (ch == '\''
                && matches!(
                    lang,
                    EditorLanguage::JavaScript
                        | EditorLanguage::Gradle
                        | EditorLanguage::Toml
                        | EditorLanguage::Web
                ))
            || (ch == '`' && lang == EditorLanguage::JavaScript)
        {
            let quote = ch;
            let start = idx;
            let mut end = idx + ch.len_utf8();
            let mut escaped = false;
            for (next_idx, next_ch) in chars.by_ref() {
                end = next_idx + next_ch.len_utf8();
                if escaped {
                    escaped = false;
                    continue;
                }
                if next_ch == '\\' {
                    escaped = true;
                    continue;
                }
                if next_ch == quote {
                    break;
                }
            }
            tokens.push(SyntaxToken {
                kind: SyntaxTokenKind::StringLit,
                text: line[start..end].to_string(),
            });
        } else if ch.is_ascii_alphanumeric() || ch == '_' {
            let start = idx;
            let mut end = idx + ch.len_utf8();
            while let Some(&(next_idx, next_ch)) = chars.peek() {
                if next_ch.is_ascii_alphanumeric() || next_ch == '_' {
                    end = next_idx + next_ch.len_utf8();
                    chars.next();
                } else {
                    break;
                }
            }
            let word = &line[start..end];
            let kind = if word.chars().all(|c| c.is_ascii_digit()) {
                SyntaxTokenKind::Number
            } else if keywords.contains(&word) {
                SyntaxTokenKind::Keyword
            } else {
                SyntaxTokenKind::Plain
            };
            tokens.push(SyntaxToken {
                kind,
                text: word.to_string(),
            });
        } else {
            tokens.push(SyntaxToken {
                kind: SyntaxTokenKind::Plain,
                text: ch.to_string(),
            });
        }
    }
    tokens
}

/// Snapshot stored on undo/redo stacks.
#[derive(Debug, Clone)]
struct EditSnapshot {
    content: String,
    cursor: usize,
}

/// Single open document tab tracked by the editor workspace.
#[derive(Debug, Clone)]
pub struct EditorTab {
    pub path: PathBuf,
    pub language: EditorLanguage,
    pub content: String,
    pub cursor: usize,
    pub selection_anchor: Option<usize>,
    pub is_dirty: bool,
    undo_stack: Vec<EditSnapshot>,
    redo_stack: Vec<EditSnapshot>,
}

impl EditorTab {
    pub fn open_from_disk(path: PathBuf) -> std::io::Result<Self> {
        let content = std::fs::read_to_string(&path)?;
        let language = EditorLanguage::from_path(&path);
        Ok(Self {
            path,
            language,
            content,
            cursor: 0,
            selection_anchor: None,
            is_dirty: false,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
        })
    }

    pub fn save_to_disk(&mut self) -> std::io::Result<()> {
        std::fs::write(&self.path, &self.content)?;
        self.is_dirty = false;
        Ok(())
    }

    pub fn save_as_to_disk(&mut self, new_path: PathBuf) -> std::io::Result<()> {
        std::fs::write(&new_path, &self.content)?;
        self.language = EditorLanguage::from_path(&new_path);
        self.path = new_path;
        self.is_dirty = false;
        Ok(())
    }

    pub fn line_count(&self) -> usize {
        self.content.lines().count().max(1)
    }

    fn push_undo(&mut self) {
        self.undo_stack.push(EditSnapshot {
            content: self.content.clone(),
            cursor: self.cursor,
        });
        self.redo_stack.clear();
    }

    fn selection_range(&self) -> Option<Range<usize>> {
        let anchor = self.selection_anchor?;
        if anchor == self.cursor {
            return None;
        }
        let (start, end) = if anchor < self.cursor {
            (anchor, self.cursor)
        } else {
            (self.cursor, anchor)
        };
        Some(start..end)
    }

    pub fn selected_text(&self) -> Option<&str> {
        self.selection_range().and_then(|r| self.content.get(r))
    }

    pub fn select_all(&mut self) {
        self.selection_anchor = Some(0);
        self.cursor = self.content.len();
    }

    pub fn cut_selection(&mut self) -> Option<String> {
        let range = self.selection_range()?;
        let cut = self.content.get(range.clone())?.to_string();
        self.push_undo();
        self.content.replace_range(range.clone(), "");
        self.cursor = range.start;
        self.selection_anchor = None;
        self.is_dirty = true;
        Some(cut)
    }

    pub fn move_home(&mut self, extend_selection: bool) {
        self.selection_anchor = if extend_selection {
            self.selection_anchor.or(Some(self.cursor))
        } else {
            None
        };
        let line_start = self.content[..self.cursor]
            .rfind('\n')
            .map(|idx| idx + 1)
            .unwrap_or(0);
        self.cursor = line_start;
    }

    pub fn move_end(&mut self, extend_selection: bool) {
        self.selection_anchor = if extend_selection {
            self.selection_anchor.or(Some(self.cursor))
        } else {
            None
        };
        let line_end = self.content[self.cursor..]
            .find('\n')
            .map(|offset| self.cursor + offset)
            .unwrap_or(self.content.len());
        self.cursor = line_end;
    }

    pub fn move_up(&mut self, extend_selection: bool) {
        let (line, col) = self.cursor_line_col();
        if line <= 1 {
            self.move_home(extend_selection);
            return;
        }
        self.selection_anchor = if extend_selection {
            self.selection_anchor.or(Some(self.cursor))
        } else {
            None
        };
        let target_line = line - 1;
        let mut cur_line = 1;
        let mut start = 0;
        for (i, b) in self.content.bytes().enumerate() {
            if cur_line == target_line {
                start = i;
                break;
            }
            if b == b'\n' {
                cur_line += 1;
            }
        }
        let end = self.content[start..]
            .find('\n')
            .map(|o| start + o)
            .unwrap_or(self.content.len());
        let target = self.content[start..end]
            .char_indices()
            .nth(col.saturating_sub(1))
            .map(|(o, _)| start + o)
            .unwrap_or(end);
        self.cursor = target;
    }

    pub fn move_down(&mut self, extend_selection: bool) {
        let (line, col) = self.cursor_line_col();
        let total = self.line_count();
        if line >= total {
            self.move_end(extend_selection);
            return;
        }
        self.selection_anchor = if extend_selection {
            self.selection_anchor.or(Some(self.cursor))
        } else {
            None
        };
        let target_line = line + 1;
        let mut cur_line = 1;
        let mut start = self.content.len();
        for (i, b) in self.content.bytes().enumerate() {
            if cur_line == target_line {
                start = i;
                break;
            }
            if b == b'\n' {
                cur_line += 1;
            }
        }
        let end = self.content[start..]
            .find('\n')
            .map(|o| start + o)
            .unwrap_or(self.content.len());
        let target = self.content[start..end]
            .char_indices()
            .nth(col.saturating_sub(1))
            .map(|(o, _)| start + o)
            .unwrap_or(end);
        self.cursor = target;
    }

    pub fn unindent_current_line(&mut self) -> bool {
        let line_start = self.content[..self.cursor]
            .rfind('\n')
            .map(|idx| idx + 1)
            .unwrap_or(0);
        let rest = &self.content[line_start..];
        let remove = if rest.starts_with("    ") {
            4
        } else if rest.starts_with('\t') {
            1
        } else {
            rest.bytes().take(4).take_while(|&b| b == b' ').count()
        };
        if remove == 0 {
            return false;
        }
        self.push_undo();
        self.content
            .replace_range(line_start..line_start + remove, "");
        if self.cursor >= line_start {
            self.cursor = self.cursor.saturating_sub(remove).max(line_start);
        }
        self.is_dirty = true;
        true
    }

    #[allow(dead_code)]
    pub fn select_word_at_cursor(&mut self) {
        let is_word = |c: char| c.is_ascii_alphanumeric() || c == '_';
        let start = self.content[..self.cursor]
            .char_indices()
            .rev()
            .take_while(|(_, c)| is_word(*c))
            .last()
            .map(|(i, _)| i)
            .unwrap_or(self.cursor);
        let end = self.content[self.cursor..]
            .char_indices()
            .take_while(|(_, c)| is_word(*c))
            .last()
            .map(|(i, c)| self.cursor + i + c.len_utf8())
            .unwrap_or(self.cursor);
        if start < end {
            self.selection_anchor = Some(start);
            self.cursor = end;
        }
    }

    pub fn matching_bracket_at_cursor(&self) -> Option<char> {
        let ch = self.content[self.cursor..].chars().next()?;
        match ch {
            '(' => Some(')'),
            ')' => Some('('),
            '{' => Some('}'),
            '}' => Some('{'),
            '[' => Some(']'),
            ']' => Some('['),
            _ => None,
        }
    }

    pub fn cursor_line_col(&self) -> (usize, usize) {
        let before = &self.content[..self.cursor.min(self.content.len())];
        let line = before.bytes().filter(|&b| b == b'\n').count() + 1;
        let col = before
            .rfind('\n')
            .map(|idx| before[idx + 1..].chars().count() + 1)
            .unwrap_or_else(|| before.chars().count() + 1);
        (line, col)
    }

    /// Move cursor directly to a zero-based `(line, char_col)` position, clamping cleanly.
    pub fn set_cursor_line_col(&mut self, target_line: usize, target_col: usize) {
        let mut cur_line = 0usize;
        let mut line_start = 0usize;
        for (i, b) in self.content.bytes().enumerate() {
            if cur_line == target_line {
                line_start = i;
                break;
            }
            if b == b'\n' {
                cur_line += 1;
                line_start = i + 1;
            }
        }
        let line_end = self.content[line_start..]
            .find('\n')
            .map(|o| line_start + o)
            .unwrap_or(self.content.len());
        let byte_pos = self.content[line_start..line_end]
            .char_indices()
            .nth(target_col)
            .map(|(o, _)| line_start + o)
            .unwrap_or(line_end);
        self.cursor = byte_pos;
        self.selection_anchor = None;
    }

    pub fn move_left(&mut self, extend_selection: bool) {
        self.selection_anchor = if extend_selection {
            self.selection_anchor.or(Some(self.cursor))
        } else {
            None
        };
        if let Some((prev, _)) = self.content[..self.cursor].char_indices().next_back() {
            self.cursor = prev;
        }
    }

    pub fn move_right(&mut self, extend_selection: bool) {
        self.selection_anchor = if extend_selection {
            self.selection_anchor.or(Some(self.cursor))
        } else {
            None
        };
        if let Some(ch) = self.content[self.cursor..].chars().next() {
            self.cursor += ch.len_utf8();
        }
    }

    pub fn insert_text(&mut self, text: &str) {
        if text.is_empty() && self.selection_range().is_none() {
            return;
        }
        self.push_undo();
        if let Some(range) = self.selection_range() {
            self.content.replace_range(range.clone(), text);
            self.cursor = range.start + text.len();
            self.selection_anchor = None;
        } else {
            self.content.insert_str(self.cursor, text);
            self.cursor += text.len();
        }
        self.is_dirty = true;
    }

    pub fn backspace(&mut self) -> bool {
        if let Some(range) = self.selection_range() {
            self.push_undo();
            self.content.replace_range(range.clone(), "");
            self.cursor = range.start;
            self.selection_anchor = None;
            self.is_dirty = true;
            return true;
        }
        let Some((prev, _)) = self.content[..self.cursor].char_indices().next_back() else {
            return false;
        };
        self.push_undo();
        self.content.replace_range(prev..self.cursor, "");
        self.cursor = prev;
        self.is_dirty = true;
        true
    }

    pub fn delete_forward(&mut self) -> bool {
        if let Some(range) = self.selection_range() {
            self.push_undo();
            self.content.replace_range(range.clone(), "");
            self.cursor = range.start;
            self.selection_anchor = None;
            self.is_dirty = true;
            return true;
        }
        let Some(ch) = self.content[self.cursor..].chars().next() else {
            return false;
        };
        let end = self.cursor + ch.len_utf8();
        self.push_undo();
        self.content.replace_range(self.cursor..end, "");
        self.is_dirty = true;
        true
    }

    #[allow(dead_code)]
    pub fn find_all(&self, needle: &str) -> Vec<Range<usize>> {
        if needle.is_empty() {
            return Vec::new();
        }
        self.content
            .match_indices(needle)
            .map(|(start, matched)| start..start + matched.len())
            .collect()
    }

    #[allow(dead_code)]
    pub fn replace_all(&mut self, needle: &str, replacement: &str) -> usize {
        if needle.is_empty() {
            return 0;
        }
        let count = self.content.matches(needle).count();
        if count > 0 {
            self.push_undo();
            self.content = self.content.replace(needle, replacement);
            self.cursor = self.cursor.min(self.content.len());
            self.selection_anchor = None;
            self.is_dirty = true;
        }
        count
    }

    pub fn undo(&mut self) -> bool {
        if let Some(prev) = self.undo_stack.pop() {
            self.redo_stack.push(EditSnapshot {
                content: self.content.clone(),
                cursor: self.cursor,
            });
            self.content = prev.content;
            self.cursor = prev.cursor.min(self.content.len());
            self.selection_anchor = None;
            self.is_dirty = true;
            true
        } else {
            false
        }
    }

    pub fn redo(&mut self) -> bool {
        if let Some(next) = self.redo_stack.pop() {
            self.undo_stack.push(EditSnapshot {
                content: self.content.clone(),
                cursor: self.cursor,
            });
            self.content = next.content;
            self.cursor = next.cursor.min(self.content.len());
            self.selection_anchor = None;
            self.is_dirty = true;
            true
        } else {
            false
        }
    }

    /// Convert the current UTF-8 cursor byte offset to a zero-based LSP UTF-16 `(line, character)`.
    pub fn cursor_lsp_position(&self) -> (u32, u32) {
        let clamped = self.cursor.min(self.content.len());
        let mut line: u32 = 0;
        let mut character: u32 = 0;
        for ch in self.content[..clamped].chars() {
            if ch == '\n' {
                line += 1;
                character = 0;
            } else if ch != '\r' {
                character += ch.len_utf16() as u32;
            }
        }
        (line, character)
    }

    /// Move the cursor to a zero-based LSP UTF-16 `(line, character)` position.
    pub fn set_cursor_lsp_position(&mut self, line: u32, character: u32) {
        let mut cur_line: u32 = 0;
        let mut cur_utf16: u32 = 0;
        for (idx, ch) in self.content.char_indices() {
            if cur_line == line && cur_utf16 >= character {
                self.cursor = idx;
                self.selection_anchor = None;
                return;
            }
            if ch == '\n' {
                if cur_line == line {
                    self.cursor = idx;
                    self.selection_anchor = None;
                    return;
                }
                cur_line += 1;
                cur_utf16 = 0;
            } else if ch != '\r' {
                cur_utf16 += ch.len_utf16() as u32;
            }
        }
        self.cursor = self.content.len();
        self.selection_anchor = None;
    }

    /// Return the identifier prefix immediately preceding the cursor for completion replacement.
    pub fn word_prefix_at_cursor(&self) -> Range<usize> {
        let is_word = |c: char| c.is_ascii_alphanumeric() || c == '_';
        let start = self.content[..self.cursor.min(self.content.len())]
            .char_indices()
            .rev()
            .take_while(|(_, c)| is_word(*c))
            .last()
            .map(|(i, _)| i)
            .unwrap_or(self.cursor);
        start..self.cursor.min(self.content.len())
    }

    /// Insert an accepted LSP completion item, replacing the identifier prefix before the cursor.
    pub fn apply_completion_insert(&mut self, insert_text: &str) {
        let range = self.word_prefix_at_cursor();
        self.push_undo();
        self.content.replace_range(range.clone(), insert_text);
        self.cursor = range.start + insert_text.len();
        self.selection_anchor = None;
        self.is_dirty = true;
    }

    /// Apply a batch of LSP text edits (e.g. from Organize Imports) in reverse document order.
    pub fn apply_lsp_edits(&mut self, mut edits: Vec<(droidforge_domain::LspRange, String)>) {
        if edits.is_empty() {
            return;
        }
        self.push_undo();
        edits.sort_by(|a, b| {
            b.0.start
                .line
                .cmp(&a.0.start.line)
                .then(b.0.start.character.cmp(&a.0.start.character))
        });
        for (range, new_text) in edits {
            let start = lsp_pos_to_byte(&self.content, range.start.line, range.start.character);
            let end = lsp_pos_to_byte(&self.content, range.end.line, range.end.character);
            if start <= end && end <= self.content.len() {
                self.content.replace_range(start..end, &new_text);
            }
        }
        self.cursor = self.cursor.min(self.content.len());
        self.selection_anchor = None;
        self.is_dirty = true;
    }

    pub fn display_title(&self) -> String {
        let base = self
            .path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "untitled".to_string());
        if self.is_dirty {
            format!("{base} *")
        } else {
            base
        }
    }
}

/// Multi-tab editor model decoupled from the GPUI renderer.
#[derive(Debug, Default, Clone)]
pub struct EditorWorkspace {
    pub tabs: Vec<EditorTab>,
    pub active_index: Option<usize>,
}

impl EditorWorkspace {
    pub fn open_file(&mut self, path: PathBuf) -> std::io::Result<()> {
        if let Some(idx) = self.tabs.iter().position(|t| t.path == path) {
            self.active_index = Some(idx);
            return Ok(());
        }
        let tab = EditorTab::open_from_disk(path)?;
        self.tabs.push(tab);
        self.active_index = Some(self.tabs.len() - 1);
        Ok(())
    }

    #[allow(dead_code)]
    pub fn has_unsaved_changes(&self) -> bool {
        self.tabs.iter().any(|t| t.is_dirty)
    }

    pub fn active_tab(&self) -> Option<&EditorTab> {
        self.active_index.and_then(|i| self.tabs.get(i))
    }

    pub fn active_tab_mut(&mut self) -> Option<&mut EditorTab> {
        self.active_index.and_then(|i| self.tabs.get_mut(i))
    }

    pub fn close_tab(&mut self, index: usize) -> Option<EditorTab> {
        if index >= self.tabs.len() {
            return None;
        }
        let removed = self.tabs.remove(index);
        self.active_index = if self.tabs.is_empty() {
            None
        } else {
            Some(index.min(self.tabs.len() - 1))
        };
        Some(removed)
    }
}

/// Collect readable source/config files inside a project root, skipping build caches.
pub fn list_project_files(root: &Path, max_files: usize) -> Vec<PathBuf> {
    let mut results = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        if results.len() >= max_files {
            break;
        }
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        let mut sorted: Vec<_> = entries.filter_map(Result::ok).collect();
        sorted.sort_by_key(|e| e.file_name());
        for entry in sorted {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().to_string();
            if path.is_dir() {
                let is_generated_public =
                    name == "public" && dir.file_name().and_then(|n| n.to_str()) == Some("assets");
                if !is_generated_public
                    && !matches!(
                        name.as_str(),
                        ".git"
                            | ".gradle"
                            | ".idea"
                            | ".cxx"
                            | ".kotlin"
                            | ".impeccable"
                            | "build"
                            | "dist"
                            | "out"
                            | "target"
                            | "node_modules"
                    )
                {
                    stack.push(path);
                }
            } else {
                let ext = path
                    .extension()
                    .and_then(|e| e.to_str())
                    .unwrap_or_default()
                    .to_lowercase();
                let include =
                    !matches!(EditorLanguage::from_path(&path), EditorLanguage::PlainText)
                        || matches!(ext.as_str(), "md" | "properties" | "pro");
                if include {
                    results.push(path);
                    if results.len() >= max_files {
                        break;
                    }
                }
            }
        }
    }
    results.sort_by_key(|p| {
        let s = p.to_string_lossy().to_lowercase();
        let rank = if s.ends_with("mainactivity.kt") || s.ends_with("mainactivity.java") {
            0u8
        } else if s.ends_with("app.jsx")
            || s.ends_with("app.tsx")
            || s.contains("src\\main\\")
            || s.contains("src/main/")
        {
            if s.contains("\\res\\") || s.contains("/res/") {
                4
            } else {
                1
            }
        } else if s.ends_with(".gradle.kts") || s.ends_with(".gradle") {
            2
        } else if s.contains("\\src\\") || s.contains("/src/") {
            3
        } else {
            5
        };
        (rank, s)
    });
    results
}

/// Flattened visual row for the VS Code-style collapsible folder tree in the sidebar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileTreeRow {
    pub depth: usize,
    pub name: String,
    pub rel_path: String,
    pub is_dir: bool,
    pub expanded: bool,
    pub full_path: PathBuf,
    pub file_count: usize,
}

#[derive(Default)]
struct FileTreeNode {
    subdirs: BTreeMap<String, FileTreeNode>,
    files: Vec<(String, String, PathBuf)>,
}

impl FileTreeNode {
    fn total_files(&self) -> usize {
        self.files.len() + self.subdirs.values().map(Self::total_files).sum::<usize>()
    }
}

/// Compute normalized forward-slash relative path segments for `file` under `root`.
pub fn ancestor_rel_dirs(root: &Path, file: &Path) -> Vec<String> {
    let Ok(rel) = file.strip_prefix(root) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut acc = String::new();
    if let Some(parent) = rel.parent() {
        for comp in parent.components() {
            let seg = comp.as_os_str().to_string_lossy();
            if seg.is_empty() {
                continue;
            }
            if !acc.is_empty() {
                acc.push('/');
            }
            acc.push_str(&seg);
            out.push(acc.clone());
        }
    }
    out
}

/// Seed sensible initial expanded folders: root source folders + path to the entry file,
/// leaving secondary trees (`res/`, tests, plugin wrappers) collapsed by default.
pub fn default_expanded_explorer_dirs(root: &Path, files: &[PathBuf]) -> HashSet<String> {
    let mut expanded = HashSet::new();
    for file in files {
        if let Ok(rel) = file.strip_prefix(root)
            && let Some(first) = rel.components().next()
        {
            let name = first.as_os_str().to_string_lossy().to_string();
            if matches!(name.as_str(), "app" | "client" | "src" | "gradle") {
                expanded.insert(name);
            }
        }
    }
    if let Some(entry) = files.iter().find(|p| {
        p.file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n == "MainActivity.kt" || n == "MainActivity.java" || n == "App.jsx")
    }) {
        for anc in ancestor_rel_dirs(root, entry) {
            expanded.insert(anc);
        }
    } else if let Some(first) = files.first() {
        for anc in ancestor_rel_dirs(root, first) {
            expanded.insert(anc);
        }
    }
    expanded
}

/// Build an ordered list of VS Code-style tree rows (folders first, single-child folder compaction).
pub fn build_explorer_tree_rows(
    project_root: Option<&Path>,
    files: &[PathBuf],
    expanded_dirs: &HashSet<String>,
    filter_query: &str,
) -> Vec<FileTreeRow> {
    let q = filter_query.trim().to_lowercase();
    let force_expand = !q.is_empty();
    let mut tree = FileTreeNode::default();

    for path in files {
        let rel = project_root
            .and_then(|r| path.strip_prefix(r).ok())
            .unwrap_or(path.as_path());
        let rel_norm = rel.to_string_lossy().replace('\\', "/");
        if force_expand && !rel_norm.to_lowercase().contains(&q) {
            continue;
        }
        let parts: Vec<String> = rel_norm
            .split('/')
            .filter(|s| !s.is_empty())
            .map(ToString::to_string)
            .collect();
        let Some((file_name, dir_parts)) = parts.split_last() else {
            continue;
        };
        let mut node = &mut tree;
        for dir in dir_parts {
            node = node.subdirs.entry(dir.clone()).or_default();
        }
        node.files.push((file_name.clone(), rel_norm, path.clone()));
    }

    let mut rows = Vec::new();
    let root_base = project_root.unwrap_or_else(|| Path::new(""));
    flatten_tree_node(
        &tree,
        root_base,
        "",
        0,
        expanded_dirs,
        force_expand,
        &mut rows,
    );
    rows
}

fn flatten_tree_node(
    node: &FileTreeNode,
    project_root: &Path,
    parent_rel: &str,
    depth: usize,
    expanded_dirs: &HashSet<String>,
    force_expand: bool,
    out: &mut Vec<FileTreeRow>,
) {
    let mut subdirs: Vec<(&String, &FileTreeNode)> = node.subdirs.iter().collect();
    subdirs.sort_by_key(|(name, _)| name.to_lowercase());

    for (dir_name, child) in subdirs {
        // VS Code-style compactFolders: merge single-subdir chains that hold no direct files.
        let mut compacted_name = dir_name.clone();
        let mut compacted_rel = if parent_rel.is_empty() {
            dir_name.clone()
        } else {
            format!("{parent_rel}/{dir_name}")
        };
        let mut cur = child;
        while cur.files.is_empty() && cur.subdirs.len() == 1 {
            if let Some((next_name, next_node)) = cur.subdirs.iter().next() {
                compacted_name.push('/');
                compacted_name.push_str(next_name);
                compacted_rel.push('/');
                compacted_rel.push_str(next_name);
                cur = next_node;
            } else {
                break;
            }
        }

        let is_expanded = force_expand || expanded_dirs.contains(&compacted_rel);
        out.push(FileTreeRow {
            depth,
            name: compacted_name,
            rel_path: compacted_rel.clone(),
            is_dir: true,
            expanded: is_expanded,
            full_path: project_root.join(&compacted_rel),
            file_count: cur.total_files(),
        });
        if is_expanded {
            flatten_tree_node(
                cur,
                project_root,
                &compacted_rel,
                depth + 1,
                expanded_dirs,
                force_expand,
                out,
            );
        }
    }

    let mut files = node.files.clone();
    files.sort_by_key(|(name, _, _)| name.to_lowercase());
    for (file_name, rel_path, full_path) in files {
        out.push(FileTreeRow {
            depth,
            name: file_name,
            rel_path,
            is_dir: false,
            expanded: false,
            full_path,
            file_count: 1,
        });
    }
}

fn lsp_pos_to_byte(text: &str, line: u32, character: u32) -> usize {
    let mut cur_line: u32 = 0;
    let mut cur_utf16: u32 = 0;
    for (idx, ch) in text.char_indices() {
        if cur_line == line && cur_utf16 >= character {
            return idx;
        }
        if ch == '\n' {
            if cur_line == line {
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

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_tab(content: &str) -> EditorTab {
        EditorTab {
            path: PathBuf::from("App.kt"),
            language: EditorLanguage::Kotlin,
            content: content.to_string(),
            cursor: 0,
            selection_anchor: None,
            is_dirty: false,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
        }
    }

    #[test]
    fn tokenizes_kotlin_keywords_and_strings() {
        let tokens = tokenize_line("val name = \"DroidForge\"", EditorLanguage::Kotlin);
        assert!(
            tokens
                .iter()
                .any(|t| t.kind == SyntaxTokenKind::Keyword && t.text == "val")
        );
        assert!(
            tokens
                .iter()
                .any(|t| t.kind == SyntaxTokenKind::StringLit && t.text == "\"DroidForge\"")
        );
    }

    #[test]
    fn handles_escaped_quotes_and_unicode_in_strings() {
        let tokens = tokenize_line("val msg = \"hello \\\"नमस्ते\\\"!\"", EditorLanguage::Kotlin);
        assert!(
            tokens.iter().any(
                |t| t.kind == SyntaxTokenKind::StringLit && t.text == "\"hello \\\"नमस्ते\\\"!\""
            )
        );
    }

    #[test]
    fn tracks_dirty_state_undo_and_redo_on_replace() {
        let mut tab = sample_tab("val x = foo\n");
        assert_eq!(tab.replace_all("foo", "bar"), 1);
        assert!(tab.is_dirty);
        assert!(tab.undo());
        assert_eq!(tab.content, "val x = foo\n");
        assert!(tab.redo());
        assert_eq!(tab.content, "val x = bar\n");
    }

    #[test]
    fn supports_utf8_cursor_selection_insert_and_delete() {
        let mut tab = sample_tab("aनमस्तेb");
        tab.move_right(false);
        tab.move_right(true);
        assert_eq!(tab.selected_text(), Some("न"));
        tab.insert_text("X");
        assert_eq!(tab.content, "aXमस्तेb");
        assert!(tab.backspace());
        assert_eq!(tab.content, "aमस्तेb");
        assert!(tab.delete_forward());
        assert_eq!(tab.content, "aस्तेb");
        tab.select_all();
        assert_eq!(tab.selected_text(), Some("aस्तेb"));
    }

    #[test]
    fn detects_gradle_and_toml_languages() {
        assert_eq!(
            EditorLanguage::from_path(Path::new("build.gradle.kts")),
            EditorLanguage::Gradle
        );
        assert_eq!(
            EditorLanguage::from_path(Path::new("libs.versions.toml")),
            EditorLanguage::Toml
        );
    }

    #[test]
    fn supports_home_end_cut_and_cursor_line_col() {
        let mut tab = sample_tab("ab\ncनम");
        tab.move_right(false);
        tab.move_end(false);
        assert_eq!(tab.cursor_line_col(), (1, 3));
        tab.move_right(false); // newline
        tab.move_end(false);
        assert_eq!(tab.cursor_line_col(), (2, 4));
        tab.move_home(true);
        assert_eq!(tab.cut_selection().as_deref(), Some("cनम"));
        assert_eq!(tab.content, "ab\n");
        assert!(tab.is_dirty);
    }

    #[test]
    fn supports_multiline_up_down_unindent_word_and_bracket() {
        let mut tab = sample_tab("    fun alpha() {\n    val beta = 1\n}");
        tab.cursor = 4;
        tab.move_down(false);
        assert_eq!(tab.cursor_line_col(), (2, 5));
        assert!(tab.unindent_current_line());
        assert_eq!(tab.cursor_line_col(), (2, 1));
        tab.move_up(false);
        assert_eq!(tab.cursor_line_col(), (1, 1));
        tab.cursor = 8; // inside "alpha"
        tab.select_word_at_cursor();
        assert_eq!(tab.selected_text(), Some("alpha"));
        tab.cursor = 16; // '{'
        assert_eq!(tab.matching_bracket_at_cursor(), Some('}'));
    }

    #[test]
    fn finds_all_occurrences() {
        let tab = sample_tab("fun a() {} fun b() {}");
        assert_eq!(tab.find_all("fun").len(), 2);
        assert!(tab.find_all("").is_empty());
    }

    #[test]
    #[allow(clippy::expect_used)]
    fn applies_lsp_completion_prefix_and_organize_imports_edits() {
        let mut tab = sample_tab("import java.util.Date\nfun main() {\n    pri\n}");
        tab.cursor = tab.content.find("pri").expect("pri") + 3;
        tab.apply_completion_insert("println()");
        assert!(tab.content.contains("    println()\n"));

        tab.apply_lsp_edits(vec![(
            droidforge_domain::LspRange {
                start: droidforge_domain::LspPosition {
                    line: 0,
                    character: 0,
                },
                end: droidforge_domain::LspPosition {
                    line: 1,
                    character: 0,
                },
            },
            String::new(),
        )]);
        assert!(!tab.content.contains("java.util.Date"));
        assert!(tab.content.starts_with("fun main()"));
    }

    #[test]
    fn sets_cursor_by_line_and_column_and_detects_web_languages() {
        let mut tab = sample_tab("import App\nfunction demo() {\n  return 1\n}");
        tab.set_cursor_line_col(1, 8);
        assert_eq!(tab.cursor_line_col(), (2, 9));
        tab.set_cursor_line_col(99, 999);
        assert_eq!(tab.cursor_line_col(), (4, 2));

        assert_eq!(
            EditorLanguage::from_path(Path::new("client/src/App.jsx")),
            EditorLanguage::JavaScript
        );
        assert_eq!(
            EditorLanguage::from_path(Path::new("client/src/index.css")),
            EditorLanguage::Web
        );
        let tokens = tokenize_line("export const x = 'ok'", EditorLanguage::JavaScript);
        assert!(
            tokens
                .iter()
                .any(|t| t.kind == SyntaxTokenKind::Keyword && t.text == "export")
        );
        assert!(tokens.iter().any(|t| t.kind == SyntaxTokenKind::StringLit));
    }

    #[test]
    fn lists_project_files_prioritizing_sources_and_skipping_generated_assets()
    -> std::io::Result<()> {
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(1);
        let tmp = std::env::temp_dir().join(format!("df_editor_files_{unique}"));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(tmp.join("client/src"))?;
        std::fs::create_dir_all(tmp.join("client/dist"))?;
        std::fs::create_dir_all(tmp.join("client/android/app/src/main/assets/public"))?;
        std::fs::create_dir_all(tmp.join("client/android/app/src/main/java/app"))?;

        std::fs::write(
            tmp.join("client/src/App.jsx"),
            "export default function App() {}",
        )?;
        std::fs::write(
            tmp.join("client/android/app/src/main/java/app/MainActivity.java"),
            "class MainActivity {}",
        )?;
        std::fs::write(tmp.join("client/dist/bundle.js"), "console.log(1)")?;
        std::fs::write(
            tmp.join("client/android/app/src/main/assets/public/chunk.js"),
            "console.log(2)",
        )?;

        let files = list_project_files(&tmp, 100);
        let _ = std::fs::remove_dir_all(&tmp);

        let paths: Vec<String> = files
            .iter()
            .map(|p| p.to_string_lossy().replace('\\', "/"))
            .collect();
        assert!(
            paths
                .first()
                .is_some_and(|p| p.ends_with("MainActivity.java"))
        );
        assert!(paths.iter().any(|p| p.ends_with("client/src/App.jsx")));
        assert!(
            !paths
                .iter()
                .any(|p| p.contains("/dist/") || p.contains("/assets/public/"))
        );
        Ok(())
    }

    #[test]
    fn builds_vscode_compact_folder_tree_with_expand_collapse_and_filter() {
        let root = Path::new("/proj");
        let files = vec![
            root.join("package.json"),
            root.join("README.md"),
            root.join("client/package.json"),
            root.join("client/android/app/src/main/java/app/whisper/MainActivity.java"),
            root.join("client/android/app/build.gradle"),
            root.join("client/src/App.jsx"),
            root.join("client/src/components/Decoy.jsx"),
            root.join("server/index.js"),
        ];
        let expanded = default_expanded_explorer_dirs(root, &files);
        let rows = build_explorer_tree_rows(Some(root), &files, &expanded, "");

        // Top folder `client` is expanded -> shows `android` and `src` folders cleanly
        assert!(
            rows.iter()
                .any(|r| r.is_dir && r.name == "client" && r.depth == 0 && r.expanded)
        );
        // Single-child directory chain is compacted into one clean VS Code folder row!
        assert!(
            rows.iter()
                .any(|r| r.is_dir && r.name == "src/main/java/app/whisper")
        );
        // Active entry file `MainActivity.java` is visible at the leaf
        assert!(
            rows.iter()
                .any(|r| !r.is_dir && r.name == "MainActivity.java")
        );
        // Unrelated `server` stays collapsed by default
        assert!(
            rows.iter()
                .any(|r| r.is_dir && r.name == "server" && !r.expanded)
        );
        assert!(!rows.iter().any(|r| !r.is_dir && r.name == "index.js"));
        // Collapsing `client/src` hides `components/Decoy.jsx` when unfiltered
        assert!(!rows.iter().any(|r| !r.is_dir && r.name == "Decoy.jsx"));

        // Non-empty filter auto-expands matching branches
        let filtered = build_explorer_tree_rows(Some(root), &files, &HashSet::new(), "decoy");
        assert!(filtered.iter().any(|r| !r.is_dir && r.name == "Decoy.jsx"));
        assert!(filtered.iter().all(|r| r.is_dir || r.name == "Decoy.jsx"));
    }
}
