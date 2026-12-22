# Windows Packaging Notes

Build the release executable on Windows x64:

```powershell
cargo build --release -p droidforge-app --target x86_64-pc-windows-msvc
```

The Cargo binary target is named `droidforge`, so the executable is:

`target/x86_64-pc-windows-msvc/release/droidforge.exe`

Recommended installer tooling: WiX Toolset (`cargo-wix`) or Inno Setup. Installer generation is not yet part of the current CI workflow.

Runtime requirements: Windows 10/11, PowerShell (`powershell.exe` by default or `DROIDFORGE_SHELL` override), optional Android SDK (`ANDROID_SDK_ROOT`), a JDK compatible with the Android project, and optional `scrcpy` for mirroring.