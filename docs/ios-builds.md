# Native iOS Builds in DroidForge

DroidForge includes native iOS / Xcode build support via the `droidforge-ios` crate and the **Build Manager → iOS (Xcode)** tab.

## Host Requirements

iOS builds and simulators **require macOS with Apple's Xcode toolchain**. DroidForge does **not** use Gradle to build iOS apps and will explicitly report `UnsupportedHost` on Windows and Linux.

On macOS:
1. Install **Xcode** from the Mac App Store or Apple Developer portal.
2. Select the active developer directory if needed:
   ```bash
   sudo xcode-select -s /Applications/Xcode.app/Contents/Developer
   ```
3. Accept the Xcode license once:
   ```bash
   sudo xcodebuild -license accept
   ```
4. Install at least one **iOS Simulator runtime** via Xcode → Settings → Platforms (or `xcodebuild -downloadPlatform iOS`).

## Project Detection

`droidforge-ios` detects iOS projects in the active project root by looking for:
- `.xcworkspace` (preferred when present, e.g., CocoaPods / multi-project workspaces)
- `.xcodeproj`
- `Package.swift` (Swift Package Manager projects)

When `xcodebuild` is available on macOS, DroidForge runs `xcodebuild -list -json` to discover **schemes**, **targets**, and **build configurations** (`Debug`, `Release`, etc.).

## Simulator Build Flow

1. Open **Build Manager → iOS (Xcode)**.
2. Click **Refresh / Detect** to probe Xcode, simulator runtimes, and project schemes.
3. Choose a **Scheme**, **Configuration** (`Debug` / `Release`), and **Simulator**.
4. Click **Build for Simulator** to run `xcodebuild` targeting `id=<simulator_udid>` with a dedicated DerivedData directory.
5. When a `.app` bundle is produced, the artifact card shows its output path, size, and duration with **Open Folder**, **Copy Path**, and **Install on Simulator** (`xcrun simctl install`).
6. Use **Boot Simulator** (`xcrun simctl boot`) before installing or launching apps if the simulator is shut down.

## Device Archive & IPA Export

- **Build Archive** runs `xcodebuild archive` to produce an `.xcarchive` bundle (typically `Release`).
- Real device builds and `.ipa` exports require valid Apple Developer **code signing identities**, **team ID**, and **provisioning profiles** configured in Xcode or via an `ExportOptions.plist`.
- `droidforge-ios` also provides `plan_export_ipa` for exporting signed `.ipa` archives when an `ExportOptions.plist` is supplied.

## Current Limitations

- **No local builds on Windows/Linux**: Building and running simulators locally requires macOS + Xcode. A `RemoteMacBuildHost` trait stub exists in `droidforge-ios` as an extension point for future remote Mac build hosts.
- **Unvalidated on live macOS hardware**: Command planning, JSON parsing (`xcodebuild -list -json`, `xcrun simctl list devices --json`), error classification, and project detection are covered by unit tests in `droidforge-ios`, but end-to-end execution against a real Xcode installation and physical iOS device has not been run from this environment.
