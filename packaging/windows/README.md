# Windows Packaging

The Windows release includes both a portable executable and a per-user installer.

## Build the application executable

```powershell
cargo build --release -p droidforge-app --target x86_64-pc-windows-msvc
```

The Cargo binary target is `droidforge`, producing:

`target/x86_64-pc-windows-msvc/release/droidforge.exe`

## Build the Inno Setup installer

Install Inno Setup 6, then run from the repository root:

```powershell
$source = (Resolve-Path 'target\x86_64-pc-windows-msvc\release').Path
$output = Join-Path $PWD 'dist\windows'
New-Item -ItemType Directory -Force -Path $output | Out-Null
& "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe" "/DSourceDir=$source" "/DOutputDir=$output" "/DAppVersion=0.1.0" 'packaging\windows\droidforge.iss'
```

Output: `dist/windows/DroidForge-Setup-x64.exe`.

The installer is per-user (`%LOCALAPPDATA%\Programs\DroidForge`), creates a Start Menu shortcut and offers an optional desktop shortcut. The installer does not bundle the Android SDK, JDK, scrcpy or Ollama.

The GitHub Actions release workflow installs Inno Setup, builds the portable executable, packages the installer and uploads both to a version-tagged GitHub Release.

Code signing is not configured. The app and installer are currently unsigned; users may see Windows security warnings. Add a trusted code-signing certificate before distributing production releases.

Runtime requirements: Windows 10/11, x64, a compatible Microsoft Visual C++ runtime if not already present, optional Android SDK (`ANDROID_SDK_ROOT`), a JDK compatible with the Android project, and optional `scrcpy` for mirroring.