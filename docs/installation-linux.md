# Linux Installation Guide

DroidForge's release workflow targets Linux x86-64. The workflow publishes a portable binary, not a DEB, RPM or AppImage package.

## 1. Install system dependencies

On Ubuntu/Debian, install the native libraries used by GPUI:

```bash
sudo apt-get update
sudo apt-get install -y \
  libfontconfig1 libfreetype6 \
  libx11-6 libxkbcommon0 libxkbcommon-x11-0 \
  libwayland-client0 libvulkan1 libdbus-1-3
```

For building from source, install the corresponding development packages too:

```bash
sudo apt-get install -y build-essential pkg-config cmake \
  libfontconfig1-dev libfreetype6-dev \
  libx11-dev libxkbcommon-dev libxkbcommon-x11-dev \
  libwayland-dev libvulkan-dev libdbus-1-dev
```

Other distributions need equivalent runtime and development packages. The exact set depends on the display backend and libraries available on the system.

## 2. Download or build

Check the [GitHub Releases page](https://github.com/jigs1188/DroidForge/releases) for published Linux `droidforge-linux-x64` assets (produced when GitHub Actions CI runs on tagged releases). If no Linux binary is attached to the current release yet, build directly from source in Section 4 below.

If downloading `droidforge-linux-x64` from Releases:

```bash
chmod +x ./droidforge-linux-x64
./droidforge-linux-x64
```

If the application cannot start, launch it from a terminal to capture loader or display-backend errors. Do not run it with `sudo` unless a specific operation requires elevated privileges.

## 3. Install Android development tools

Install Android SDK command-line tools, Platform-Tools, the SDK Platform and Build-Tools required by your project, plus a compatible JDK.

Example environment configuration:

```bash
export ANDROID_SDK_ROOT="$HOME/Android/Sdk"
export JAVA_HOME="/path/to/your/jdk"
export PATH="$ANDROID_SDK_ROOT/platform-tools:$PATH"
adb version
java -version
```

Install scrcpy separately if you want device mirroring. Install and start Ollama separately if you want local model inference.

## 4. Build from source

Install Rust stable and the Linux development packages from section 1, then run:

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

## 5. Desktop integration

The repository contains `packaging/linux/droidforge.desktop` as desktop-entry metadata. A complete package installer and icon installation step are not part of the current release workflow. Until a distribution package is provided, run the binary directly or create a desktop shortcut that points to its absolute path.