//! Native iOS / Xcode build engine for DroidForge.
//!
//! IMPORTANT: Native iOS builds require macOS and Apple's Xcode toolchain.
//! On Windows and Linux hosts without a remote Mac build host, this crate
//! reports [`IosHostCapability::UnsupportedHost`] and refuses to fabricate
//! build success or simulator execution.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Instant, SystemTime};

use async_trait::async_trait;
use droidforge_domain::{
    IosArtifact, IosArtifactKind, IosHostCapability, IosProjectInfo, IosSimulator,
};
use droidforge_process::{ProcessError, ProcessRunner, ProcessSpec, ProcessStreamLine};
use serde_json::Value;
use thiserror::Error;
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

#[derive(Debug, Error)]
pub enum IosError {
    #[error("native iOS builds require macOS and Xcode (current host: {0})")]
    UnsupportedHost(String),
    #[error("Xcode toolchain not found: {0}")]
    MissingXcode(String),
    #[error("no .xcworkspace or .xcodeproj found under '{0}'")]
    ProjectNotFound(PathBuf),
    #[error("remote Mac build host is not configured")]
    RemoteHostUnavailable,
    #[error("process error: {0}")]
    Process(#[from] ProcessError),
    #[error("failed to parse Xcode/simctl JSON output: {0}")]
    ParseError(String),
    #[error("iOS build failed: {0}")]
    BuildFailed(String),
    #[error("artifact validation failed: {0}")]
    ArtifactMissing(String),
}

/// Classification of common Xcode / signing / simulator failures.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IosErrorKind {
    UnsupportedHost,
    MissingXcode,
    MissingSimulatorRuntime,
    SigningOrProvisioningRequired,
    SwiftOrClangCompileError,
    Cancelled,
    Unknown,
}

impl IosErrorKind {
    pub fn hint(self) -> &'static str {
        match self {
            Self::UnsupportedHost => {
                "Build iOS targets on macOS with Xcode installed (or configure a future remote Mac host)."
            }
            Self::MissingXcode => {
                "Install Xcode from the Mac App Store and run `xcode-select --install`."
            }
            Self::MissingSimulatorRuntime => {
                "Download an iOS Simulator runtime in Xcode -> Settings -> Platforms."
            }
            Self::SigningOrProvisioningRequired => {
                "Configure a valid Apple Developer Team, certificate, and provisioning profile in Xcode."
            }
            Self::SwiftOrClangCompileError => {
                "Inspect the Swift/Clang diagnostics in the Build output log."
            }
            Self::Cancelled => "The Xcode build was cancelled by the user.",
            Self::Unknown => "Inspect the full xcodebuild output in the Build log dock.",
        }
    }
}

/// Future abstraction for executing iOS builds on a remote macOS host.
/// Currently no remote provider is enabled; returns [`IosError::RemoteHostUnavailable`].
#[async_trait]
pub trait RemoteMacBuildHost: Send + Sync + std::fmt::Debug {
    async fn is_connected(&self) -> bool;
}

/// Detect `.xcworkspace`, `.xcodeproj`, and `Package.swift` under `root`.
/// Safe to run on any OS (Windows, Linux, macOS).
pub fn detect_ios_project(root: &Path) -> Option<IosProjectInfo> {
    if !root.is_dir() {
        return None;
    }
    let mut workspace_path = None;
    let mut project_path = None;
    let mut package_swift_path = None;

    if let Ok(entries) = std::fs::read_dir(root) {
        for entry in entries.flatten() {
            let path = entry.path();
            let ext = path
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or_default();
            let name = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or_default();
            if path.is_dir() && ext == "xcworkspace" && workspace_path.is_none() {
                workspace_path = Some(path);
            } else if path.is_dir() && ext == "xcodeproj" && project_path.is_none() {
                project_path = Some(path);
            } else if path.is_file() && name == "Package.swift" && package_swift_path.is_none() {
                package_swift_path = Some(path);
            }
        }
    }

    if workspace_path.is_none() && project_path.is_none() && package_swift_path.is_none() {
        return None;
    }

    Some(IosProjectInfo {
        root_path: root.to_path_buf(),
        workspace_path,
        project_path,
        package_swift_path,
        schemes: Vec::new(),
        targets: Vec::new(),
        configurations: Vec::new(),
    })
}

