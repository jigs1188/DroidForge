# DroidForge

**A lightweight, open-source alternative to Android Studio** — built in Rust with GPUI 0.3.0.

DroidForge is a modular, cross-platform Android development environment. It gives you device management, ADB, Gradle builds, logcat streaming, scrcpy mirroring, a code editor, integrated terminal, and AI assistant — without the heavyweight overhead of Android Studio.

---

## Why DroidForge?

| | DroidForge | Android Studio |
|---|---|---|
| **Language** | Rust | Java/Kotlin |
| **Footprint** | Lightweight | Heavy |
| **Install size** | Single binary | Several GB |
| **Startup** | Fast | Slow |
| **Open source** | Yes | Proprietary |
| **Modular crates** | Yes | No |

DroidForge is designed for developers who want a fast, scriptable, and transparent Android toolchain — no 5 GB install required.

---

## Features

- **Devices & ADB** — Device discovery, `adb devices -l` parsing, `getprop` enrichment, APK/AAB install, app launch, screenshot, push/pull, TCP connect, Mock ADB mode.
- **Gradle Builds** — Project parsing (`applicationId`, SDK versions, modules), `gradlew` execution (`assembleDebug`, `assembleRelease`, `bundleRelease`, `clean`, `test`), cancellation, artifact discovery.
- **Logcat** — Live `threadtime` streaming, pause/resume, severity filters, crash/ANR detection, native export.
- **Live Studio** — Official `scrcpy` discovery, separate native window mirroring per device, clean process lifecycle.
- **Code Editor** — Multi-tab syntax-highlighted viewer/editor for Kotlin, Java, XML, JSON, TOML, Gradle; undo/redo, dirty indicators, native file picker.
- **Integrated Terminal** — Cross-platform PTY-backed shell (`powershell.exe` on Windows, `$SHELL` on Linux/macOS).
- **AI Assistant** — OpenAI-compatible, Gemini, Anthropic, and local Ollama support with secret redaction and remote-consent enforcement.
- **Persistence** — SQLite with versioned migrations; stores only `secret_ref` identifiers, never plaintext API keys.
- **Themes** — Dark/Light modes with compact UI option.

---

## Tech Stack

- **Rust** stable (`rust-toolchain.toml`, MSRV 1.95+)
- **GPUI** (`gpui` + `gpui_platform` pinned to `=0.3.0`)
- **Tokio** async runtime
- **SQLite** via `rusqlite` (bundled)
- **OS Keyring** via `keyring`
- **Native Dialogs** via `rfd`
- **PTY Terminal** via `portable-pty`
- **HTTP** via `reqwest`, **Logging** via `tracing`

---

## Quick Start

### Prerequisites

- **Rust** (stable, 1.95+)
- **Android SDK** (platform-tools, build-tools, platform-34)
- **JDK 17+** (Eclipse Temurin recommended)
- **scrcpy** (for Live Studio mirroring)

### Build

```bash
git clone https://github.com/your-org/droidforge.git
cd droidforge
cargo build --release -p droidforge-app
```

### Run

```bash
cargo run -p droidforge-app
```

Or install the binary:

```bash
cargo install --path crates/droidforge-app
```

### One-Click Launch (Windows)

After installing, use the **DroidForge** shortcut on your Start Menu or Desktop. It launches as a detached GUI process — closing your terminal won't close DroidForge.

From PowerShell, launch detached:
```powershell
Start-Process droidforge
```

---

## Project Structure

```
droidforge/
├── crates/
│   ├── droidforge-app/          # GPUI desktop shell, editor, views
│   ├── droidforge-adb/          # ADB protocol & device management
│   ├── droidforge-devices/      # Device discovery & enrichment
│   ├── droidforge-build/        # Gradle build orchestration
│   ├── droidforge-logcat/       # Logcat streaming & parsing
│   ├── droidforge-streaming/    # scrcpy mirroring sessions
│   ├── droidforge-ai/           # AI assistant providers
│   ├── droidforge-persistence/  # SQLite database layer
│   ├── droidforge-process/      # PTY terminal & process spawning
│   ├── droidforge-projects/     # Gradle project parsing
│   ├── droidforge-core/         # Core types & commands
│   ├── droidforge-domain/       # Domain models
│   ├── droidforge-util/         # Shared utilities
│   └── droidforge-sdk/          # SDK/JDK/Gradle discovery
├── docs/
│   ├── installation.md          # SDK/JDK/scrcpy setup
│   ├── manual-testing.md        # Physical device checklist
│   ├── troubleshooting.md       # Common errors
│   ├── architecture.md          # Crate boundaries
│   └── development.md           # Contributing guide
├── packaging/
├── Cargo.toml
├── rust-toolchain.toml
└── README.md
```

---

## Documentation

- [`docs/installation.md`](docs/installation.md) — OS dependencies, Android SDK, JDK, scrcpy setup, release builds
- [`docs/manual-testing.md`](docs/manual-testing.md) — Physical Android device acceptance checklist
- [`docs/troubleshooting.md`](docs/troubleshooting.md) — ADB, keyring, PTY, AI provider errors
- [`docs/architecture.md`](docs/architecture.md) — Crate boundaries and design rules
- [`docs/development.md`](docs/development.md) — How to contribute

---

## Verification

```bash
cargo fmt --all -- --check
cargo check --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

---

## Contributing

DroidForge is open source and community-driven. We welcome contributions — bug reports, feature requests, documentation improvements, and pull requests.

1. Fork the repo
2. Create a feature branch (`git checkout -b feature/your-feature`)
3. Commit your changes (`git commit -m 'Add your feature'`)
4. Push to the branch (`git push origin feature/your-feature`)
5. Open a Pull Request

Please read [`docs/development.md`](docs/development.md) for our coding standards and crate-boundary rules.

---

## License

MIT License. See [`LICENSE`](LICENSE) for details.

---

## Roadmap

- [ ] Stable v1.0 release
- [ ] Linux & macOS packaged builds
- [ ] AVD emulator management
- [ ] Plugin system
- [ ] Cloud sync for projects & AI settings

---

**DroidForge** — Build Android apps without the bloat.
