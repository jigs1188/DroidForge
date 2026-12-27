//! ADB integration layer.
//!
//! Defines the `AdbClient` trait backed by the official ADB binary (`CliAdbClient`)
//! with a `MockAdbClient` strictly for unit tests and explicit opt-in UI development.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use chrono::Utc;
use droidforge_domain::{AdbStatus, Device, DeviceState, DeviceTransport};
use droidforge_process::{ProcessError, ProcessRunner, ProcessSpec, ProcessStreamLine};
use droidforge_util::{android_sdk_candidates, exe_name, find_in_path, is_executable_file};
use thiserror::Error;
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;
use tracing::{debug, info, warn};

/// Errors produced by ADB discovery or command execution.
#[derive(Debug, Error)]
pub enum AdbError {
    #[error(
        "ADB executable could not be found in override, ANDROID_HOME/ANDROID_SDK_ROOT, or PATH"
    )]
    ExecutableNotFound,
    #[error("ADB process error: {0}")]
    Process(#[from] ProcessError),
    #[error("ADB command failed (exit {exit_code:?}): {stderr}")]
    CommandFailed {
        exit_code: Option<i32>,
        stderr: String,
    },
    #[error("invalid argument: {0}")]
    InvalidArgument(String),
    #[error("operation not supported by mock ADB backend")]
    UnsupportedInMock,
}

/// Raw device row parsed from `adb devices -l`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawAdbDevice {
    pub serial: String,
    pub state: DeviceState,
    pub transport: DeviceTransport,
    pub model: Option<String>,
    pub product: Option<String>,
    pub device_codename: Option<String>,
    pub transport_id: Option<String>,
}

/// High-level trait for ADB backends (official CLI binary, mock, or future native Rust ADB).
#[async_trait]
pub trait AdbClient: Send + Sync + std::fmt::Debug {
    /// Discover ADB executable and query its version.
    async fn probe(&self, cancel: CancellationToken) -> AdbStatus;

    /// Start the ADB daemon server.
    async fn start_server(&self, cancel: CancellationToken) -> Result<String, AdbError>;

    /// Stop the ADB daemon server.
    async fn kill_server(&self, cancel: CancellationToken) -> Result<String, AdbError>;

    /// List currently attached devices via `adb devices -l`.
    async fn list_devices(&self, cancel: CancellationToken) -> Result<Vec<RawAdbDevice>, AdbError>;

    /// Connect to a wireless debugging device (`host:port`).
    async fn connect_tcp(
        &self,
        address: &str,
        cancel: CancellationToken,
    ) -> Result<String, AdbError>;

    /// Disconnect a wireless debugging device.
    async fn disconnect_tcp(
        &self,
        target: &str,
        cancel: CancellationToken,
    ) -> Result<String, AdbError>;

    /// Query a single Android system property (`adb -s <serial> shell getprop <key>`).
    async fn get_prop(
        &self,
        serial: &str,
        key: &str,
        cancel: CancellationToken,
    ) -> Result<Option<String>, AdbError>;

    /// Query all Android system properties in one roundtrip (`adb -s <serial> shell getprop`).
    async fn get_all_props(
        &self,
        serial: &str,
        cancel: CancellationToken,
    ) -> Result<HashMap<String, String>, AdbError>;

    /// Install an APK onto the given device (`adb -s <serial> install -r <apk>`).
    async fn install_apk(
        &self,
        serial: &str,
        apk_path: &Path,
        replace: bool,
        cancel: CancellationToken,
    ) -> Result<String, AdbError>;

    /// Uninstall a package from the given device.
    async fn uninstall_package(
        &self,
        serial: &str,
        package_name: &str,
        cancel: CancellationToken,
    ) -> Result<String, AdbError>;

    /// Launch an installed app using Android's launcher intent (`monkey`).
    async fn launch_app(
        &self,
        serial: &str,
        package_name: &str,
        cancel: CancellationToken,
    ) -> Result<String, AdbError>;

    /// Capture a PNG screenshot on-device and pull it to `output_path`.
    async fn capture_screenshot(
        &self,
        serial: &str,
        output_path: &Path,
        cancel: CancellationToken,
    ) -> Result<(), AdbError>;

