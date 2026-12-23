//! Shared cross-platform utilities for DroidForge.
//!
//! No UI, database, or process-spawning dependencies belong here.

use std::env;
use std::path::{Path, PathBuf};

use directories::ProjectDirs;
use thiserror::Error;

/// Standard application paths derived from the host operating system.
#[derive(Debug, Clone)]
pub struct AppPaths {
    pub config_dir: PathBuf,
    pub data_dir: PathBuf,
    pub cache_dir: PathBuf,
    pub database_path: PathBuf,
}

#[derive(Debug, Error)]
pub enum UtilError {
    #[error("unable to determine platform application directories")]
    ProjectDirsUnavailable,
}

impl AppPaths {
    /// Resolve OS-appropriate directories (XDG on Linux, App Support on macOS, AppData on Windows).
    pub fn resolve() -> Result<Self, UtilError> {
        let dirs = ProjectDirs::from("dev", "droidforge", "DroidForge")
            .ok_or(UtilError::ProjectDirsUnavailable)?;

        let config_dir = dirs.config_dir().to_path_buf();
        let data_dir = dirs.data_local_dir().to_path_buf();
        let cache_dir = dirs.cache_dir().to_path_buf();
        let database_path = data_dir.join("droidforge.db");

        Ok(Self {
            config_dir,
            data_dir,
            cache_dir,
            database_path,
        })
    }

    /// Construct paths rooted at a custom directory (useful for tests and portable mode).
    pub fn from_root(root: impl AsRef<Path>) -> Self {
        let root = root.as_ref();
        let config_dir = root.join("config");
        let data_dir = root.join("data");
        let cache_dir = root.join("cache");
        let database_path = data_dir.join("droidforge.db");
        Self {
            config_dir,
            data_dir,
            cache_dir,
            database_path,
        }
    }
}

/// Platform executable file name helper (e.g. `"adb"` -> `"adb.exe"` on Windows).
pub fn exe_name(base: &str) -> String {
    if cfg!(windows) && !base.ends_with(".exe") {
        format!("{base}.exe")
    } else {
        base.to_string()
    }
}

/// Search `PATH` for an executable matching `base_name` without spawning a shell.
pub fn find_in_path(base_name: &str) -> Option<PathBuf> {
    let target = exe_name(base_name);
    let path_var = env::var_os("PATH")?;
    for dir in env::split_paths(&path_var) {
        let candidate = dir.join(&target);
        if is_executable_file(&candidate) {
            return Some(candidate);
        }
    }
    None
}

/// Check whether `path` points to an existing regular file with executable permission on Unix.
pub fn is_executable_file(path: &Path) -> bool {
    let Ok(meta) = path.metadata() else {
        return false;
    };
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        meta.is_file() && meta.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    {
        meta.is_file()
    }
}

/// Return well-known Android SDK root candidates for the current OS without hardcoding a user path.
pub fn android_sdk_candidates() -> Vec<PathBuf> {
    let mut candidates = Vec::new();
    for var in ["ANDROID_SDK_ROOT", "ANDROID_HOME"] {
        if let Some(val) = env::var_os(var) {
            let p = PathBuf::from(val);
            if !p.as_os_str().is_empty() && !candidates.contains(&p) {
                candidates.push(p);
            }
        }
    }

    if let Some(home) = env::var_os("HOME").or_else(|| env::var_os("USERPROFILE")) {
        let home = PathBuf::from(home);
        #[cfg(target_os = "macos")]
        candidates.push(home.join("Library").join("Android").join("sdk"));
        #[cfg(target_os = "linux")]
        candidates.push(home.join("Android").join("Sdk"));
        #[cfg(target_os = "windows")]
        {
            if let Some(local_app_data) = env::var_os("LOCALAPPDATA") {
                candidates.push(PathBuf::from(local_app_data).join("Android").join("Sdk"));
            }
            candidates.push(
                home.join("AppData")
                    .join("Local")
                    .join("Android")
                    .join("Sdk"),
            );
        }
    }

    candidates
}

/// Truncate a UTF-8 string safely on character boundaries.
pub fn truncate_chars(input: &str, max_chars: usize) -> String {
    if input.chars().count() <= max_chars {
        return input.to_string();
    }
    let mut out: String = input.chars().take(max_chars.saturating_sub(1)).collect();
    out.push('…');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn truncate_handles_multibyte_chars() {
        assert_eq!(truncate_chars("héllo world", 5), "héll…");
        assert_eq!(truncate_chars("short", 10), "short");
    }

    #[test]
    fn app_paths_from_root_builds_expected_layout() {
        let paths = AppPaths::from_root("/tmp/droidforge-test");
        assert!(paths.database_path.ends_with("data/droidforge.db"));
        assert!(paths.config_dir.ends_with("config"));
    }
}
