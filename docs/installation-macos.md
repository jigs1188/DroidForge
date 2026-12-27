# macOS Installation Guide

The release workflow targets both Apple Silicon (ARM64) and Intel (x64) macOS. It publishes executable binaries, not a signed/notarized `.app` bundle or DMG installer.

## 1. Prepare macOS

Install Xcode Command Line Tools:

```bash
xcode-select --install
```

## 2. Download or build

Check the [GitHub Releases page](https://github.com/jigs1188/DroidForge/releases) for `droidforge-macos-arm64` (Apple Silicon) or `droidforge-macos-x64` (Intel Mac) binaries when CI tagged releases are published. If no macOS binary is attached yet, build natively from source in Section 4 below.

After downloading or building the binary, run:

```bash
chmod +x ./droidforge-macos-arm64
./droidforge-macos-arm64
```

For an Intel Mac, use `droidforge-macos-x64` instead. Run the binary from Terminal so loader or permission errors are visible.

These are unsigned release binaries rather than notarized application bundles. macOS may show a Gatekeeper warning. Verify the file came from the official DroidForge GitHub Release before deciding whether to allow it in Privacy & Security.

## 3. Install Android development tools

Install Android command-line tools, Platform-Tools, the Android SDK Platform and Build-Tools required by your project, and a compatible JDK.

Example shell configuration:

```bash
export ANDROID_SDK_ROOT="$HOME/Library/Android/sdk"
export JAVA_HOME="/path/to/your/jdk"
export PATH="$ANDROID_SDK_ROOT/platform-tools:$PATH"
adb version
java -version
```

Install scrcpy separately for mirroring. Install and start Ollama separately if you intend to use local models.

## 4. Build from source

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

## 5. Packaging status

The repository includes a macOS `Info.plist` starting point. Signing, notarization, a complete `.app` bundle and DMG generation are not yet included in the release workflow.