    /// Push a local file to a remote path on the device.
    async fn push_file(
        &self,
        serial: &str,
        local_path: &Path,
        remote_path: &str,
        cancel: CancellationToken,
    ) -> Result<String, AdbError>;

    /// Pull a remote file from the device to a local path.
    async fn pull_file(
        &self,
        serial: &str,
        remote_path: &str,
        local_path: &Path,
        cancel: CancellationToken,
    ) -> Result<String, AdbError>;

    /// Stream `adb -s <serial> logcat -v threadtime` lines over a bounded channel.
    async fn stream_logcat(
        &self,
        serial: &str,
        stream_tx: mpsc::Sender<ProcessStreamLine>,
        cancel: CancellationToken,
    ) -> Result<(), AdbError>;

    /// Whether this backend synthesizes mock data instead of talking to a real ADB daemon.
    fn is_mock(&self) -> bool {
        false
    }
}

/// Discover the official `adb` binary without hardcoding local machine paths.
/// Precedence: explicit user override -> `ANDROID_SDK_ROOT`/`ANDROID_HOME`/OS SDK dir -> `PATH`.
pub fn discover_adb_executable(override_path: Option<&Path>) -> Option<PathBuf> {
    if let Some(path) = override_path
        && is_executable_file(path)
    {
        return Some(path.to_path_buf());
    }

    let binary_name = exe_name("adb");
    for sdk_root in android_sdk_candidates() {
        let candidate = sdk_root.join("platform-tools").join(&binary_name);
        if is_executable_file(&candidate) {
            return Some(candidate);
        }
    }

    find_in_path("adb")
}

/// Parse the version string from `adb version` stdout.
pub fn parse_adb_version(stdout: &str) -> Option<String> {
    for line in stdout.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("Android Debug Bridge version ") {
            return Some(rest.trim().to_string());
        }
        if let Some(rest) = trimmed.strip_prefix("Version ") {
            return Some(rest.trim().to_string());
        }
    }
    None
}

/// Parse `adb shell getprop` output (`[key]: [value]`) into a key/value map.
pub fn parse_getprop_output(stdout: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    for line in stdout.lines() {
        let trimmed = line.trim();
        if let Some((raw_k, raw_v)) = trimmed.split_once("]: [") {
            let key = raw_k.trim_start_matches('[').trim();
            let val = raw_v.trim_end_matches(']').trim();
            if !key.is_empty() {
                map.insert(key.to_string(), val.to_string());
            }
        }
    }
    map
}

/// Infer device transport from serial conventions.
pub fn infer_transport(serial: &str) -> DeviceTransport {
    if serial.starts_with("emulator-") {
        DeviceTransport::Emulator
    } else if serial.contains(':') {
        DeviceTransport::TcpIp
    } else if !serial.trim().is_empty() {
        DeviceTransport::Usb
    } else {
        DeviceTransport::Unknown
    }
}

/// Parse `adb devices -l` output into structured [`RawAdbDevice`] rows.
pub fn parse_devices_output(stdout: &str) -> Vec<RawAdbDevice> {
    let mut devices = Vec::new();
    for line in stdout.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty()
            || trimmed.starts_with("List of devices attached")
            || trimmed.starts_with('*')
        {
            continue;
        }

        let mut parts = trimmed.split_whitespace();
        let Some(serial) = parts.next() else {
            continue;
        };
        let Some(state_tok) = parts.next() else {
            continue;
        };

        let state = DeviceState::from_adb_token(state_tok);
        let mut model = None;
        let mut product = None;
        let mut device_codename = None;
        let mut transport_id = None;

        for kv in parts {
            if let Some((key, val)) = kv.split_once(':') {
                let normalized = val.replace('_', " ");
                match key {
                    "model" => model = Some(normalized),
                    "product" => product = Some(val.to_string()),
                    "device" => device_codename = Some(val.to_string()),
                    "transport_id" => transport_id = Some(val.to_string()),
                    _ => {}
                }
            }
        }

        devices.push(RawAdbDevice {
            serial: serial.to_string(),
            state,
            transport: infer_transport(serial),
            model,
            product,
            device_codename,
            transport_id,
        });
    }
    devices
}

