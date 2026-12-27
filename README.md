# DroidForge

**A lightweight, native Android IDE built from the ground up in pure Rust and GPU-accelerated GPUI.**

DroidForge delivers core Android development workflows in a single portable desktop executable with zero JVM, zero Electron, and zero WebView overhead: an IntelliJ/Android Studio *Islands*-inspired workspace, project templates & wizard, Android SDK & device discovery, Gradle builds, APK deployment, live Logcat, scrcpy mirroring, source inspection, an integrated terminal, and a privacy-gated AI assistant.

<p align="center"><strong>Rust (Edition 2024) · GPUI 0.3 (GPU-rendered) · Tokio · SQLite · ADB · Gradle · <code>#![forbid(unsafe_code)]</code></strong></p>

## Measured Benchmarks & Footprint

All runtime numbers below were directly measured on the release Windows build (`target/release/droidforge.exe`, `v0.1.0`) on consumer hardware (**Intel Core i5-10210U @ 1.60 GHz, 19.8 GB RAM, Windows 11 Home Build 26300 x64**):

| Metric | Measured Result | Notes & Methodology |
|---|---|---|
| **Portable Executable Size** | **21.40 MiB** (`22.44 MB` / `22,437,888 bytes`) | Single PE32+ x86-64 GUI binary (`lto = "thin"`, `strip = "symbols"`), including bundled **Manrope** + **JetBrains Mono** fonts, SQLite, and GPUI 0.3 |
| **Time to First Visible Window** | **671.5 ms median** (`676.7 ms mean`) | Measured with [`scripts/measure-startup.ps1`](scripts/measure-startup.ps1) across 5 runs after 1 warm-up (`719.0`, `671.5`, `660.0`, `660.6`, `672.2 ms`) |
| **Idle Working Set (RAM)** | **62.25 MiB** (Welcome) · **62.30 MiB** (IDE `--ide`) | Windows `Process.WorkingSet64` sampled ~1.2 s after launch |
| **Idle Private Memory** | **31.07 MiB** (Welcome & IDE `--ide`) | Windows `Process.PrivateMemorySize64` sampled ~1.2 s after launch |
| **Safety & Code Quality** | **`0` `unsafe` blocks** · **35/35 unit tests** | Workspace-enforced `unsafe_code = "forbid"`, `cargo clippy --workspace --all-targets -- -D warnings` clean, `cargo fmt` clean |
| **Modular Architecture** | **14 Cargo crates** | Clean separation across domain, persistence, ADB/devices, build, logcat, streaming, SDK, AI, and GPUI presentation |

> **Why Rust + GPUI?** Traditional JVM/Electron IDEs ship multi-hundred-megabyte runtimes and consume gigabytes of RAM at idle. DroidForge compiles to a self-contained **21.40 MiB** native GPU-rendered executable that opens in **0.67 s** and idles at **~31 MiB private memory** (`~62 MiB` working set). See [Binary Size and Performance](docs/performance.md) for the exact binary hash and benchmark methodology.

---

It is an actively developed **0.1.0** project. Platform packaging, hardware coverage, and parts of the deep code-editing experience continue to evolve — read the status and verification notes below before treating it as a full drop-in replacement for Android Studio.

## Features

| Area | Current scope |
|---|---|
| Android devices | ADB executable discovery, device listing/parsing, property enrichment, and common device actions through the ADB service layer. |
| Projects & Gradle | Android Gradle project inspection, wrapper task execution, build cancellation, output parsing, and APK/AAB artifact discovery. |
| SDK environment | Android SDK, platform-tools, build-tools, JDK, Gradle and emulator-related environment discovery. |
| Logcat | threadtime parsing, bounded buffering, filtering, stream controls, and crash/ANR detection. |
| Screen mirroring | Discovery and lifecycle management for the official scrcpy executable. Mirroring runs in its own native window. |
| Source editor | Multi-tab source editing/viewing for Kotlin, Java, XML, JSON, TOML and Gradle files, with syntax coloring and common editing operations. |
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

There is no published tagged release yet. After the first version tag passes CI, the following assets will be attached to the GitHub Release:

