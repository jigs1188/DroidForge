# DroidForge

**A lightweight, native Android IDE built from the ground up in pure Rust and GPU-accelerated GPUI.**

DroidForge delivers core Android development workflows in a single portable desktop executable with zero JVM, zero Electron, and zero WebView overhead: an IntelliJ/Android Studio *Islands*-inspired workspace, project templates & wizard, Android SDK & device discovery, Gradle builds, APK deployment, live Logcat, scrcpy mirroring, source inspection, an integrated terminal, and a privacy-gated AI assistant.

<p align="center"><strong>Rust (Edition 2024) · GPUI 0.3 (GPU-rendered) · Tokio · SQLite · ADB · Gradle · <code>#![forbid(unsafe_code)]</code></strong></p>

## Measured Benchmarks & Footprint

All runtime numbers below were directly measured on the final release Windows build (`target/release/droidforge.exe`, `v0.1.0`) on consumer hardware (**Intel Core i5-10210U @ 1.60 GHz, 19.8 GB RAM, Windows 11 Home Build 26300 x64**):

| Metric | Measured Result | Notes & Methodology |
|---|---|---|
| **Portable Executable Size** | **23.01 MiB** (`24.13 MB` / `24,131,584 bytes`) | Single PE32+ x86-64 GUI binary (`lto = "thin"`, `strip = "symbols"`), including bundled **Manrope** + **JetBrains Mono** fonts, SQLite, Kotlin LSP JSON-RPC client, and GPUI 0.3 |
| **Time to First Visible Window** | **679.4 ms median** (`713.0 ms mean`) | Measured with [`scripts/measure-startup.ps1`](scripts/measure-startup.ps1) across 5 runs after 1 warm-up (`803.2`, `659.8`, `672.9`, `749.9`, `679.4 ms`) |
| **Idle Working Set (RAM)** | **65.14–67.97 MiB** (Welcome / IDE `--ide`) | Windows `Process.WorkingSet64` sampled ~1.5 s after launch |
| **Idle Private Memory** | **31.36–34.14 MiB** (Welcome / IDE `--ide`) | Windows `Process.PrivateMemorySize64` sampled ~1.5 s after launch |
| **Safety & Code Quality** | **`0` `unsafe` blocks** · **64/64 unit tests** | Workspace-enforced `unsafe_code = "forbid"`, `cargo clippy --workspace --all-targets -- -D warnings` clean, `cargo fmt` clean |
| **Modular Architecture** | **15 Cargo crates** | Clean separation across domain, persistence, ADB/devices, build, Kotlin LSP, logcat, streaming, SDK, AI, and GPUI presentation |

### Real Side-by-Side Comparison (Measured on the Same Windows Machine)

| Tooling | Type | Measured On-Disk Size | Relative to DroidForge |
|---|---|---:|---|
| **DroidForge (`droidforge.exe`)** | Full GPU-rendered Rust + GPUI Android IDE | **23.01 MiB** (`24,131,584 bytes`) | **1× baseline** |
| **Android Studio (`studio64.exe` install)** | Full JetBrains/JVM IDE (local v`251.26094.121.0-AI`) | **3,136.64 MiB / 3.06 GiB** (`3,289,010,007 bytes` across `2,819` files) | **DroidForge is `136.3×` smaller on disk** |
| **Google `platform-tools` folder** | Official Android CLI tools directory | **17.05 MiB** (`17,876,259 bytes`) | DroidForge is only **+5.96 MiB** larger for a full IDE |
| **Google `adb.exe` standalone binary** | Single CLI binary (`v1.0.41 / 37.0.3`) | **8.26 MiB** (`8,659,608 bytes`) | Full DroidForge IDE is **`2.79×` the size of `adb.exe`** |

> **Why Rust + GPUI?** Traditional JVM/Electron IDEs ship multi-gigabyte installations (`3.06 GiB` measured locally for Android Studio) and multi-hundred-megabyte runtimes. DroidForge compiles to a self-contained **23.01 MiB** native GPU-rendered executable — barely larger than Google's CLI `platform-tools` (`17.05 MiB`) — that opens in **0.68 s** and idles at **~31–34 MiB private memory**. See [Binary Size and Performance](docs/performance.md) for exact hashes and benchmark methodology.