/// Parse `xcodebuild -version` output (e.g. `"Xcode 16.2\nBuild version 16C5032a"`).
pub fn parse_xcode_version(stdout: &str) -> Option<String> {
    for line in stdout.lines() {
        if let Some(rest) = line.trim().strip_prefix("Xcode ") {
            let ver = rest.trim();
            if !ver.is_empty() {
                return Some(ver.to_string());
            }
        }
    }
    None
}

/// Parsed `xcodebuild -list -json` contents: schemes, targets, configurations.
type XcodeBuildList = (Vec<String>, Vec<String>, Vec<String>);

/// Parse `xcodebuild -list -json` output into `(schemes, targets, configurations)`.
pub fn parse_xcodebuild_list_json(json_text: &str) -> Result<XcodeBuildList, IosError> {
    let val: Value =
        serde_json::from_str(json_text).map_err(|e| IosError::ParseError(e.to_string()))?;
    let container = if val.get("workspace").is_some() {
        &val["workspace"]
    } else if val.get("project").is_some() {
        &val["project"]
    } else {
        return Err(IosError::ParseError(
            "expected 'workspace' or 'project' key in xcodebuild -list -json".to_string(),
        ));
    };

    let read_arr = |k: &str| -> Vec<String> {
        container[k]
            .as_array()
            .map(|arr| {
                arr.iter()
                    .filter_map(|v| v.as_str().map(ToString::to_string))
                    .collect()
            })
            .unwrap_or_default()
    };

    Ok((
        read_arr("schemes"),
        read_arr("targets"),
        read_arr("configurations"),
    ))
}

/// Parse `xcrun simctl list devices --json` into typed [`IosSimulator`] entries.
pub fn parse_simctl_devices_json(json_text: &str) -> Result<Vec<IosSimulator>, IosError> {
    let val: Value =
        serde_json::from_str(json_text).map_err(|e| IosError::ParseError(e.to_string()))?;
    let mut sims = Vec::new();
    let Some(map) = val["devices"].as_object() else {
        return Ok(sims);
    };
    for (runtime_key, list) in map {
        let runtime_label = runtime_key
            .rsplit('.')
            .next()
            .unwrap_or(runtime_key)
            .replace('-', " ");
        let Some(arr) = list.as_array() else {
            continue;
        };
        for dev in arr {
            let Some(udid) = dev["udid"].as_str() else {
                continue;
            };
            let name = dev["name"].as_str().unwrap_or("Simulator").to_string();
            let state = dev["state"].as_str().unwrap_or("Shutdown").to_string();
            let is_available = dev["isAvailable"].as_bool().unwrap_or(false);
            sims.push(IosSimulator {
                udid: udid.to_string(),
                name,
                runtime: runtime_label.clone(),
                state,
                is_available,
            });
        }
    }
    Ok(sims)
}

/// Classify raw `xcodebuild` / `simctl` output into an actionable [`IosErrorKind`].
pub fn classify_ios_error(output: &str) -> IosErrorKind {
    let lower = output.to_lowercase();
    if lower.contains("requires a development team")
        || lower.contains("no signing certificate")
        || lower.contains("provisioning profile")
        || lower.contains("code signing error")
    {
        IosErrorKind::SigningOrProvisioningRequired
    } else if lower.contains("unable to find a destination matching")
        || lower.contains("runtime is not installed")
    {
        IosErrorKind::MissingSimulatorRuntime
    } else if lower.contains("xcodebuild: command not found")
        || lower.contains("requires xcode")
        || lower.contains("developer directory")
    {
        IosErrorKind::MissingXcode
    } else if lower.contains(".swift:") && lower.contains(": error:")
        || lower.contains("clang: error:")
    {
        IosErrorKind::SwiftOrClangCompileError
    } else {
        IosErrorKind::Unknown
    }
}

/// Build an explicit `ProcessSpec` for `xcodebuild -list -json`.
pub fn plan_xcodebuild_list(info: &IosProjectInfo) -> Result<ProcessSpec, IosError> {
    let mut spec = ProcessSpec::new("xcodebuild").working_dir(&info.root_path);
    if let Some(ws) = &info.workspace_path {
        spec = spec.arg("-workspace").arg(ws.to_string_lossy());
    } else if let Some(proj) = &info.project_path {
        spec = spec.arg("-project").arg(proj.to_string_lossy());
    } else {
        return Err(IosError::ProjectNotFound(info.root_path.clone()));
    }
    Ok(spec
        .arg("-list")
        .arg("-json")
        .timeout(Some(std::time::Duration::from_secs(30))))
}