/// ADB client powered by the official `adb` CLI binary via [`ProcessRunner`].
#[derive(Debug, Clone)]
pub struct CliAdbClient {
    runner: Arc<dyn ProcessRunner>,
    override_path: Option<PathBuf>,
}

impl CliAdbClient {
    pub fn new(runner: Arc<dyn ProcessRunner>, override_path: Option<PathBuf>) -> Self {
        Self {
            runner,
            override_path,
        }
    }

    fn resolve_exe(&self) -> Result<PathBuf, AdbError> {
        discover_adb_executable(self.override_path.as_deref()).ok_or(AdbError::ExecutableNotFound)
    }

    async fn run_simple(
        &self,
        args: Vec<String>,
        timeout: Duration,
        cancel: CancellationToken,
    ) -> Result<String, AdbError> {
        let exe = self.resolve_exe()?;
        let spec = ProcessSpec::new(exe).args(args).timeout(Some(timeout));
        let output = self.runner.run(spec, cancel).await?;
        if !output.success {
            let err_text = if !output.stderr.trim().is_empty() {
                output.stderr.trim().to_string()
            } else {
                output.stdout.trim().to_string()
            };
            return Err(AdbError::CommandFailed {
                exit_code: output.exit_code,
                stderr: err_text,
            });
        }
        Ok(output.stdout.trim().to_string())
    }
}

#[async_trait]
impl AdbClient for CliAdbClient {
    async fn probe(&self, cancel: CancellationToken) -> AdbStatus {
        let exe = match self.resolve_exe() {
            Ok(path) => path,
            Err(err) => return AdbStatus::unavailable(err.to_string()),
        };

        let spec = ProcessSpec::new(&exe)
            .arg("version")
            .timeout(Some(Duration::from_secs(10)));

        match self.runner.run(spec, cancel).await {
            Ok(output) if output.success => {
                let version = parse_adb_version(&output.stdout);
                debug!(path = %exe.display(), ?version, "ADB probe succeeded");
                AdbStatus {
                    available: true,
                    executable_path: Some(exe),
                    version,
                    is_mock: false,
                    error: None,
                }
            }
            Ok(output) => {
                let msg = format!(
                    "adb version exited with {:?}: {}",
                    output.exit_code,
                    output.stderr.trim()
                );
                warn!("{msg}");
                AdbStatus {
                    available: false,
                    executable_path: Some(exe),
                    version: None,
                    is_mock: false,
                    error: Some(msg),
                }
            }
            Err(err) => AdbStatus {
                available: false,
                executable_path: Some(exe),
                version: None,
                is_mock: false,
                error: Some(err.to_string()),
            },
        }
    }

    async fn start_server(&self, cancel: CancellationToken) -> Result<String, AdbError> {
        info!("starting ADB server");
        self.run_simple(
            vec!["start-server".to_string()],
            Duration::from_secs(20),
            cancel,
        )
        .await
    }

    async fn kill_server(&self, cancel: CancellationToken) -> Result<String, AdbError> {
        info!("stopping ADB server");
        self.run_simple(
            vec!["kill-server".to_string()],
            Duration::from_secs(15),
            cancel,
        )
        .await
    }

    async fn list_devices(&self, cancel: CancellationToken) -> Result<Vec<RawAdbDevice>, AdbError> {
        let stdout = self
            .run_simple(
                vec!["devices".to_string(), "-l".to_string()],
                Duration::from_secs(15),
                cancel,
            )
            .await?;
        Ok(parse_devices_output(&stdout))
    }

    async fn connect_tcp(
        &self,
        address: &str,
        cancel: CancellationToken,
    ) -> Result<String, AdbError> {
        let trimmed = validate_adb_tcp_target(address)?;
        self.run_simple(
            vec!["connect".to_string(), trimmed.to_string()],
            Duration::from_secs(20),
            cancel,
        )
        .await
    }

    async fn disconnect_tcp(
        &self,
        target: &str,
        cancel: CancellationToken,
    ) -> Result<String, AdbError> {
        let args = if target.trim().is_empty() {
            vec!["disconnect".to_string()]
        } else {
            let clean = validate_adb_tcp_target(target)?;
            vec!["disconnect".to_string(), clean.to_string()]
        };
        self.run_simple(args, Duration::from_secs(15), cancel).await
    }

