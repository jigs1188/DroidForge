//! Logcat parser, crash/ANR detector, bounded ring buffer, and filter engine.

use std::collections::VecDeque;

use chrono::Utc;
use droidforge_domain::{LogEntry, LogLevel};

/// Filter predicate applied over bounded Logcat entries.
#[derive(Debug, Clone, Default)]
pub struct LogFilter {
    pub min_level: Option<LogLevel>,
    pub pid: Option<u32>,
    pub tag_contains: Option<String>,
    pub search: Option<String>,
    pub only_crashes_or_anrs: bool,
}

impl LogFilter {
    pub fn matches(&self, entry: &LogEntry) -> bool {
        if let Some(min) = self.min_level
            && entry.level < min
        {
            return false;
        }
        if let Some(pid) = self.pid
            && entry.pid != pid
        {
            return false;
        }
        if self.only_crashes_or_anrs && !entry.is_crash && !entry.is_anr {
            return false;
        }
        if let Some(tag) = &self.tag_contains
            && !tag.is_empty()
            && !entry.tag.to_lowercase().contains(&tag.to_lowercase())
        {
            return false;
        }
        if let Some(query) = &self.search
            && !query.is_empty()
        {
            let q = query.to_lowercase();
            if !entry.message.to_lowercase().contains(&q) && !entry.tag.to_lowercase().contains(&q)
            {
                return false;
            }
        }
        true
    }
}

/// Parse an Android `logcat -v threadtime` line into a structured [`LogEntry`].
///
/// Format: `MM-DD HH:MM:SS.mmm  PID  TID L TAG: message`
pub fn parse_threadtime_line(raw: &str) -> Option<LogEntry> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.starts_with("--------- beginning of") {
        return None;
    }

    let mut tokens = trimmed.split_whitespace();
    let date_tok = tokens.next()?;
    let time_tok = tokens.next()?;
    let pid_tok = tokens.next()?;
    let tid_tok = tokens.next()?;
    let level_tok = tokens.next()?;

    let pid = pid_tok.parse::<u32>().ok()?;
    let tid = tid_tok.parse::<u32>().ok()?;
    let level_char = level_tok.chars().next()?;
    let level = LogLevel::from_adb_char(level_char);

    // Find tag and message after the level token.
    let level_pos = trimmed.find(level_tok)?;
    let after_level = trimmed[level_pos + level_tok.len()..].trim_start();
    let (tag, message) = match after_level.split_once(':') {
        Some((t, m)) => (t.trim().to_string(), m.trim_start().to_string()),
        None => ("logcat".to_string(), after_level.to_string()),
    };

    let msg_upper = message.to_uppercase();
    let is_crash = msg_upper.contains("FATAL EXCEPTION")
        || msg_upper.contains("FATAL SIGNAL")
        || (tag == "AndroidRuntime" && level >= LogLevel::Error);
    let is_anr = msg_upper.contains("ANR IN ") || msg_upper.contains("INPUT DISPATCHING TIMED OUT");

    Some(LogEntry {
        timestamp_raw: format!("{date_tok} {time_tok}"),
        timestamp: Utc::now(),
        pid,
        tid,
        level,
        tag,
        message,
        is_crash,
        is_anr,
    })
}

/// Format buffered entries into plain text suitable for export.
pub fn export_entries(entries: &[LogEntry]) -> String {
    let mut out = String::with_capacity(entries.len() * 96);
    for e in entries {
        out.push_str(&format!(
            "{} {:>5} {:>5} {} {}: {}\n",
            e.timestamp_raw,
            e.pid,
            e.tid,
            e.level.short(),
            e.tag,
            e.message
        ));
    }
    out
}

/// Fixed-capacity ring buffer for Logcat entries.
#[derive(Debug, Clone)]
pub struct BoundedLogBuffer {
    capacity: usize,
    entries: VecDeque<LogEntry>,
}

impl BoundedLogBuffer {
    pub fn new(capacity: usize) -> Self {
        let capacity = capacity.max(1);
        Self {
            capacity,
            entries: VecDeque::with_capacity(capacity.min(1024)),
        }
    }

    pub fn push(&mut self, entry: LogEntry) {
        if self.entries.len() == self.capacity {
            self.entries.pop_front();
        }
        self.entries.push_back(entry);
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn clear(&mut self) {
        self.entries.clear();
    }

    pub fn snapshot(&self) -> Vec<LogEntry> {
        self.entries.iter().cloned().collect()
    }

    pub fn filtered<'a>(&'a self, filter: &'a LogFilter) -> impl Iterator<Item = &'a LogEntry> {
        self.entries.iter().filter(|e| filter.matches(e))
    }
}

#[cfg(test)]
#[allow(clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn parses_threadtime_and_detects_crash() {
        let raw = "12-22 17:10:04.123  4123  4123 E AndroidRuntime: FATAL EXCEPTION: main";
        let entry = parse_threadtime_line(raw).expect("should parse");
        assert_eq!(entry.pid, 4123);
        assert_eq!(entry.level, LogLevel::Error);
        assert_eq!(entry.tag, "AndroidRuntime");
        assert!(entry.is_crash);
        assert!(!entry.is_anr);
    }

    #[test]
    fn bounded_buffer_evicts_and_filters() {
        let mut buf = BoundedLogBuffer::new(2);
        buf.push(parse_threadtime_line("12-22 10:00:00.001 10 10 I App: first").expect("p1"));
        buf.push(parse_threadtime_line("12-22 10:00:00.002 10 10 W App: second").expect("p2"));
        buf.push(
            parse_threadtime_line("12-22 10:00:00.003 10 10 E App: ANR in com.demo").expect("p3"),
        );
        assert_eq!(buf.len(), 2);
        let filter = LogFilter {
            only_crashes_or_anrs: true,
            ..Default::default()
        };
        assert_eq!(buf.filtered(&filter).count(), 1);
    }
}