/// Build an explicit `ProcessSpec` for building an iOS simulator `.app`.
pub fn plan_simulator_build(
    info: &IosProjectInfo,
    scheme: &str,
    configuration: &str,
    simulator_udid: &str,
    derived_data_dir: &Path,
) -> Result<ProcessSpec, IosError> {
    let mut spec = ProcessSpec::new("xcodebuild").working_dir(&info.root_path);
    if let Some(ws) = &info.workspace_path {
        spec = spec.arg("-workspace").arg(ws.to_string_lossy());
    } else if let Some(proj) = &info.project_path {
        spec = spec.arg("-project").arg(proj.to_string_lossy());
    } else {
        return Err(IosError::ProjectNotFound(info.root_path.clone()));
    }
    let destination = format!("id={simulator_udid}");
    Ok(spec
        .arg("-scheme")
        .arg(scheme)
        .arg("-configuration")
        .arg(configuration)
        .arg("-destination")
        .arg(destination)
        .arg("-derivedDataPath")
        .arg(derived_data_dir.to_string_lossy())
        .arg("build")
        .timeout(None))
}

/// Build an explicit `ProcessSpec` for `xcodebuild archive`.
pub fn plan_archive(
    info: &IosProjectInfo,
    scheme: &str,
    configuration: &str,
    archive_path: &Path,
) -> Result<ProcessSpec, IosError> {
    let mut spec = ProcessSpec::new("xcodebuild").working_dir(&info.root_path);
    if let Some(ws) = &info.workspace_path {
        spec = spec.arg("-workspace").arg(ws.to_string_lossy());
    } else if let Some(proj) = &info.project_path {
        spec = spec.arg("-project").arg(proj.to_string_lossy());
    } else {
        return Err(IosError::ProjectNotFound(info.root_path.clone()));
    }
    Ok(spec
        .arg("-scheme")
        .arg(scheme)
        .arg("-configuration")
        .arg(configuration)
        .arg("-destination")
        .arg("generic/platform=iOS")
        .arg("-archivePath")
        .arg(archive_path.to_string_lossy())
        .arg("archive")
        .timeout(None))
}

/// Build an explicit `ProcessSpec` for `xcodebuild -exportArchive`.
pub fn plan_export_ipa(
    archive_path: &Path,
    export_dir: &Path,
    export_options_plist: &Path,
) -> ProcessSpec {
    ProcessSpec::new("xcodebuild")
        .arg("-exportArchive")
        .arg("-archivePath")
        .arg(archive_path.to_string_lossy())
        .arg("-exportPath")
        .arg(export_dir.to_string_lossy())
        .arg("-exportOptionsPlist")
        .arg(export_options_plist.to_string_lossy())
        .timeout(None)
}

pub fn plan_simctl_boot(udid: &str) -> ProcessSpec {
    ProcessSpec::new("xcrun")
        .arg("simctl")
        .arg("boot")
        .arg(udid)
}

pub fn plan_simctl_install(udid: &str, app_path: &Path) -> ProcessSpec {
    ProcessSpec::new("xcrun")
        .arg("simctl")
        .arg("install")
        .arg(udid)
        .arg(app_path.to_string_lossy())
}

pub fn plan_simctl_launch(udid: &str, bundle_id: &str) -> ProcessSpec {
    ProcessSpec::new("xcrun")
        .arg("simctl")
        .arg("launch")
        .arg(udid)
        .arg(bundle_id)
}

/// Discover a freshly generated simulator `.app` bundle inside `derived_data_dir`.
pub fn discover_simulator_app(
    derived_data_dir: &Path,
    configuration: &str,
    not_before: SystemTime,
) -> Option<PathBuf> {
    let products_dir = derived_data_dir
        .join("Build/Products")
        .join(format!("{configuration}-iphonesimulator"));
    let threshold = not_before
        .checked_sub(std::time::Duration::from_secs(2))
        .unwrap_or(not_before);
    let entries = std::fs::read_dir(products_dir).ok()?;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir()
            && path.extension().and_then(|e| e.to_str()) == Some("app")
            && path.join("Info.plist").is_file()
            && let Ok(meta) = path.metadata()
            && meta.modified().unwrap_or(SystemTime::UNIX_EPOCH) >= threshold
        {
            return Some(path);
        }
    }
    None
}

