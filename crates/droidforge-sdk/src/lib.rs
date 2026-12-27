//! Android SDK, JDK, Gradle, and Emulator/AVD discovery & validation service.

use std::env;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use droidforge_domain::{SdkStatus, SdkValidationIssue};
use droidforge_process::{ProcessRunner, ProcessSpec};
use droidforge_util::{android_sdk_candidates, exe_name, find_in_path, is_executable_file};
use tokio_util::sync::CancellationToken;
use tracing::{debug, info};

/// Discovers and validates local Android SDK, JDK, Gradle, and emulator tooling.
#[derive(Debug, Clone)]
pub struct SdkManager {
    override_root: Option<PathBuf>,
    runner: Option<Arc<dyn ProcessRunner>>,
}

impl SdkManager {
    pub fn new(override_root: Option<PathBuf>) -> Self {
        Self {
            override_root,
            runner: None,
        }
    }

    pub fn with_runner(override_root: Option<PathBuf>, runner: Arc<dyn ProcessRunner>) -> Self {
        Self {
            override_root,
            runner: Some(runner),
        }
    }

    /// Perform synchronous filesystem-only SDK discovery.
    pub fn probe(&self) -> SdkStatus {
        let mut status = SdkStatus::not_found();

        if let Some(root) = self.find_sdk_root() {
            status.has_platform_tools = root.join("platform-tools").is_dir();
            status.has_cmdline_tools = root.join("cmdline-tools").is_dir();
            status.sdkmanager_path = find_sdkmanager(&root);
            status.build_tools_versions = list_subdirs(&root.join("build-tools"));
            status.has_build_tools = !status.build_tools_versions.is_empty();
            status.installed_platforms = list_subdirs(&root.join("platforms"));
            let emu_bin = root.join("emulator").join(exe_name("emulator"));
            if is_executable_file(&emu_bin) {
                status.has_emulator = true;
                status.emulator_path = Some(emu_bin);
            }
            status.sdk_root = Some(root);
        }

        status.java_home = env::var_os("JAVA_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_dir());
        status.gradle_path = find_in_path("gradle");
        status.issues = build_validation_issues(&status);
        status
    }

    /// Perform full async probe including `java -version`, `gradle --version`, and `emulator -list-avds`.
    pub async fn probe_full(&self, cancel: CancellationToken) -> (SdkStatus, Vec<String>) {
        let mut status = self.probe();
        let mut avds = Vec::new();

        if let Some(runner) = &self.runner {
            if let Some(java_bin) = status
                .java_home
                .as_ref()
                .map(|h| h.join("bin").join(exe_name("java")))
                .filter(|p| is_executable_file(p))
                .or_else(|| find_in_path("java"))
            {
                let spec = ProcessSpec::new(java_bin)
                    .arg("-version")
                    .timeout(Some(Duration::from_secs(8)));
                if let Ok(out) = runner.run(spec, cancel.clone()).await {
                    let combined = format!("{}\n{}", out.stderr, out.stdout);
                    status.java_version = parse_java_version(&combined);
                }
            }

            if let Some(gradle_bin) = &status.gradle_path {
                let spec = ProcessSpec::new(gradle_bin)
                    .arg("--version")
                    .timeout(Some(Duration::from_secs(10)));
                if let Ok(out) = runner.run(spec, cancel.clone()).await
                    && out.success
                {
                    status.gradle_version = parse_gradle_version(&out.stdout);
                }
            }

            if let Some(emu_bin) = &status.emulator_path {
                let spec = ProcessSpec::new(emu_bin)
                    .arg("-list-avds")
                    .timeout(Some(Duration::from_secs(10)));
                if let Ok(out) = runner.run(spec, cancel).await
                    && out.success
                {
                    avds = parse_avd_list(&out.stdout);
                    debug!(count = avds.len(), "discovered Android AVDs");
                }
            }
        }

        status.issues = build_validation_issues(&status);
        (status, avds)
    }

    /// Launch an Android Virtual Device detached via the discovered `emulator` binary.
    pub async fn launch_emulator(
        &self,
        avd_name: &str,
        cancel: CancellationToken,
    ) -> Result<(), String> {
        let trimmed_avd = avd_name.trim();
        if trimmed_avd.is_empty()
            || trimmed_avd.starts_with('-')
            || trimmed_avd.contains("..")
            || trimmed_avd
                .chars()
                .any(|c| c.is_whitespace() || c.is_control() || matches!(c, '/' | '\\'))
        {
            return Err("Invalid AVD name.".to_string());
        }
        let Some(root) = self.find_sdk_root() else {
            return Err("Android SDK root not found.".to_string());
        };
        let emu_bin = root.join("emulator").join(exe_name("emulator"));
        if !is_executable_file(&emu_bin) {
            return Err(
                "Android emulator binary not found under $ANDROID_SDK_ROOT/emulator.".to_string(),
            );
        }
        info!(avd = %trimmed_avd, "launching emulator");
        let mut cmd = tokio::process::Command::new(emu_bin);
        cmd.arg("-avd").arg(trimmed_avd);
        if cancel.is_cancelled() {
            return Err("Launch cancelled.".to_string());
        }
        cmd.spawn()
            .map(|_| ())
            .map_err(|e| format!("Failed to start emulator '{trimmed_avd}': {e}"))
    }

    fn find_sdk_root(&self) -> Option<PathBuf> {
        if let Some(root) = &self.override_root
            && looks_like_sdk_root(root)
        {
            return Some(root.clone());
        }
        android_sdk_candidates()
            .into_iter()
            .find(|candidate| looks_like_sdk_root(candidate))
    }
}

fn find_sdkmanager(sdk_root: &Path) -> Option<PathBuf> {
    let bin_name = if cfg!(windows) {
        "sdkmanager.bat"
    } else {
        "sdkmanager"
    };
    let latest = sdk_root
        .join("cmdline-tools")
        .join("latest")
        .join("bin")
        .join(bin_name);
    if latest.is_file() {
        return Some(latest);
    }
    for ver in list_subdirs(&sdk_root.join("cmdline-tools")) {
        let candidate = sdk_root
            .join("cmdline-tools")
            .join(ver)
            .join("bin")
            .join(bin_name);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    find_in_path("sdkmanager")
}

fn looks_like_sdk_root(path: &Path) -> bool {
    path.is_dir()
        && (path.join("platform-tools").is_dir()
            || path.join("platforms").is_dir()
            || path.join("cmdline-tools").is_dir()
            || path.join("build-tools").is_dir())
}

fn list_subdirs(dir: &Path) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut names: Vec<String> = entries
        .flatten()
        .filter(|e| e.path().is_dir())
        .map(|e| e.file_name().to_string_lossy().to_string())
        .collect();
    names.sort();
    names
}

pub fn parse_java_version(output: &str) -> Option<String> {
    for line in output.lines() {
        let trimmed = line.trim();
        if (trimmed.contains("version \"") || trimmed.starts_with("openjdk "))
            && let Some((_, rest)) = trimmed.split_once('"')
            && let Some((ver, _)) = rest.split_once('"')
        {
            return Some(ver.to_string());
        }
    }
    None
}

pub fn parse_gradle_version(output: &str) -> Option<String> {
    for line in output.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("Gradle ") {
            return Some(rest.trim().to_string());
        }
    }
    None
}

