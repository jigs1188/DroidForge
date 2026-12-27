# Installation and Build Guide

This guide gives the common setup and source-build steps. For platform-specific downloadable builds, follow the dedicated guides:

- [Windows](installation-windows.md) — Windows setup executable, portable binary and Android SDK setup.
- [Linux](installation-linux.md) — runtime libraries, portable binary and Android SDK setup.
- [macOS](installation-macos.md) — Apple Silicon/Intel binaries and Android SDK setup.
- [Binary size and performance](performance.md) — verified executable metadata and startup benchmark procedure.

DroidForge is currently version 0.1.0. Version-tagged releases publish portable binaries after cross-platform CI passes. A per-user Windows setup executable is built by Inno Setup; MSI, AppImage/DEB and DMG packages are not generated yet.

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
$env:JAVA_HOME = "C:\Path\To\Your\JDK"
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

## 5. Publishing and downloading releases

The GitHub Actions workflow (`Release Build`) builds these assets across platforms when CI runners execute on tagged releases (`v*`):

| Platform | Asset name | Availability |
|---|---|---|
| Windows portable | `droidforge-windows-x64.exe` | [GitHub Releases](https://github.com/jigs1188/DroidForge/releases) |
| Windows Setup (Inno Setup) | `DroidForge-Setup-x64.exe` | CI tag builds (`publish-release` job) |
| Linux x64 | `droidforge-linux-x64` | CI tag builds (`publish-release` job) |
| macOS ARM64 | `droidforge-macos-arm64` | CI tag builds (`publish-release` job) |
| macOS x64 | `droidforge-macos-x64` | CI tag builds (`publish-release` job) |

Check the [GitHub Releases page](https://github.com/jigs1188/DroidForge/releases) to see which platform binaries and `SHA256SUMS.txt` files are currently attached. If your platform asset is not attached yet, build directly from source in Section 4 above.

After reviewing CI on `main`, create and push a version tag to trigger the automated cross-platform release workflow:

```bash
git tag v0.1.0
git push origin v0.1.0
```

The release job runs only after all four platform build/test jobs pass. It packages the Windows installer and attaches the assets plus `SHA256SUMS.txt` to the GitHub Release. If the tag already exists, choose the next unused version tag instead.

Linux and macOS downloads are portable executables, not native installers. Verify the checksum after downloading.

## 6. First launch

1. Open Setup Check or SDK Manager.
2. Confirm SDK, JDK, ADB and Gradle discovery.
3. Connect an Android device with USB debugging enabled.
4. Accept the RSA debugging authorization prompt.
5. Refresh the device list.
6. Open an Android Gradle project and run a build.

See [Manual Testing](manual-testing.md) for the full device workflow.

## 7. Uninstalling

For a Windows installer build, use Windows Settings → Apps → Installed Apps → DroidForge → Uninstall. For a portable or source build, remove the executable or cloned repository manually. Application data and OS keyring entries may be stored separately; remove credentials through the application or OS credential manager before deleting those directories.