| Platform | Download |
|---|---|
| Windows installer | [DroidForge-Setup-x64.exe](https://github.com/jigs1188/DroidForge/releases/latest/download/DroidForge-Setup-x64.exe) |
| Windows portable | [droidforge-windows-x64.exe](https://github.com/jigs1188/DroidForge/releases/latest/download/droidforge-windows-x64.exe) |
| Linux x64 | [droidforge-linux-x64](https://github.com/jigs1188/DroidForge/releases/latest/download/droidforge-linux-x64) |
| macOS Apple Silicon | [droidforge-macos-arm64](https://github.com/jigs1188/DroidForge/releases/latest/download/droidforge-macos-arm64) |
| macOS Intel | [droidforge-macos-x64](https://github.com/jigs1188/DroidForge/releases/latest/download/droidforge-macos-x64) |

The Windows setup executable is generated from the release build with Inno Setup. It installs per-user and creates Start Menu shortcuts; a desktop shortcut is optional. The separate Windows portable `.exe` can be run directly. Linux and macOS assets are portable binaries, not installers. Releases include `SHA256SUMS.txt`.

See the [Windows](docs/installation-windows.md), [Linux](docs/installation-linux.md) and [macOS](docs/installation-macos.md) setup guides.

**Windows binary footprint:** the verified release executable (`target/release/droidforge.exe`) is `22,437,888` bytes (**21.40 MiB / 22.44 MB**), PE32+ x86-64 (SHA-256 `d23d9a8198e38ad02014756a453c57be5fe04ce686505f2fe63a1ff80393fd0d`). It is a portable, unsigned `.exe` with bundled `Manrope` and `JetBrains Mono` typography, embedded SQLite, and GPUI 0.3. Windows builds are native **GUI-subsystem** executables (no console window) with an embedded icon and native title bar, and can be launched detached from a terminal via the Start Menu/Desktop shortcut. The automated release pipeline rebuilds binaries from the tagged source; its output may not be byte-for-byte identical to the local release file.

**Startup & memory performance:** measured on Windows 11 Build 26300 (`Intel Core i5-10210U @ 1.60 GHz`, `19.8 GB RAM`) via [`scripts/measure-startup.ps1`](scripts/measure-startup.ps1), DroidForge reaches its first visible window in **671.5 ms median** (**676.7 ms mean** across 5 runs after 1 warm-up) and idles at **62.25 MiB Working Set / 31.07 MiB Private Memory** in the Welcome Window (**62.30 MiB Working Set / 31.07 MiB Private Memory** in IDE mode `--ide`). See [Binary Size and Performance](docs/performance.md) for full details.

## What's changed

- **IntelliJ / Android Studio *Islands* UI & Welcome Studio**: floating rounded islands (`Obsidian Forge` dark & `Studio Daylight` light themes), unified IDE header with project switcher and grouped Run Widget, `Ctrl+K` Search Everywhere, SVG tool-window stripes, Android Studio template picker (`Empty Activity`, `Empty Views Activity`, `Bottom Navigation Views`), and an inline New Project Wizard.
- **Bundled studio typography & vector iconography**: embedded `Manrope` UI font + `JetBrains Mono` code/metrics font and crisp native 24x24 SVG icons across all panels.
- Windows builds are **GUI-subsystem** executables (no console window) with a native title bar, an embedded application icon, and one-click/detached launching — closing a terminal no longer closes the app.
- Release CI & Windows installer packaging (`packaging/windows/droidforge.iss`, `SHA256SUMS`/per-artifact checksums, reproducible `Cargo.lock`).
- Workspace quality gates enforced across all 14 pure-Rust crates: `unsafe_code = "forbid"`, `cargo fmt`, `cargo clippy --workspace --all-targets -- -D warnings`, and 35 passing unit tests.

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

Provider configuration in the current UI supports:

- **OpenAI** — API key, model ID and optional base URL.
- **Anthropic** — API key, model ID and optional base URL.
- **Google Gemini** — API key, model ID and optional base URL.
- **Ollama** — local server URL and installed-model discovery/refresh; no API key is required by default.
- **OpenAI-compatible** — custom endpoint, model ID and optional API key.

Saved providers can be edited, tested, selected as the default, cleared or deleted. Model IDs can be entered manually; suggested model presets are convenience values, not a guarantee that the model is available to your account.

Remote providers require valid credentials and network access. Ollama requires a running local server and an installed model. Use **Test Connection** after saving or editing a provider to verify the configured endpoint and credentials.

API key values are handled through the OS credential-store abstraction. SQLite stores secret references, not plaintext key values. Remote source code, build output or Logcat context must pass the application's consent policy before transmission. Never commit API keys, tokens or credential exports.

## Workspace architecture

DroidForge is organized as a 14-crate Cargo workspace:

| Crate | Responsibility |
|---|---|
| droidforge-app | GPUI desktop application, application state, editor and views |
| droidforge-core | Application orchestration, command/event handling and service coordination |
| droidforge-domain | Shared domain models, commands, events and settings |
| droidforge-adb | ADB client abstraction, executable integration and parsers |
| droidforge-devices | Device discovery, enrichment and device management |
| droidforge-build | Gradle task execution planning, process lifecycle and artifact handling |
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