    async fn get_prop(
        &self,
        serial: &str,
        key: &str,
        cancel: CancellationToken,
    ) -> Result<Option<String>, AdbError> {
        let clean_serial = validate_adb_serial(serial)?;
        let clean_key = validate_adb_prop_key(key)?;
        let exe = self.resolve_exe()?;
        let spec = ProcessSpec::new(exe)
            .args(["-s", clean_serial, "shell", "getprop", clean_key])
            .timeout(Some(Duration::from_secs(8)));
        let output = self.runner.run(spec, cancel).await?;
        if !output.success {
            return Ok(None);
        }
        let value = output.stdout.trim().to_string();
        if value.is_empty() {
            Ok(None)
        } else {
            Ok(Some(value))
        }
    }

    async fn get_all_props(
        &self,
        serial: &str,
        cancel: CancellationToken,
    ) -> Result<HashMap<String, String>, AdbError> {
        let clean_serial = validate_adb_serial(serial)?;
        let stdout = self
            .run_simple(
                vec![
                    "-s".to_string(),
                    clean_serial.to_string(),
                    "shell".to_string(),
                    "getprop".to_string(),
                ],
                Duration::from_secs(10),
                cancel,
            )
            .await?;
        Ok(parse_getprop_output(&stdout))
    }

    async fn install_apk(
        &self,
        serial: &str,
        apk_path: &Path,
        replace: bool,
        cancel: CancellationToken,
    ) -> Result<String, AdbError> {
        let clean_serial = validate_adb_serial(serial)?;
        if !apk_path.is_file() {
            return Err(AdbError::InvalidArgument(format!(
                "APK file does not exist: {}",
                apk_path.display()
            )));
        }
        let mut args = vec![
            "-s".to_string(),
            clean_serial.to_string(),
            "install".to_string(),
        ];
        if replace {
            args.push("-r".to_string());
        }
        args.push(apk_path.to_string_lossy().to_string());
        self.run_simple(args, Duration::from_secs(120), cancel)
            .await
    }

    async fn uninstall_package(
        &self,
        serial: &str,
        package_name: &str,
        cancel: CancellationToken,
    ) -> Result<String, AdbError> {
        let clean_serial = validate_adb_serial(serial)?;
        let pkg = validate_android_package(package_name)?;
        self.run_simple(
            vec![
                "-s".to_string(),
                clean_serial.to_string(),
                "uninstall".to_string(),
                pkg.to_string(),
            ],
            Duration::from_secs(30),
            cancel,
        )
        .await
    }

    async fn launch_app(
        &self,
        serial: &str,
        package_name: &str,
        cancel: CancellationToken,
    ) -> Result<String, AdbError> {
        let clean_serial = validate_adb_serial(serial)?;
        let pkg = validate_android_package(package_name)?;
        self.run_simple(
            vec![
                "-s".to_string(),
                clean_serial.to_string(),
                "shell".to_string(),
                "monkey".to_string(),
                "-p".to_string(),
                pkg.to_string(),
                "-c".to_string(),
                "android.intent.category.LAUNCHER".to_string(),
                "1".to_string(),
            ],
            Duration::from_secs(20),
            cancel,
        )
        .await
    }

    async fn capture_screenshot(
        &self,
        serial: &str,
        output_path: &Path,
        cancel: CancellationToken,
    ) -> Result<(), AdbError> {
        let clean_serial = validate_adb_serial(serial)?;
        let remote_tmp = "/data/local/tmp/droidforge_screen.png";
        self.run_simple(
            vec![
                "-s".to_string(),
                clean_serial.to_string(),
                "shell".to_string(),
                "screencap".to_string(),
                "-p".to_string(),
                remote_tmp.to_string(),
            ],
            Duration::from_secs(20),
            cancel.clone(),
        )
        .await?;
        self.pull_file(clean_serial, remote_tmp, output_path, cancel.clone())
            .await?;
        let _ = self
            .run_simple(
                vec![
                    "-s".to_string(),
                    clean_serial.to_string(),
                    "shell".to_string(),
                    "rm".to_string(),
                    "-f".to_string(),
                    remote_tmp.to_string(),
                ],
                Duration::from_secs(10),
                cancel,
            )
            .await;
        Ok(())
    }

