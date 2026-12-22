# Manual Hardware Test Procedure (Physical Android Phone)

Automated unit tests cover parsing, persistence, bounded buffering, project scaffolding, and mock process/ADB lifecycles. Use this checklist to verify the real end-to-end physical-device workflow on Windows, macOS, or Linux.

## Prerequisites
1. Install Rust stable (`1.95+`) and OS windowing dependencies listed in `README.md`.
2. Install Android SDK (`platform-tools`, `build-tools`, `platforms;android-35`) and JDK 17+.
3. Enable **Developer Options** and **USB Debugging** on your Android phone.
4. Have an existing Android Gradle project with `gradlew` / `gradlew.bat` (or scaffold one and run `gradle wrapper`).

## Verification Steps
1. **Launch DroidForge**: Run `cargo run -p droidforge-app` and verify the window opens without blocking.
2. **Environment Probe**: Open **SDK Manager** and confirm detected `SDK Root`, `JDK`, `Platforms`, and `Build Tools`. Address any reported remediation items.
3. **Detect USB Phone**: Connect the phone over USB. Open **Devices** and click **Refresh**.
   - If the state shows **Unauthorized**, unlock the phone and accept the RSA debugging prompt, then click **Refresh**.
   - Confirm the real manufacturer, model, Android version, and API level appear (no `[MOCK]` tag).
4. **Register Project**: Register your existing Android Gradle project path and open **Projects**. Verify `applicationId`, `compileSdk`, `minSdk`, `targetSdk`, modules, and `Gradle Wrapper` detection.
5. **Build Debug APK**: Open **Build Manager**, select **Debug APK**, and click **Build**. Confirm real-time Gradle lines stream into the **Output** panel and build history persists in SQLite.
6. **Deploy & Launch**: Click **Build & Deploy**. Verify the APK installs onto the selected phone via `adb install -r` and launches automatically via the package launcher intent.
7. **Stream Logcat**: Open **Logcat**, click **Start Stream**, verify live `threadtime` logs appear, test **Pause/Resume**, severity filters (`V`/`D`/`I`/`W`/`E`/`F`), **Crashes / ANRs Only**, and **Export**.
8. **Screenshot**: In **Devices**, click **Screenshot** on the online phone and confirm a PNG file is saved to the temp path logged in **Output**.
9. **Live Studio (`scrcpy`)**: Open **Live Studio**, click **Mirror in Window** on the online phone, confirm a separate native `scrcpy` window opens, then click **Stop Mirroring** (or **Stop All Sessions**) and confirm the process terminates cleanly.
10. **AI Consent & Keyring**: Open **AI Assistant**, select a remote provider (Gemini / Anthropic / OpenAI-Compatible), click **Explain Build Errors** *without* granting consent and verify a consent-required error appears. Grant consent, ensure the API key is stored in the OS credential vault (`dev.droidforge.ide`), and verify cancellation works.
11. **Restart Persistence**: Close and relaunch DroidForge. Confirm theme, registered projects, and build history remain persisted in SQLite.
12. **Editor QA (`Inspector`)**: Click **Open File...** to open Kotlin, Java, XML, JSON, TOML, and Gradle files across multiple tabs. Verify line numbers, syntax highlighting (including escaped quotes and Unicode strings), dirty markers, **Undo**, **Save**, and unsaved-changes confirmation when closing a dirty tab.
13. **Integrated Terminal QA**: Switch the bottom dock to **Terminal**, click **Start Shell** (verifies `powershell.exe` on Windows or `$SHELL`/`/bin/sh` on Linux/macOS), run `adb devices`, test **Clear**, **Stop Shell**, unexpected shell exit (`[shell exited]`), and closing DroidForge while the shell is active.