---

It is an actively developed **0.1.0** project. Platform packaging, hardware coverage, and parts of the deep code-editing experience continue to evolve — read the status and verification notes below before treating it as a full drop-in replacement for Android Studio.

## Features

| Area | Current scope |
|---|---|
| Android devices | ADB executable discovery, device listing/parsing, property enrichment, and common device actions through the ADB service layer. |
| Projects & Gradle | Android Gradle project inspection (`settings.gradle(.kts)`, `libs.versions.toml`, nested modules & Capacitor/React Native `android` subdirs, Groovy/Kotlin DSL, wrapper metadata), auto JBR JDK 21 selection for Capacitor builds, **Sync Project with Gradle** (with cancellation & distinct inspection/LSP/dependency statuses), **Stop Daemons** (`gradlew --stop` with user-wide confirmation dialog + opt-in post-build toggle), build cancellation, and APK/AAB artifact discovery. |
| Kotlin LSP | Non-blocking JSON-RPC 2.0 stdio integration with user-installed JetBrains [`kotlin-lsp`](https://github.com/Kotlin/kotlin-lsp) (experimental AGP import): completion popup, signature help, hover docs, live diagnostics, Go to Definition, Find References, Organize Imports, and semantic highlighting (with automatic line-tokenizer fallback when offline). Not full Android Studio parity or Compose Preview. |
| SDK environment | Android SDK, platform-tools, build-tools, JDK, Gradle and emulator-related environment discovery. |
| Logcat | threadtime parsing, bounded buffering, filtering, stream controls, and crash/ANR detection. |
| Screen mirroring | Discovery and lifecycle management for the official scrcpy executable. Mirroring runs in its own native window. |
| Source editor | Multi-tab source editing/viewing for Kotlin, Java, JS/JSX/TS/TSX, CSS/HTML, XML, JSON, TOML and Gradle files, VS Code-style collapsible folder tree sidebar (with indent guides, single-child folder compaction, live filter, and `Collapse`), two-finger trackpad & wheel scrolling, click-to-place caret, inline `Ctrl+F` find, `Ctrl+S` / `Ctrl+Shift+S` / `Ctrl+W` / `Ctrl+Tab` / `Ctrl+B` / `Ctrl+J` shortcuts, and syntax coloring. |
| Integrated terminal | PTY-backed shell sessions using PowerShell on Windows and the configured shell on Unix-like systems. |
| AI assistant | Provider integrations for OpenAI-compatible APIs, Gemini, Anthropic and Ollama, with provider management, credential references, connection tests, redaction and remote-consent checks. |
| Persistence | SQLite-backed application data with versioned migrations; API secrets are delegated to the OS credential store rather than stored as plaintext in SQLite. |
| Desktop UI | Native Rust/GPUI application with dark/light theme support and IDE-oriented views. |

Feature availability and completeness can vary by platform. A provider appearing in the application does not guarantee that an account is configured or its API is reachable; configure credentials and test the connection before use.

## Project status

DroidForge is currently version **0.1.0**. It is suitable for evaluation and development, not yet advertised as a stable 1.0 release.

Known verification boundaries:

- Check the Actions tab for the latest commit's CI status; a workflow definition alone does not prove that CI passed.
- Real Android hardware acceptance is separate from unit tests and mock-backed tests.
- scrcpy must be installed separately for mirroring.
- Android SDK, platform-tools, build-tools and a JDK are external prerequisites for Android builds.
- Pushed version tags (`v*`) trigger CI and, only after all matrix checks pass, publish portable Windows/Linux/macOS binaries plus a Windows setup executable. MSI, AppImage/DEB and DMG packages are not generated yet.
- The Windows installer is unsigned; code signing and notarization are not configured.
- Some advanced IDE capabilities and native editor interactions may be incomplete.

Please report reproducible problems with operating system, tool versions and relevant logs.

## Downloads

Download published release assets from the [GitHub Releases page](https://github.com/jigs1188/DroidForge/releases/latest):

| Platform | Asset / Method | Availability |
|---|---|---|
| Windows x64 portable | [`droidforge-windows-x64.exe`](https://github.com/jigs1188/DroidForge/releases/latest/download/droidforge-windows-x64.exe) | Published on [v0.1.0 Release](https://github.com/jigs1188/DroidForge/releases/latest) |
| Checksums | [`SHA256SUMS.txt`](https://github.com/jigs1188/DroidForge/releases/latest/download/SHA256SUMS.txt) | Published on [v0.1.0 Release](https://github.com/jigs1188/DroidForge/releases/latest) |
| Windows x64 installer | `DroidForge-Setup-x64.exe` (Inno Setup) | Built by CI tag job (`publish-release`); or build from source below |
| Linux x64 | `droidforge-linux-x64` | Built by CI tag job (`publish-release`); or build from source below |
| macOS Apple Silicon / Intel | `droidforge-macos-arm64` / `droidforge-macos-x64` | Built by CI tag job (`publish-release`); or build from source below |

See the [Windows](docs/installation-windows.md), [Linux](docs/installation-linux.md) and [macOS](docs/installation-macos.md) setup guides.

**Windows binary footprint:** the latest release executable built from `main` (`target/release/droidforge.exe`) is `24,131,584` bytes (**23.01 MiB / 24.13 MB**), PE32+ x86-64 (SHA-256 `B24B77473C7D6CD2479E5602CE70D99E4DA28BF07ABCDB4CC3C170F70D813DD2`). It is a portable, unsigned `.exe` with bundled `Manrope` and `JetBrains Mono` typography, embedded SQLite, Kotlin LSP JSON-RPC client, and GPUI 0.3. Windows builds are native **GUI-subsystem** executables (no console window) with an embedded icon and native title bar, and can be launched detached from a terminal (`--ide`, `--ai`, `--ai-providers`, `--build`, `--settings`, `--project <PATH>`, and `--sync-gradle` launch flags are supported). Note: the published `v0.1.0` GitHub Release asset reflects the prior v0.1.0 tag until live `kotlin-lsp` verification completes and a new release asset is published.

**Startup & memory performance:** measured on Windows 11 Build 26300 (`Intel Core i5-10210U @ 1.60 GHz`, `19.8 GB RAM`) via [`scripts/measure-startup.ps1`](scripts/measure-startup.ps1), DroidForge reaches its first visible window in **679.4 ms median** (**713.0 ms mean** across 5 runs after 1 warm-up) and idles at **67.97 MiB Working Set / 34.14 MiB Private Memory** in IDE mode `--ide` (**65.14 MiB Working Set / 31.36 MiB Private Memory** in the Welcome Window). See [Binary Size and Performance](docs/performance.md) for full details.

## Security & Privacy Architecture

DroidForge treats local source code, device diagnostics, and API credentials as sensitive assets by default:

- **Memory safety (`#![forbid(unsafe_code)]`)**: Workspace-wide Cargo lint forbids `unsafe` Rust across all 15 crates (`Cargo.toml`).
- **OS Credential Vault (`SecretStore` via `keyring`)**: API keys are stored exclusively in Windows Credential Manager, macOS Keychain, or Linux Secret Service. SQLite stores only opaque `secret_ref` identifiers — never plaintext keys.
- **Zero UI secret retention & masked clipboard**: Submitted API keys are wiped immediately from UI memory, hidden password fields block `Ctrl+C` clipboard exfiltration, and error diagnostics pass through `redact_secret`.
- **HTTPS transport, zero auto-redirects & header auth**: [`validate_provider_base_url`](crates/droidforge-ai/src/lib.rs) blocks non-HTTP schemes (`file://`, etc.) and refuses sending credentials over cleartext `http://` to remote non-loopback hosts. `HttpAiClient` disables automatic HTTP redirects (`Policy::none()`), rejects control characters in API keys and URL path/query chars in model IDs, sends Gemini keys strictly via `x-goog-api-key` headers, and redacts/truncates HTTP error bodies.
- **Fail-closed remote AI consent gate**: Remote providers return `AiError::ConsentRequired` unless `user_consented: true` is explicitly granted before sending source code, Gradle errors, or Logcat excerpts. Local Ollama inference stays on-machine; zero telemetry or analytics exist.
- **Injection-safe CLI & project handling**: External CLIs (`adb`, `gradlew`, `scrcpy`, `emulator`) execute strictly via `ProcessSpec` program paths and argument arrays — never `cmd /C` or `sh -c` interpolation. `CliAdbClient` validates device serials, TCP targets, property keys, and Android package identifiers before invoking `adb shell` commands; Gradle task execution rejects `-` flags; new project creation rejects path-traversal segments and quotes; SQLite queries are 100% parameterized, and Logcat/PTY buffers are strictly bounded with process-tree cleanup on shutdown.

## What's changed

- **Kotlin Language Intelligence (`droidforge-lsp`), Gradle Project Sync & Daemon Control**: Asynchronous JSON-RPC 2.0 stdio client for user-installed JetBrains `kotlin-lsp` (not bundled due to JetBrains licensing) with completion popup, signature help, hover docs, live diagnostics, Go to Definition, Find References, Organize Imports, and semantic highlighting (automatic line-tokenizer fallback when offline). Includes Gradle root/multi-module/Groovy+Kotlin DSL/version-catalog inspection, **Sync Project with Gradle** (with cancellation and accurate LSP error reporting), **Stop Daemons** (`gradlew --stop` with explicit user-wide scope confirmation dialog and opt-in `Stop Gradle Daemons After Build` setting, off by default), and a sample project at [`samples/android-kotlin-sample/`](samples/android-kotlin-sample). See [Kotlin LSP & Gradle Sync](docs/KOTLIN_LSP_AND_GRADLE_SYNC.md).
- **Live Multi-Provider AI Model Browser**: Browse working models directly from your API key or local endpoint across **OpenAI**, **Anthropic**, **Google Gemini** (auto-normalizing `models/` prefixes & `generateContent` capability), **Ollama**, and **OpenAI-Compatible** endpoints, with live search filtering and Chat/Providers quick switching.
- **IntelliJ / Android Studio *Islands* UI & Welcome Studio**: floating rounded islands (`Obsidian Forge` dark & `Studio Daylight` light themes), unified IDE header with project switcher and grouped Run Widget, `Ctrl+K` Search Everywhere, SVG tool-window stripes, Android Studio template picker (`Empty Activity`, `Empty Views Activity`, `Bottom Navigation Views`), and an inline New Project Wizard.
- **Bundled studio typography & vector iconography**: embedded `Manrope` UI font + `JetBrains Mono` code/metrics font and crisp native 24x24 SVG icons across all panels.
- **Security hardening & CI fixes**: zero HTTP auto-redirects, HTTPS remote endpoint validation, `adb shell` & Gradle flag-injection guards, strict project scaffold traversal checks, fixed Inno Setup `droidforge.iss` paths, and tag-triggered `publish-release` automation in `.github/workflows/release.yml`.
- **Workspace quality gates**: `unsafe_code = "forbid"`, `cargo fmt`, `cargo clippy --workspace --all-targets -- -D warnings`, and **60 passing unit tests** (plus real local Android Gradle validation documented in [`docs/KOTLIN_LSP_AND_GRADLE_SYNC.md`](docs/KOTLIN_LSP_AND_GRADLE_SYNC.md)).

## Windows app

DroidForge on Windows is a **native GUI application** (Rust/GPUI), built as a **GUI-subsystem** executable: it opens a desktop window and does not require or attach to a terminal. It has a native title bar (minimize / maximize / close / resize) and an embedded application icon.

Launch it with the **Start Menu** or **Desktop** shortcut, or from PowerShell with `Start-Process droidforge`, so it runs detached — closing a terminal will not close the app. The Windows installer (`DroidForge-Setup-x64.exe`, Inno Setup) installs per-user with Start Menu shortcuts and an optional desktop shortcut; the portable `droidforge-windows-x64.exe` runs directly. The executable is unsigned, so SmartScreen may warn until code signing is configured.

## Platforms

- **Windows 10/11 x64** — primary, fully packaged target (portable `.exe` + Inno Setup installer).
- **Ubuntu 24.04 / WSL2** — native Linux build; the GUI can display through WSLg. Linux build dependencies plus `pkg-config`/fontconfig are required (see `docs/installation-linux.md`).
- **macOS Apple Silicon / Intel** — native builds produced by CI (`docs/installation-macos.md`); signing/notarization still to be configured.

## Requirements

### To build DroidForge

- Rust stable toolchain (workspace declares Rust 1.95 as its minimum).
- Platform build dependencies required by GPUI.
- A supported desktop environment/window system.

### To use Android development features

Install separately:

- Android SDK.
- Android SDK Platform-Tools (`adb`).
- Android SDK Build-Tools and the platform required by your project.
- JDK 17 or newer, subject to the Android Gradle Plugin version used by your project.
- A Gradle Wrapper in the Android project (`gradlew` / `gradlew.bat`).

Optional:

- [scrcpy](https://github.com/Genymobile/scrcpy) for device mirroring.
- [Ollama](https://ollama.com) for local model inference.

Set `ANDROID_SDK_ROOT` (or `ANDROID_HOME`) and `JAVA_HOME` where automatic discovery cannot find the installations.

## Build from source

```bash
git clone https://github.com/jigs1188/DroidForge.git
cd DroidForge

cargo fmt --all -- --check
cargo check --workspace
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings

cargo build --release -p droidforge-app
cargo run -p droidforge-app
```

The Cargo package is `droidforge-app`; the executable target is `droidforge`.

For OS-specific dependencies and Android setup, see [Installation](docs/installation.md).

## First Android device workflow

1. Install Android SDK Platform-Tools and confirm `adb version` works.
2. Enable Developer Options and USB debugging on the phone.
3. Connect the device and accept its RSA authorization prompt.
4. Launch DroidForge and refresh the device list.
5. Open an Android Gradle project containing its Gradle Wrapper.
6. Select a build variant and run the appropriate Gradle build.
7. Install and launch the generated APK on the selected device.
8. Open Logcat to inspect runtime output.
9. Optionally start a scrcpy session.

See the [manual hardware test checklist](docs/manual-testing.md).

## AI providers and credential handling

The AI Assistant includes a **Providers & API Keys** view. Open **AI Assistant → Providers & API Keys** to add or manage a provider. The Settings screen also contains an **AI Providers** section with a shortcut to provider configuration.

Provider configuration in the current UI supports **live per-key model browsing** (`Browse Models`) alongside manual entry:

- **OpenAI** — API key, HTTPS endpoint, and live `/v1/models` browser (filters chat-capable models).
- **Anthropic** — API key, HTTPS endpoint, and live `/v1/models` browser (`x-api-key` + `anthropic-version`).
- **Google Gemini** — API key (`x-goog-api-key` header), HTTPS endpoint, and live `/v1beta/models` browser (`generateContent` filter + automatic `models/` prefix normalization).
- **Ollama** — local server URL and live `/api/tags` installed-model browser; no API key is required.
- **OpenAI-compatible** — custom endpoint, optional API key, and live `/v1/models` discovery.

Saved providers can be edited, tested, selected as the default, cleared or deleted. Model IDs can be entered manually; suggested model presets are convenience values, not a guarantee that the model is available to your account.

Remote providers require valid credentials and network access. Ollama requires a running local server and an installed model. Use **Test Connection** after saving or editing a provider to verify the configured endpoint and credentials.

API key values are handled through the OS credential-store abstraction. SQLite stores secret references, not plaintext key values. Remote source code, build output or Logcat context must pass the application's consent policy before transmission. Never commit API keys, tokens or credential exports.

## Workspace architecture

DroidForge is organized as a 15-crate Cargo workspace:

| Crate | Responsibility |
|---|---|
| droidforge-app | GPUI desktop application, application state, editor and views |
| droidforge-core | Application orchestration, command/event handling and service coordination |
| droidforge-domain | Shared domain models, commands, events and settings |
| droidforge-adb | ADB client abstraction, executable integration and parsers |
| droidforge-devices | Device discovery, enrichment and device management |
| droidforge-build | Gradle task execution planning, process lifecycle and artifact handling |
| droidforge-lsp | Asynchronous JSON-RPC stdio Kotlin LSP (`kotlin-lsp`) client & framing |
| droidforge-sdk | Android SDK/JDK/Gradle environment discovery |
| droidforge-projects | Android Gradle project inspection and project registry |
| droidforge-logcat | Logcat parsing, filtering and bounded buffers |
| droidforge-streaming | scrcpy discovery and managed sessions |
| droidforge-ai | AI provider clients, consent checks and diagnostic prompts |
| droidforge-persistence | SQLite migrations and secret-store abstraction |
| droidforge-process | Process execution and PTY terminal management |
| droidforge-util | Shared cross-platform utilities |

See [Architecture](docs/architecture.md) for data flow and crate boundaries.

## Documentation

- [General installation and build guide](docs/installation.md)
- [Windows setup](docs/installation-windows.md)
- [Linux setup](docs/installation-linux.md)
- [macOS setup](docs/installation-macos.md)
- [Binary size and performance](docs/performance.md)
- [Kotlin LSP and Gradle sync](docs/KOTLIN_LSP_AND_GRADLE_SYNC.md)
- [Architecture and data flow](docs/architecture.md)
- [Development and contribution guide](docs/development.md)
- [Manual Android hardware testing](docs/manual-testing.md)
- [Troubleshooting](docs/troubleshooting.md)

## CI and releases

The GitHub Actions workflow in `.github/workflows/release.yml` runs formatting, workspace checks, Clippy, tests and release builds for Windows x64, Linux x64, macOS ARM64 and macOS x64. The Windows job also builds the per-user Inno Setup installer.

Push a version tag (for example, `v0.1.0`) after reviewing CI. When all platform jobs pass, the release job publishes the portable binaries, `DroidForge-Setup-x64.exe` and `SHA256SUMS.txt` to a GitHub Release.

Check the [Actions tab](https://github.com/jigs1188/DroidForge/actions) for the latest run.

## Contributing

Bug reports, device compatibility fixes, UI improvements, tests, documentation and platform support are welcome.

1. Fork the repository.
2. Create a focused branch: `git checkout -b feat/short-description`.
3. Make the change and add or update tests.
4. Run formatting, checks, tests and Clippy.
5. Commit with a descriptive message.
6. Open a pull request with implementation details, test evidence and platform limitations.

Read [Development](docs/development.md) before changing crate boundaries, process execution or credential handling.

## License

The workspace declares `MIT OR Apache-2.0` in Cargo metadata. Ensure the corresponding license texts are present before distributing the project under those terms.

## Roadmap

- [ ] Complete end-to-end Android hardware acceptance on Windows, Linux and macOS.
- [ ] Finish native editor input, IME and mouse-selection ergonomics.
- [ ] Validate provider setup and connection workflows against real accounts and local Ollama instances.
- [ ] Add Linux packages and a signed/notarized macOS application bundle.
- [ ] Improve emulator/AVD management.
- [ ] Expand accessibility, keyboard navigation and UI automation tests.
- [ ] Establish a stable 1.0 release process.

---

**DroidForge** — Android development tools in a focused native workspace.

[Source code](https://github.com/jigs1188/DroidForge) · [Issues](https://github.com/jigs1188/DroidForge/issues) · [Actions](https://github.com/jigs1188/DroidForge/actions)