pub fn parse_avd_list(output: &str) -> Vec<String> {
    output
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with("INFO"))
        .map(ToString::to_string)
        .collect()
}

fn build_validation_issues(status: &SdkStatus) -> Vec<SdkValidationIssue> {
    let mut issues = Vec::new();
    if status.sdk_root.is_none() {
        issues.push(SdkValidationIssue {
            component: "Android SDK".to_string(),
            message: "No Android SDK installation detected.".to_string(),
            remediation:
                "Install Android command-line tools and set ANDROID_SDK_ROOT (or ANDROID_HOME)."
                    .to_string(),
        });
    } else {
        if !status.has_platform_tools {
            issues.push(SdkValidationIssue {
                component: "platform-tools".to_string(),
                message: "ADB / platform-tools directory is missing.".to_string(),
                remediation: "Run: sdkmanager \"platform-tools\"".to_string(),
            });
        }
        if !status.has_build_tools {
            issues.push(SdkValidationIssue {
                component: "build-tools".to_string(),
                message: "No Android build-tools versions found.".to_string(),
                remediation: "Run: sdkmanager \"build-tools;35.0.0\"".to_string(),
            });
        }
        if status.installed_platforms.is_empty() {
            issues.push(SdkValidationIssue {
                component: "platforms".to_string(),
                message: "No Android SDK platforms installed.".to_string(),
                remediation: "Run: sdkmanager \"platforms;android-35\"".to_string(),
            });
        }
    }

    if status.java_home.is_none() && status.java_version.is_none() {
        issues.push(SdkValidationIssue {
            component: "JDK".to_string(),
            message: "Java JDK (17+) was not detected via JAVA_HOME or PATH.".to_string(),
            remediation: "Install Eclipse Temurin JDK 17+ and set JAVA_HOME.".to_string(),
        });
    }

    issues
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_java_gradle_and_avd_outputs() {
        assert_eq!(
            parse_java_version("openjdk version \"17.0.12\" 2024-07-16").as_deref(),
            Some("17.0.12")
        );
        assert_eq!(
            parse_gradle_version("----------------------------------------\nGradle 8.10.2\n")
                .as_deref(),
            Some("8.10.2")
        );
        assert_eq!(
            parse_avd_list("Pixel_8_API_35\nINFO | ignoring\nTablet_API_34\n"),
            vec!["Pixel_8_API_35", "Tablet_API_34"]
        );
    }
}
