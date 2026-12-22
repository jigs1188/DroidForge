# Installation and Build Guide

This guide covers building DroidForge from source and installing the external tools needed for Android development.

DroidForge is currently version 0.1.0. The repository's release workflow builds platform binaries; it does not yet generate signed native installers.

## 1. Prerequisites

### Rust

Install Rust through [rustup](https://rustup.rs/). The workspace declares Rust 1.95 or newer:

```bash
rustup update stable
rustup component add rustfmt clippy
rustc --version
cargo --version
```

### Windows

Install Visual Studio Build Tools with the **Desktop development with C++** workload and a Windows SDK. Use PowerShell or Developer PowerShell with the MSVC toolchain available.

### Linux (Ubuntu/Debian)

```bash
sudo apt-get update
sudo apt-get install -y build-essential pkg-config cmake \
  libfontconfig1-dev libfreetype6-dev \
  libx11-dev libxkbcommon-dev libxkbcommon-x11-dev \
  libwayland-dev libvulkan-dev libdbus-1-dev
```

Other distributions may require equivalent package names.

### macOS

Install Xcode Command Line Tools:

```bash
xcode-select --install
```

## 2. Android toolchain

DroidForge does not bundle the Android SDK or JDK. Install Android SDK command-line tools, Platform-Tools, the SDK Platform and Build-Tools required by your project, and a compatible JDK.

The workspace documentation recommends JDK 17+, but the exact compatible version depends on the project's Android Gradle Plugin.

Set environment variables where needed.

**Windows PowerShell**

```powershell
$env:ANDROID_SDK_ROOT = "$env:LOCALAPPDATA\Android\Sdk"
$env:JAVA_HOME = "C:\Program Files\Eclipse Adoptium\jdk-17"
$env:Path += ";$env:ANDROID_SDK_ROOT\platform-tools"
```

**Linux/macOS**

```bash
export ANDROID_SDK_ROOT="$HOME/Android/Sdk"
export JAVA_HOME="/path/to/your/jdk"
export PATH="$ANDROID_SDK_ROOT/platform-tools:$PATH"
```

Verify:

```bash
adb version
java -version
```

The Android project should include its Gradle Wrapper (`gradlew` or `gradlew.bat`).

## 3. Optional tools

- **scrcpy** — required only for Live Studio mirroring. Install from the [official project](https://github.com/Genymobile/scrcpy) and verify `scrcpy --version`.
- **Ollama** — required only for local Ollama inference. Install from [ollama.com](https://ollama.com), start its server and pull at least one model.
- **Remote AI credentials** — configure credentials through the application/provider workflow. Never commit API keys.

## 4. Clone and build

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

Cargo package name: `droidforge-app`  
Executable target: `droidforge`

## 5. CI release binaries

The workflow `.github/workflows/release.yml` defines:

| Platform | Rust target | Artifact name |
|---|---|---|
| Linux x64 | `x86_64-unknown-linux-gnu` | `droidforge-linux-x64` |
| Windows x64 | `x86_64-pc-windows-msvc` | `droidforge-windows-x64` |
| macOS ARM64 | `aarch64-apple-darwin` | `droidforge-macos-arm64` |
| macOS x64 | `x86_64-apple-darwin` | `droidforge-macos-x64` |

These names refer to workflow artifacts containing compiled binaries, not MSI, AppImage, DEB or DMG installers. Confirm the relevant workflow run succeeded before downloading an artifact.

## 6. First launch

1. Open Setup Check or SDK Manager.
2. Confirm SDK, JDK, ADB and Gradle discovery.
3. Connect an Android device with USB debugging enabled.
4. Accept the RSA debugging authorization prompt.
5. Refresh the device list.
6. Open an Android Gradle project and run a build.

See [Manual Testing](manual-testing.md) for the full device workflow.

## 7. Uninstalling

For a source build, remove the cloned repository and any binary copied or installed manually. Application data and OS keyring entries may be stored separately; inspect the platform-specific application data directory and remove credentials through the application or OS credential manager before deleting those directories.