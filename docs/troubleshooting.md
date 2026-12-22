# DroidForge Troubleshooting Guide

## Rust & Build Errors
- **Missing system libraries on Linux**: Install `libfontconfig1-dev`, `libfreetype6-dev`, `libx11-dev`, `libxkbcommon-dev`, `libxkbcommon-x11-dev`, `libwayland-dev`, `libvulkan-dev`, and `libdbus-1-dev` before running `cargo build`.
- **GPUI compilation errors**: Keep `gpui` and `gpui_platform` pinned to the exact same version (`=0.3.0`) in root `Cargo.toml`.

## ADB & Device Detection
- **Device shows `Unauthorized`**: Unlock the phone, accept the USB debugging RSA prompt, and click **Refresh** in **Devices**.
- **`adb` not found**: Set `ANDROID_SDK_ROOT` / `ANDROID_HOME` or ensure `<sdk>/platform-tools` is in `PATH`.
- **Stale ADB daemon**: Click **Restart ADB Server** in **Devices** or run `adb kill-server && adb start-server` in the **Terminal** dock.

## SDK, JDK & Gradle
- **Gradle fails with unsupported Java version**: Point `JAVA_HOME` to a JDK 17+ installation and verify via **Setup Check** / **SDK Manager**.
- **Missing `gradlew` / `gradlew.bat`**: Run `gradle wrapper` inside the project root before building from DroidForge.

## Integrated PTY Terminal
- **Custom shell on Windows**: DroidForge defaults to `powershell.exe`. Set the `DROIDFORGE_SHELL` environment variable to override it (for example, `pwsh.exe` or `cmd.exe`).
- **Windows kill warning in logs**: `portable-pty` 0.9.0 has a known inverted `Result` in `WinChildKiller::kill` (`wezterm/wezterm#8338`). DroidForge logs this at `debug` level instead of failing shutdown.
- **Shell exits unexpectedly**: The reader thread emits `[shell exited]`. Click **Start Shell** in the **Terminal** dock header to spawn a new session.

## Live Studio (`scrcpy`)
- **`scrcpy` not found**: Install `scrcpy` and confirm `scrcpy --version` works in your terminal.
- **Separate window behavior**: Live Studio intentionally launches `scrcpy` as a managed native SDL window rather than embedding inside GPUI.

## AI Providers & Keyring
- **Consent required error**: Remote providers (Gemini, Anthropic, OpenAI-compatible) require explicit opt-in consent before any diagnostics or Logcat lines leave your machine. Local Ollama stays on-machine.
- **Missing API key / Secret Service error on Linux**: Ensure `gnome-keyring` or `kwallet` is running (D-Bus Secret Service). DroidForge never stores plaintext API keys in SQLite.
