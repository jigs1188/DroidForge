# Windows Installation Guide

This guide covers the Windows x64 installer, portable executable and source build.

## Option A: Portable executable (latest GitHub Release)

Download the pre-built Windows x64 portable executable and checksum from the [GitHub Releases page](https://github.com/jigs1188/DroidForge/releases/latest):

[Download droidforge-windows-x64.exe](https://github.com/jigs1188/DroidForge/releases/latest/download/droidforge-windows-x64.exe)

Save `droidforge-windows-x64.exe` in a folder you control and run it directly. Verify its SHA-256 against `SHA256SUMS.txt` attached to the release.

Windows builds are native **GUI-subsystem** executables (no console window) with bundled `Manrope` and `JetBrains Mono` typography, embedded SQLite, and GPU-accelerated `gpui` 0.3. The binary is currently unsigned, so Windows SmartScreen may show a prompt unless built locally from source.

## Option B: Windows Setup Installer (`DroidForge-Setup-x64.exe`)

When GitHub Actions CI completes a tagged release, the Inno Setup installer (`DroidForge-Setup-x64.exe`) is attached to the [GitHub Releases page](https://github.com/jigs1188/DroidForge/releases). It:

- Installs per-user under `%LOCALAPPDATA%\Programs\DroidForge` (no administrator rights required).
- Adds a DroidForge Start Menu shortcut and optional desktop shortcut.
- Provides an uninstaller through Windows Settings / Installed Apps.

The installer bundles only DroidForge; Android SDK, JDK, scrcpy, and Ollama are external prerequisites configured via Setup Check / SDK Manager.

If Windows reports a missing `VCRUNTIME140.dll`, install the Microsoft Visual C++ 2015–2022 Redistributable (x64) from Microsoft's [official download page](https://learn.microsoft.com/en-us/cpp/windows/latest-supported-vc-redist).

## Android development prerequisites

Install these separately:

- Android SDK command-line tools.
- Android SDK Platform-Tools (`adb`).
- The SDK platform and Build-Tools versions required by your Android project.
- A JDK compatible with the project's Android Gradle Plugin (JDK 17+ is a common baseline, not a universal guarantee).
- Optional: scrcpy for screen mirroring.
- Optional: Ollama for local AI inference.

Set environment variables if automatic discovery does not find the tools:

```powershell
$env:ANDROID_SDK_ROOT = "$env:LOCALAPPDATA\Android\Sdk"
$env:JAVA_HOME = "C:\Path\To\Your\JDK"
$env:Path += ";$env:ANDROID_SDK_ROOT\platform-tools"
adb version
java -version
```

Enable Developer Options and USB debugging on your Android phone. Connect it over USB, unlock it and accept the RSA authorization prompt.

## Build from source

Install Rust stable, Visual Studio Build Tools with the Desktop development with C++ workload, and a Windows SDK.

```powershell
git clone https://github.com/jigs1188/DroidForge.git
cd DroidForge
cargo fmt --all -- --check
cargo check --workspace
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo build --release -p droidforge-app
```

Run the development build with `cargo run -p droidforge-app`.

## Startup benchmark

To measure time to the first visible DroidForge window, use [scripts/measure-startup.ps1](../scripts/measure-startup.ps1). See [Performance](performance.md) for the measurement definition and limitations.