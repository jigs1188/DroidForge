# DroidForge

A lightweight, cross-platform Android development environment built with **Rust** and upstream **Zed GPUI `=0.3.0`** — no Android Studio required.

## Status: V9 Release Candidate (Source-Complete; Local Build & Device Verification Required)

Implemented across the 14-crate modular Cargo workspace:
- **GPUI 0.3.0 desktop shell**: toolbar, resizable sidebar, main workspace, resizable **Output | Terminal** bottom dock, status bar, command palette overlay, Dark/Light themes, and **Setup Check** view.
- **Devices & ADB (`droidforge-adb`, `droidforge-devices`)**: official `adb` discovery, server restart, TCP connect, `devices -l` parsing, `getprop` enrichment, APK/AAB install, app launch, screenshot capture, push/pull, and opt-in Mock ADB mode (never disguised as real hardware).
- **Projects & Build (`droidforge-projects`, `droidforge-build`)**: Gradle project parser (`applicationId`, SDK versions, modules), project scaffolding, Gradle Wrapper execution (`assembleDebug`, `assembleRelease`, `bundleRelease`, `clean`, `testDebugUnitTest`), diagnostic parsing, cancellation, and artifact discovery.
- **Logcat (`droidforge-logcat`)**: live `threadtime` streaming into `BoundedLogBuffer`, pause/resume, severity filters, crash/ANR detection, and native export dialog.
- **Live Studio (`droidforge-streaming`)**: official `scrcpy` discovery, version probe, separate native window mirroring per device, and clean process lifecycle management.
- **Inspector & Editor (`droidforge-app/src/editor.rs`, `views/inspector.rs`)**: multi-tab syntax-highlighted viewer/editor model for Kotlin, Java, XML, JSON, TOML, and Gradle with escaped-quote handling, undo/redo stacks, dirty indicators, native file picker, and unsaved-changes confirmation.
- **Integrated PTY Terminal (`droidforge-process/src/terminal.rs`)**: cross-platform interactive shell (`powershell.exe` on Windows, `$SHELL` or `/bin/sh` on Linux/macOS) backed by `portable-pty = "0.9"`.
- **AI Assistant (`droidforge-ai`)**: OpenAI-compatible, Gemini, Anthropic, and local Ollama support with explicit remote-consent enforcement, secret redaction, and `OsKeyringSecretStore` via `keyring = "3.6"`.
- **Persistence (`droidforge-persistence`)**: SQLite (`rusqlite` bundled) with versioned idempotent migrations; stores only `secret_ref` identifiers, never plaintext API keys.

## Technology Stack

- **Rust** stable (`rust-toolchain.toml`, MSRV `1.95+`)
- **GPUI** (`gpui` + `gpui_platform` pinned to exact `=0.3.0`)
- **Tokio** async runtime & `tokio::process`
- **SQLite** via `rusqlite` (`bundled`)
- **OS Keyring** via `keyring = "3.6"`
- **Native Dialogs** via `rfd = "0.15"`
- **PTY Terminal** via `portable-pty = "0.9"`
- **HTTP** via `reqwest`, **Logging** via `tracing`, **Errors** via `anyhow` / `thiserror`

## Build & Verification

```bash
cargo fmt --all -- --check
cargo check --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo run -p droidforge-app
```

See:
- `docs/installation.md` — OS dependencies, SDK/JDK/scrcpy setup, and release builds
- `docs/manual-testing.md` — physical Android phone acceptance checklist
- `docs/troubleshooting.md` — common setup, ADB, keyring, PTY, and AI provider errors
- `docs/architecture.md` & `docs/development.md` — crate boundaries and design rules
