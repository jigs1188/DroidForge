# Installing & Building DroidForge (V9 RC)

## System Requirements
- **Rust stable** `1.95+` (`rustup update stable`)
- **Linux (Ubuntu/Debian)**:
  ```bash
  sudo apt-get install -y build-essential pkg-config cmake \
    libfontconfig1-dev libfreetype6-dev \
    libx11-dev libxkbcommon-dev libxkbcommon-x11-dev \
    libwayland-dev libvulkan-dev libdbus-1-dev
  ```
- **macOS**: Xcode Command Line Tools (`xcode-select --install`)
- **Windows**: Visual Studio Build Tools (C++ Desktop workload) + Windows SDK

## Optional Runtime Dependencies (Not Bundled)
- **Android SDK** (`platform-tools`, `build-tools`, `platforms;android-35`) via `ANDROID_SDK_ROOT` or `ANDROID_HOME`
- **JDK 17+** (Eclipse Temurin recommended) via `JAVA_HOME`
- **Gradle Wrapper**: DroidForge uses each project's `gradlew` / `gradlew.bat`
- **scrcpy** (optional, for Live Studio window mirroring): https://github.com/Genymobile/scrcpy
- **Ollama** (optional, for local offline AI explanations): https://ollama.com

## Build & Verify from Source
```bash
cargo fmt --all -- --check
cargo check --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo build --release -p droidforge-app
```

## Release Targets & Packaging
`.github/workflows/release.yml` runs formatting, check, Clippy, tests, and release binary builds on:
- `x86_64-unknown-linux-gnu` (`droidforge-linux-x64`)
- `x86_64-pc-windows-msvc` (`droidforge-windows-x64`)
- `aarch64-apple-darwin` (`droidforge-macos-arm64`)
- `x86_64-apple-darwin` (`droidforge-macos-x64`)

> Native installer bundles (MSI, AppImage/DEB, DMG) and application icons are not yet configured in the CI workflow and must be packaged externally or added in a follow-up packaging step.
