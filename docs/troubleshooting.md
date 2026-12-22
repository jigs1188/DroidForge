# Troubleshooting

This guide lists common setup and runtime problems. Record the exact error and tool version before changing configuration.

## Rust and compilation

### Rust toolchain unavailable or too old

The workspace declares Rust 1.95. Check:

```bash
rustc --version
cargo --version
rustup update stable
```

### Missing Linux native libraries

Install the system dependencies listed in [Installation](installation.md). GPUI windowing and font support require native platform libraries.

### GPUI version mismatch

The workspace pins `gpui` and `gpui_platform` to `=0.3.0`. Keep the versions aligned and check GPUI release notes before upgrading.

## Android SDK, JDK and Gradle

### ADB is not found

- Confirm Android SDK Platform-Tools are installed.
- Set `ANDROID_SDK_ROOT` or `ANDROID_HOME`.
- Add the SDK's `platform-tools` directory to PATH.
- Verify `adb version` from the same environment that launches DroidForge.

### Device is unauthorized

Unlock the phone, accept the Android USB debugging RSA prompt, then refresh the device list. If the prompt does not appear, revoke USB debugging authorizations on the phone and reconnect.

### Device is not detected

Try another data-capable cable and USB port, verify USB debugging, and run:

```bash
adb kill-server
adb start-server
adb devices -l
```

On Windows, install the appropriate OEM USB driver if required.

### SDK or build-tools are missing

Install the platform and Build-Tools versions required by the Android project. A project's `compileSdk` and Android Gradle Plugin can require newer SDK packages than another project.

### Gradle reports an unsupported Java version

Check the Android Gradle Plugin and Gradle compatibility requirements for the project. Set `JAVA_HOME` to a compatible JDK, then verify with `java -version`.

### Gradle Wrapper cannot execute

- Ensure `gradlew` or `gradlew.bat` exists in the project root.
- On Unix-like systems, ensure the wrapper is executable (`chmod +x gradlew`).
- Confirm the project builds from a terminal before troubleshooting the IDE integration.

## Mock ADB versus real devices

DroidForge includes mock implementations for tests and deliberate development previews. If the application indicates that mock ADB is active, the displayed devices are synthetic and must not be treated as physical-device discovery.

Disable development mock mode and verify the real ADB executable and device list. A real hardware test must show the actual connected device without a mock label.

## Terminal

### Custom shell on Windows

DroidForge uses PowerShell by default. Set `DROIDFORGE_SHELL` to override the shell executable, for example `pwsh.exe` or `cmd.exe`.

### Shell exits unexpectedly

Check the terminal output for the shell-exit notification and inspect the selected shell path. Start a new session after resolving the issue.

### Child process remains after shutdown

Report the OS, shell and exact reproduction steps. Process cleanup is platform-specific; do not terminate unrelated processes manually based only on a PID shown in an old log.

## scrcpy Live Studio

### scrcpy is not found

Install scrcpy from the [official project](https://github.com/Genymobile/scrcpy), ensure its executable is available on PATH or configured in the application, and verify:

```bash
scrcpy --version
```

DroidForge manages the scrcpy process, but the mirrored display is provided by the official scrcpy application and opens in a separate native window.

## AI providers and credentials

### Missing API key

Configure the provider's credential through the application's AI settings. Check that the selected provider is the same provider whose key was configured.

### Invalid API key or unauthorized response

Verify the key with the provider, check whether it has been revoked, and confirm that the selected model is available to the account. Do not paste credentials into issue reports.

### Provider connection or timeout failure

Check network access, endpoint URL, model identifier and provider status. For custom endpoints, verify the base URL and API compatibility.

### Ollama is unavailable

Start the local Ollama service, verify its configured endpoint (commonly `http://localhost:11434`) and confirm that at least one model is installed. A model name in the UI does not prove the server is reachable.

### Consent required

Remote providers must not receive local build output, source code or Logcat until the application consent policy permits that transmission. Review the consent prompt before proceeding.

### Keyring unavailable

On Linux, ensure a Secret Service-compatible credential manager is running (for example GNOME Keyring or KWallet with D-Bus integration). On Windows/macOS, verify that the user credential store is accessible.

DroidForge is designed to store secret references in SQLite and secret values in the OS credential store. Never work around a keyring error by writing API keys to plaintext configuration files.

## Reporting a bug

Include:

- DroidForge version and commit.
- Operating system.
- Rust and Android tool versions where relevant.
- Exact reproduction steps.
- Expected and actual behavior.
- Relevant redacted logs.
- Whether mock mode was enabled.

Remove API keys, access tokens, device identifiers you consider private and personal file paths before publishing logs.