    async fn push_file(
        &self,
        serial: &str,
        local_path: &Path,
        remote_path: &str,
        cancel: CancellationToken,
    ) -> Result<String, AdbError> {
        let clean_serial = validate_adb_serial(serial)?;
        self.run_simple(
            vec![
                "-s".to_string(),
                clean_serial.to_string(),
                "push".to_string(),
                local_path.to_string_lossy().to_string(),
                remote_path.to_string(),
            ],
            Duration::from_secs(60),
            cancel,
        )
        .await
    }

    async fn pull_file(
        &self,
        serial: &str,
        remote_path: &str,
        local_path: &Path,
        cancel: CancellationToken,
    ) -> Result<String, AdbError> {
        let clean_serial = validate_adb_serial(serial)?;
        self.run_simple(
            vec![
                "-s".to_string(),
                clean_serial.to_string(),
                "pull".to_string(),
                remote_path.to_string(),
                local_path.to_string_lossy().to_string(),
            ],
            Duration::from_secs(60),
            cancel,
        )
        .await
    }

    async fn stream_logcat(
        &self,
        serial: &str,
        stream_tx: mpsc::Sender<ProcessStreamLine>,
        cancel: CancellationToken,
    ) -> Result<(), AdbError> {
        let clean_serial = validate_adb_serial(serial)?;
        let exe = self.resolve_exe()?;
        let spec = ProcessSpec::new(exe)
            .args(["-s", clean_serial, "logcat", "-v", "threadtime"])
            .timeout(None);
        match self.runner.run_streaming(spec, stream_tx, cancel).await {
            Ok(_) | Err(ProcessError::Cancelled { .. }) => Ok(()),
            Err(err) => Err(AdbError::Process(err)),
        }
    }
}

/// Explicit mock ADB client for tests and UI development without hardware.
/// All returned devices carry `is_mock: true` so the UI never misrepresents them as real hardware.
#[derive(Debug, Clone)]
pub struct MockAdbClient {
    devices: Vec<Device>,
}

impl MockAdbClient {
    pub fn with_sample_devices() -> Self {
        let now = Utc::now();
        Self {
            devices: vec![
                Device {
                    serial: "MOCK-USB-0001".to_string(),
                    state: DeviceState::Online,
                    transport: DeviceTransport::Usb,
                    model: Some("Pixel 9 Pro (Mock)".to_string()),
                    manufacturer: Some("Google".to_string()),
                    product: Some("caiman".to_string()),
                    device_codename: Some("caiman".to_string()),
                    android_version: Some("15".to_string()),
                    sdk_level: Some(35),
                    transport_id: Some("1".to_string()),
                    last_seen_at: now,
                    is_mock: true,
                },
                Device {
                    serial: "emulator-5554".to_string(),
                    state: DeviceState::Unauthorized,
                    transport: DeviceTransport::Emulator,
                    model: Some("sdk_gphone64 (Mock)".to_string()),
                    manufacturer: Some("Google".to_string()),
                    product: Some("sdk_gphone64_x86_64".to_string()),
                    device_codename: Some("emu64x".to_string()),
                    android_version: Some("14".to_string()),
                    sdk_level: Some(34),
                    transport_id: Some("2".to_string()),
                    last_seen_at: now,
                    is_mock: true,
                },
            ],
        }
    }

    pub fn new(devices: Vec<Device>) -> Self {
        Self { devices }
    }
}

#[async_trait]
impl AdbClient for MockAdbClient {
    async fn probe(&self, _cancel: CancellationToken) -> AdbStatus {
        AdbStatus {
            available: true,
            executable_path: None,
            version: Some("mock-1.0.41".to_string()),
            is_mock: true,
            error: None,
        }
    }

    async fn start_server(&self, _cancel: CancellationToken) -> Result<String, AdbError> {
        Ok("Mock ADB server started".to_string())
    }

    async fn kill_server(&self, _cancel: CancellationToken) -> Result<String, AdbError> {
        Ok("Mock ADB server stopped".to_string())
    }