/// Native iOS build service reusing DroidForge's [`ProcessRunner`].
#[derive(Debug, Clone)]
pub struct IosBuildEngine {
    runner: Arc<dyn ProcessRunner>,
}

impl IosBuildEngine {
    pub fn new(runner: Arc<dyn ProcessRunner>) -> Self {
        Self { runner }
    }

    pub fn host_os_name() -> &'static str {
        std::env::consts::OS
    }

    pub fn is_macos() -> bool {
        cfg!(target_os = "macos")
    }

    /// Probe host capabilities honestly. On Windows/Linux, returns `UnsupportedHost`.
    pub async fn probe_capability(&self, cancel: CancellationToken) -> IosHostCapability {
        if !Self::is_macos() {
            return IosHostCapability::UnsupportedHost {
                os_name: Self::host_os_name().to_string(),
                reason: "Native iOS builds require macOS and Apple's Xcode toolchain.".to_string(),
            };
        }

        let ver_spec = ProcessSpec::new("xcodebuild")
            .arg("-version")
            .timeout(Some(std::time::Duration::from_secs(15)));
        let Ok(ver_out) = self.runner.run(ver_spec, cancel.clone()).await else {
            return IosHostCapability::MissingXcode {
                reason: "xcodebuild could not be executed. Install Xcode and select it with xcode-select.".to_string(),
            };
        };
        if !ver_out.success {
            return IosHostCapability::MissingXcode {
                reason: ver_out.stderr.trim().to_string(),
            };
        }
        let xcode_version =
            parse_xcode_version(&ver_out.stdout).unwrap_or_else(|| "unknown".to_string());

        let dev_dir_spec = ProcessSpec::new("xcode-select")
            .arg("-p")
            .timeout(Some(std::time::Duration::from_secs(10)));
        let developer_dir = self
            .runner
            .run(dev_dir_spec, cancel.clone())
            .await
            .ok()
            .filter(|o| o.success)
            .map(|o| o.stdout.trim().to_string())
            .filter(|s| !s.is_empty());

        let sim_runtimes = self
            .list_simulators(cancel)
            .await
            .map(|sims| {
                let mut rt: Vec<String> = sims.into_iter().map(|s| s.runtime).collect();
                rt.sort();
                rt.dedup();
                rt
            })
            .unwrap_or_default();

        IosHostCapability::Ready {
            xcode_version,
            developer_dir,
            simulator_runtimes: sim_runtimes,
        }
    }

    pub async fn list_simulators(
        &self,
        cancel: CancellationToken,
    ) -> Result<Vec<IosSimulator>, IosError> {
        if !Self::is_macos() {
            return Err(IosError::UnsupportedHost(Self::host_os_name().to_string()));
        }
        let spec = ProcessSpec::new("xcrun")
            .arg("simctl")
            .arg("list")
            .arg("devices")
            .arg("--json")
            .timeout(Some(std::time::Duration::from_secs(20)));
        let out = self.runner.run(spec, cancel).await?;
        if !out.success {
            return Err(IosError::BuildFailed(out.stderr));
        }
        parse_simctl_devices_json(&out.stdout)
    }

    pub async fn inspect_project(
        &self,
        root: &Path,
        cancel: CancellationToken,
    ) -> Result<Option<IosProjectInfo>, IosError> {
        let Some(mut info) = detect_ios_project(root) else {
            return Ok(None);
        };
        if Self::is_macos() && (info.workspace_path.is_some() || info.project_path.is_some()) {
            let spec = plan_xcodebuild_list(&info)?;
            if let Ok(out) = self.runner.run(spec, cancel).await
                && out.success
                && let Ok((schemes, targets, configurations)) =
                    parse_xcodebuild_list_json(&out.stdout)
            {
                info.schemes = schemes;
                info.targets = targets;
                info.configurations = configurations;
            }
        }
        Ok(Some(info))
    }

    pub async fn build_simulator_app(
        &self,
        info: &IosProjectInfo,
        scheme: &str,
        configuration: &str,
        simulator_udid: &str,
        stream_tx: mpsc::Sender<ProcessStreamLine>,
        cancel: CancellationToken,
    ) -> Result<IosArtifact, IosError> {
        if !Self::is_macos() {
            return Err(IosError::UnsupportedHost(Self::host_os_name().to_string()));
        }
        let derived_data = info.root_path.join(".droidforge/DerivedData");
        let spec =
            plan_simulator_build(info, scheme, configuration, simulator_udid, &derived_data)?;
        let fs_start = SystemTime::now();
        let timer = Instant::now();
        let out = self.runner.run_streaming(spec, stream_tx, cancel).await?;
        let duration_ms = timer.elapsed().as_millis() as u64;
        if !out.success {
            let kind = classify_ios_error(&format!("{}\n{}", out.stderr, out.stdout));
            return Err(IosError::BuildFailed(format!(
                "xcodebuild exited {:?} — {}",
                out.exit_code,
                kind.hint()
            )));
        }
        let app_path =
            discover_simulator_app(&derived_data, configuration, fs_start).ok_or_else(|| {
                IosError::ArtifactMissing(format!(
                    "xcodebuild succeeded, but no fresh .app bundle found under {}",
                    derived_data.display()
                ))
            })?;
        let filename = app_path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| format!("{scheme}.app"));
        let size_bytes = app_path.metadata().map(|m| m.len()).unwrap_or(0);
        Ok(IosArtifact {
            kind: IosArtifactKind::SimulatorApp,
            path: app_path,
            filename,
            size_bytes,
            scheme: scheme.to_string(),
            configuration: configuration.to_string(),
            duration_ms,
        })
    }

    pub async fn archive(
        &self,
        info: &IosProjectInfo,
        scheme: &str,
        configuration: &str,
        stream_tx: mpsc::Sender<ProcessStreamLine>,
        cancel: CancellationToken,
    ) -> Result<IosArtifact, IosError> {
        if !Self::is_macos() {
            return Err(IosError::UnsupportedHost(Self::host_os_name().to_string()));
        }
        let archive_path = info
            .root_path
            .join(".droidforge/archives")
            .join(format!("{scheme}.xcarchive"));
        let spec = plan_archive(info, scheme, configuration, &archive_path)?;
        let timer = Instant::now();
        let out = self.runner.run_streaming(spec, stream_tx, cancel).await?;
        let duration_ms = timer.elapsed().as_millis() as u64;
        if !out.success {
            let kind = classify_ios_error(&format!("{}\n{}", out.stderr, out.stdout));
            return Err(IosError::BuildFailed(format!(
                "xcodebuild archive exited {:?} — {}",
                out.exit_code,
                kind.hint()
            )));
        }
        if !archive_path.is_dir() {
            return Err(IosError::ArtifactMissing(format!(
                "Archive path not created: {}",
                archive_path.display()
            )));
        }
        let filename = archive_path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| format!("{scheme}.xcarchive"));
        Ok(IosArtifact {
            kind: IosArtifactKind::XcArchive,
            path: archive_path,
            filename,
            size_bytes: 0,
            scheme: scheme.to_string(),
            configuration: configuration.to_string(),
            duration_ms,
        })
    }

    pub async fn simctl_boot(&self, udid: &str, cancel: CancellationToken) -> Result<(), IosError> {
        if !Self::is_macos() {
            return Err(IosError::UnsupportedHost(Self::host_os_name().to_string()));
        }
        let out = self.runner.run(plan_simctl_boot(udid), cancel).await?;
        if !out.success && !out.stderr.contains("current state: Booted") {
            return Err(IosError::BuildFailed(out.stderr));
        }
        Ok(())
    }

    pub async fn simctl_install(
        &self,
        udid: &str,
        app_path: &Path,
        cancel: CancellationToken,
    ) -> Result<(), IosError> {
        if !Self::is_macos() {
            return Err(IosError::UnsupportedHost(Self::host_os_name().to_string()));
        }
        let out = self
            .runner
            .run(plan_simctl_install(udid, app_path), cancel)
            .await?;
        if !out.success {
            return Err(IosError::BuildFailed(out.stderr));
        }
        Ok(())
    }

    pub async fn simctl_launch(
        &self,
        udid: &str,
        bundle_id: &str,
        cancel: CancellationToken,
    ) -> Result<(), IosError> {
        if !Self::is_macos() {
            return Err(IosError::UnsupportedHost(Self::host_os_name().to_string()));
        }
        let out = self
            .runner
            .run(plan_simctl_launch(udid, bundle_id), cancel)
            .await?;
        if !out.success {
            return Err(IosError::BuildFailed(out.stderr));
        }
        Ok(())
    }
}

