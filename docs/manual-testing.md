# Manual Android Hardware Acceptance Checklist

Automated tests and mock-backed tests do not prove that a real Android phone can be built for, deployed to or debugged. Use this checklist for end-to-end acceptance on a machine with the Android toolchain and a physical device.

Record the OS, DroidForge commit, Rust version, Android SDK version, JDK version, Gradle/AGP version and device model with each test run.

## Prerequisites

- Rust toolchain and native dependencies from [Installation](installation.md).
- Android SDK Platform-Tools, Android platform and Build-Tools required by the sample project.
- A compatible JDK.
- An Android Gradle project containing `gradlew` or `gradlew.bat`.
- A physical Android phone with Developer Options and USB debugging enabled.
- Optional: scrcpy installed for mirroring.
- Optional: configured AI provider or running local Ollama server.

Confirm external tools from a terminal:

```bash
adb version
java -version
```

## Acceptance sequence

### 1. Launch and environment discovery

- [ ] Launch DroidForge with `cargo run -p droidforge-app`.
- [ ] Confirm the application opens and remains responsive.
- [ ] Run Setup Check / SDK Manager discovery.
- [ ] Confirm the actual paths and versions for SDK, JDK, ADB and other detected tools.
- [ ] Confirm missing dependencies are reported as missing, not shown as ready.

### 2. Real ADB device discovery

- [ ] Connect the phone over USB.
- [ ] Open Devices and refresh.
- [ ] Unlock the phone and accept the RSA authorization prompt if shown.
- [ ] Confirm the device is listed as a real device, without a mock marker.
- [ ] Confirm model/manufacturer and Android properties are populated.
- [ ] Disconnect and reconnect; verify state updates correctly.

### 3. Project inspection

- [ ] Open an existing Android Gradle project.
- [ ] Confirm project root, modules, package/application ID and SDK metadata are detected where available.
- [ ] Confirm project files can be browsed and opened.
- [ ] Confirm recent-project state survives restart.

### 4. Build

- [ ] Select the intended module/variant or build task.
- [ ] Run a debug APK build using the project's Gradle Wrapper.
- [ ] Confirm actual Gradle output streams to the application.
- [ ] Confirm success/failure status matches the Gradle process exit code.
- [ ] Confirm the generated APK path is correct.
- [ ] Run a release APK/AAB task if configured by the project.
- [ ] Cancel a long-running build and verify the process terminates.

### 5. Install and launch

- [ ] Select the physical phone.
- [ ] Install the generated debug APK.
- [ ] Confirm the installation result from ADB.
- [ ] Launch the installed package.
- [ ] Confirm the app starts on the phone.
- [ ] Verify a failed install is reported as a failure.

### 6. Logcat and diagnostics

- [ ] Start Logcat for the selected device.
- [ ] Confirm live logs are received from the device.
- [ ] Test pause/resume and clear.
- [ ] Test priority, tag and package filters where available.
- [ ] Trigger or reproduce an application exception in a test app.
- [ ] Confirm crash/ANR detection behavior.
- [ ] Export logs and inspect the saved file contents.

### 7. scrcpy Live Studio (optional)

- [ ] Confirm scrcpy executable discovery and version.
- [ ] Start mirroring for the selected device.
- [ ] Confirm the official scrcpy window opens.
- [ ] Stop the session.
- [ ] Test device disconnection and application shutdown.
- [ ] Confirm no scrcpy child process is left running.

### 8. AI providers (optional)

- [ ] Configure a provider through the application.
- [ ] Confirm credentials are stored through the OS keyring.
- [ ] Test a real provider request.
- [ ] Confirm invalid credentials and network failures are surfaced.
- [ ] Confirm remote source/Logcat context is not transmitted before consent.
- [ ] For Ollama, verify the local server is running and the selected model is installed.
- [ ] Confirm secrets do not appear in logs or SQLite.

### 9. Editor and terminal

- [ ] Open Kotlin, Java, XML, JSON, TOML and Gradle files.
- [ ] Test tabs, editing, save, Save As and unsaved-change handling.
- [ ] Test Unicode, multiline selection, undo/redo and clipboard.
- [ ] Test mouse cursor placement and IME input if supported by the current build.
- [ ] Start the integrated terminal.
- [ ] Run `adb devices` and a harmless shell command.
- [ ] Test terminal input, output, clear, stop and application shutdown.

### 10. Persistence and clean shutdown

- [ ] Restart DroidForge.
- [ ] Confirm expected settings and project history persist.
- [ ] Confirm no credentials are exposed.
- [ ] Close the application while a terminal or external process is active.
- [ ] Confirm child processes are cleaned up.

## Test report template

```text
DroidForge commit:
Operating system:
Rust version:
Android SDK:
JDK:
Gradle / Android Gradle Plugin:
Device model / Android version:

ADB discovery:
Project inspection:
Debug build:
APK installation:
App launch:
Logcat:
Logcat export:
scrcpy:
AI provider:
Editor:
Terminal:
Persistence:
Shutdown cleanup:

Failures / logs:
```

Mark each item as **PASS**, **FAIL**, **NOT TESTED** or **BLOCKED**. Do not mark mock-backed tests as hardware passes.