    async fn list_devices(
        &self,
        _cancel: CancellationToken,
    ) -> Result<Vec<RawAdbDevice>, AdbError> {
        Ok(self
            .devices
            .iter()
            .map(|d| RawAdbDevice {
                serial: d.serial.clone(),
                state: d.state.clone(),
                transport: d.transport,
                model: d.model.clone(),
                product: d.product.clone(),
                device_codename: d.device_codename.clone(),
                transport_id: d.transport_id.clone(),
            })
            .collect())
    }

    async fn connect_tcp(
        &self,
        _address: &str,
        _cancel: CancellationToken,
    ) -> Result<String, AdbError> {
        Err(AdbError::UnsupportedInMock)
    }

    async fn disconnect_tcp(
        &self,
        _target: &str,
        _cancel: CancellationToken,
    ) -> Result<String, AdbError> {
        Err(AdbError::UnsupportedInMock)
    }

    async fn get_prop(
        &self,
        serial: &str,
        key: &str,
        _cancel: CancellationToken,
    ) -> Result<Option<String>, AdbError> {
        let Some(dev) = self.devices.iter().find(|d| d.serial == serial) else {
            return Ok(None);
        };
        let value = match key {
            "ro.product.manufacturer" => dev.manufacturer.clone(),
            "ro.product.model" => dev.model.clone(),
            "ro.build.version.release" => dev.android_version.clone(),
            "ro.build.version.sdk" => dev.sdk_level.map(|v| v.to_string()),
            _ => None,
        };
        Ok(value)
    }

    async fn get_all_props(
        &self,
        serial: &str,
        _cancel: CancellationToken,
    ) -> Result<HashMap<String, String>, AdbError> {
        let mut map = HashMap::new();
        if let Some(dev) = self.devices.iter().find(|d| d.serial == serial) {
            if let Some(v) = &dev.manufacturer {
                map.insert("ro.product.manufacturer".to_string(), v.clone());
            }
            if let Some(v) = &dev.model {
                map.insert("ro.product.model".to_string(), v.clone());
            }
            if let Some(v) = &dev.android_version {
                map.insert("ro.build.version.release".to_string(), v.clone());
            }
            if let Some(v) = dev.sdk_level {
                map.insert("ro.build.version.sdk".to_string(), v.to_string());
            }
        }
        Ok(map)
    }

    async fn install_apk(
        &self,
        _serial: &str,
        _apk_path: &Path,
        _replace: bool,
        _cancel: CancellationToken,
    ) -> Result<String, AdbError> {
        Err(AdbError::UnsupportedInMock)
    }

    async fn uninstall_package(
        &self,
        _serial: &str,
        _package_name: &str,
        _cancel: CancellationToken,
    ) -> Result<String, AdbError> {
        Err(AdbError::UnsupportedInMock)
    }

    async fn launch_app(
        &self,
        _serial: &str,
        _package_name: &str,
        _cancel: CancellationToken,
    ) -> Result<String, AdbError> {
        Err(AdbError::UnsupportedInMock)
    }

    async fn capture_screenshot(
        &self,
        _serial: &str,
        _output_path: &Path,
        _cancel: CancellationToken,
    ) -> Result<(), AdbError> {
        Err(AdbError::UnsupportedInMock)
    }

    async fn push_file(
        &self,
        _serial: &str,
        _local_path: &Path,
        _remote_path: &str,
        _cancel: CancellationToken,
    ) -> Result<String, AdbError> {
        Err(AdbError::UnsupportedInMock)
    }

    async fn pull_file(
        &self,
        _serial: &str,
        _remote_path: &str,
        _local_path: &Path,
        _cancel: CancellationToken,
    ) -> Result<String, AdbError> {
        Err(AdbError::UnsupportedInMock)
    }

    async fn stream_logcat(
        &self,
        _serial: &str,
        _stream_tx: mpsc::Sender<ProcessStreamLine>,
        _cancel: CancellationToken,
    ) -> Result<(), AdbError> {
        Err(AdbError::UnsupportedInMock)
    }

    fn is_mock(&self) -> bool {
        true
    }
}

