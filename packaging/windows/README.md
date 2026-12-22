# Windows Packaging Notes

- Build the release executable on Windows x64 with:
  `cargo build --release -p droidforge-app --target x86_64-pc-windows-msvc`
- Executable path: `target/x86_64-pc-windows-msvc/release/droidforge-app.exe`
- Recommended installer tooling: WiX Toolset (`cargo-wix`) or Inno Setup once an application icon (`.ico`) is supplied.
- Runtime requirements: Windows 10/11, PowerShell (`powershell.exe` default or `DROIDFORGE_SHELL`), optional Android SDK (`ANDROID_SDK_ROOT`), JDK 17+, and `scrcpy`.
