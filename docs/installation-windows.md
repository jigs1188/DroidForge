# Windows Installation Guide

This guide covers the portable Windows x64 build and building DroidForge from source.

## Option A: Download the Windows build

After a tagged GitHub Release has been published, download:

[Download DroidForge for Windows x64](https://github.com/jigs1188/DroidForge/releases/latest/download/droidforge-windows-x64.exe)

The download is a **portable executable**, not an MSI installer. It does not create Start Menu entries or install Android SDK components.

1. Download `droidforge-windows-x64.exe` from the latest release.
2. Save it in a folder you control, for example `%LOCALAPPDATA%\Programs\DroidForge\`.
3. Run the executable. You can create a desktop shortcut manually if desired.
4. If Windows reports a missing `VCRUNTIME140.dll`, install the Microsoft Visual C++ 2015–2022 Redistributable (x64) from Microsoft's [official download page](https://learn.microsoft.com/en-us/cpp/windows/latest-supported-vc-redist).
5. Open Setup Check / SDK Manager and configure the Android toolchain.

Only download release binaries from the official repository. Unsigned builds may trigger a Windows security warning; verify the release source and checksum before running them.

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

## Option B: Build from source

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

Run the development build:

```powershell
cargo run -p droidforge-app
```

## Supplied executable

The executable supplied for this repository audit is 19,590,144 bytes (18.68 MiB), Windows x64 PE32+. It is an executable, not an installer. Static inspection found that it is unsigned and uses the Windows console subsystem.

That file was inspected statically but could not be launched in this Linux audit environment. No startup-time or runtime-performance figure is claimed. Use the repository's Windows startup benchmark script to measure time to the visible DroidForge window on a real Windows machine.