fn validate_adb_serial(serial: &str) -> Result<&str, AdbError> {
    let trimmed = serial.trim();
    if trimmed.is_empty()
        || trimmed.starts_with('-')
        || trimmed.len() > 128
        || trimmed.chars().any(|c| {
            c.is_whitespace()
                || c.is_control()
                || matches!(c, ';' | '&' | '|' | '$' | '`' | '\'' | '"')
        })
    {
        return Err(AdbError::InvalidArgument(format!(
            "invalid device serial '{trimmed}'"
        )));
    }
    Ok(trimmed)
}

fn validate_android_package(pkg: &str) -> Result<&str, AdbError> {
    let trimmed = pkg.trim();
    if trimmed.is_empty()
        || !trimmed.contains('.')
        || trimmed.contains("..")
        || trimmed.starts_with('-')
        || trimmed.len() > 200
        || !trimmed
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '_')
    {
        return Err(AdbError::InvalidArgument(format!(
            "invalid Android package name '{trimmed}'"
        )));
    }
    Ok(trimmed)
}

fn validate_adb_prop_key(key: &str) -> Result<&str, AdbError> {
    let trimmed = key.trim();
    if trimmed.is_empty()
        || trimmed.starts_with('-')
        || trimmed.len() > 128
        || !trimmed
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
    {
        return Err(AdbError::InvalidArgument(format!(
            "invalid Android property key '{trimmed}'"
        )));
    }
    Ok(trimmed)
}

fn validate_adb_tcp_target(addr: &str) -> Result<&str, AdbError> {
    let trimmed = addr.trim();
    if trimmed.is_empty()
        || trimmed.starts_with('-')
        || trimmed.len() > 256
        || !trimmed
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | ':' | '-' | '_' | '[' | ']'))
    {
        return Err(AdbError::InvalidArgument(format!(
            "invalid wireless ADB target '{trimmed}'"
        )));
    }
    Ok(trimmed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_adb_version() {
        let sample = "Android Debug Bridge version 1.0.41\nVersion 35.0.2-12147458\nInstalled as /usr/bin/adb\n";
        assert_eq!(parse_adb_version(sample).as_deref(), Some("1.0.41"));
    }

    #[test]
    fn parses_getprop_output() {
        let sample = "\
[ro.product.manufacturer]: [Google]
[ro.product.model]: [Pixel 9]
[ro.build.version.release]: [15]
[ro.build.version.sdk]: [35]
";
        let props = parse_getprop_output(sample);
        assert_eq!(
            props.get("ro.product.manufacturer").map(String::as_str),
            Some("Google")
        );
        assert_eq!(
            props.get("ro.build.version.sdk").map(String::as_str),
            Some("35")
        );
    }

    #[test]
    fn parses_adb_devices_long_output() {
        let sample = "\
* daemon not running; starting now at tcp:5037
List of devices attached
R5CW10ABCD1            device usb:1-2 product:dm1qxx model:SM_S911B device:dm1q transport_id:4
emulator-5554          unauthorized transport_id:5
192.168.1.42:5555      offline transport_id:6
";
        let rows = parse_devices_output(sample);
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[0].serial, "R5CW10ABCD1");
        assert_eq!(rows[0].state, DeviceState::Online);
        assert_eq!(rows[0].transport, DeviceTransport::Usb);
        assert_eq!(rows[0].model.as_deref(), Some("SM S911B"));
        assert_eq!(rows[1].state, DeviceState::Unauthorized);
        assert_eq!(rows[1].transport, DeviceTransport::Emulator);
        assert_eq!(rows[2].state, DeviceState::Offline);
        assert_eq!(rows[2].transport, DeviceTransport::TcpIp);
    }

    #[test]
    fn rejects_shell_and_flag_injection_in_adb_arguments() {
        assert!(validate_android_package("com.example.app").is_ok());
        assert!(validate_android_package("com.evil; rm -rf /").is_err());
        assert!(validate_android_package("-flag").is_err());

        assert!(validate_adb_serial("emulator-5554").is_ok());
        assert!(validate_adb_serial("192.168.1.42:5555").is_ok());
        assert!(validate_adb_serial("-d; id").is_err());

        assert!(validate_adb_prop_key("ro.build.version.sdk").is_ok());
        assert!(validate_adb_prop_key("ro.model;id").is_err());

        assert!(validate_adb_tcp_target("192.168.1.10:5555").is_ok());
        assert!(validate_adb_tcp_target("--shell").is_err());
    }
}