#[cfg(test)]
#[allow(clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn parses_xcode_version() {
        let out = "Xcode 16.2\nBuild version 16C5032a\n";
        assert_eq!(parse_xcode_version(out).as_deref(), Some("16.2"));
    }

    #[test]
    fn parses_xcodebuild_list_json_workspace_and_project() {
        let json = r#"{
            "workspace": {
                "name": "MyApp",
                "schemes": ["MyApp", "MyAppTests"],
                "targets": ["MyApp"],
                "configurations": ["Debug", "Release"]
            }
        }"#;
        let (schemes, targets, configs) = parse_xcodebuild_list_json(json).expect("parse");
        assert_eq!(schemes, vec!["MyApp", "MyAppTests"]);
        assert_eq!(targets, vec!["MyApp"]);
        assert_eq!(configs, vec!["Debug", "Release"]);
    }

    #[test]
    fn parses_simctl_devices_json() {
        let json = r#"{
            "devices": {
                "com.apple.CoreSimulator.SimRuntime.iOS-18-2": [
                    {
                        "udid": "ABC-123",
                        "name": "iPhone 16 Pro",
                        "state": "Booted",
                        "isAvailable": true
                    }
                ]
            }
        }"#;
        let sims = parse_simctl_devices_json(json).expect("parse sims");
        assert_eq!(sims.len(), 1);
        assert_eq!(sims[0].udid, "ABC-123");
        assert_eq!(sims[0].runtime, "iOS 18 2");
        assert!(sims[0].is_booted());
    }

    #[test]
    fn classifies_ios_errors() {
        assert_eq!(
            classify_ios_error("error: Signing for \"App\" requires a development team."),
            IosErrorKind::SigningOrProvisioningRequired
        );
        assert_eq!(
            classify_ios_error("xcodebuild: error: Unable to find a destination matching"),
            IosErrorKind::MissingSimulatorRuntime
        );
        assert_eq!(
            classify_ios_error("/src/App.swift:12:5: error: cannot find 'foo' in scope"),
            IosErrorKind::SwiftOrClangCompileError
        );
    }

    #[test]
    fn builds_safe_simulator_build_argument_array() {
        let info = IosProjectInfo {
            root_path: PathBuf::from("/tmp/My App"),
            workspace_path: Some(PathBuf::from("/tmp/My App/My App.xcworkspace")),
            project_path: None,
            package_swift_path: None,
            schemes: vec!["My App".to_string()],
            targets: vec![],
            configurations: vec!["Debug".to_string()],
        };
        let spec = plan_simulator_build(
            &info,
            "My App",
            "Debug",
            "UDID-1",
            Path::new("/tmp/My App/.droidforge/DerivedData"),
        )
        .expect("plan");
        assert_eq!(spec.program, PathBuf::from("xcodebuild"));
        assert!(spec.args.iter().any(|a| a == "-workspace"));
        assert!(spec.args.iter().any(|a| a == "id=UDID-1"));
        assert!(spec.args.iter().any(|a| a == "build"));
    }

    #[test]
    fn detects_xcworkspace_and_xcodeproj() {
        let dir = std::env::temp_dir().join("df_ios_detect_test");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("Demo.xcodeproj")).expect("mkdir");
        std::fs::create_dir_all(dir.join("Demo.xcworkspace")).expect("mkdir");
        std::fs::write(dir.join("Package.swift"), "// swift-tools-version:5.9").expect("pkg");

        let info = detect_ios_project(&dir).expect("should detect");
        assert!(info.workspace_path.is_some());
        assert!(info.project_path.is_some());
        assert!(info.package_swift_path.is_some());

        let _ = std::fs::remove_dir_all(&dir);
    }
}
