# Windows Installation Guide

This guide covers the Windows x64 installer, portable executable and source build.

## Option A: Install using the setup executable

After a tagged GitHub Release has been published, download:

[Download DroidForge Setup for Windows x64](https://github.com/jigs1188/DroidForge/releases/latest/download/DroidForge-Setup-x64.exe)

Run `DroidForge-Setup-x64.exe`. The Inno Setup installer:

- Installs per-user under `%LOCALAPPDATA%\Programs\DroidForge` (no administrator rights required).
- Adds a DroidForge Start Menu shortcut.
- Offers an optional desktop shortcut.
- Provides an uninstaller through Windows Settings / Installed Apps.

The installer bundles the application executable but does **not** install Android SDK, JDK, scrcpy or Ollama. Configure those separately using Setup Check / SDK Manager.

## Option B: Portable executable

[Download the portable Windows x64 executable](https://github.com/jigs1188/DroidForge/releases/latest/download/droidforge-windows-x64.exe)

Save `droidforge-windows-x64.exe` in a folder you control and run it directly. It does not create shortcuts or an uninstall entry.

The executable supplied for this audit is 19,590,144 bytes (18.68 MiB), Windows x64 PE32+. Static inspection found that this sample is unsigned and uses the Windows console subsystem. The release pipeline rebuilds binaries from source, so the published file may have different metadata and hash.

If Windows reports a missing `VCRUNTIME140.dll`, install the Microsoft Visual C++ 2015–2022 Redistributable (x64) from Microsoft's [official download page](https://learn.microsoft.com/en-us/cpp/windows/latest-supported-vc-redist). Only download binaries from the official repository and verify the release checksum.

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