# Kotlin Language Intelligence & Gradle Project Sync

## 1. JetBrains Kotlin LSP Evaluation (`Kotlin/kotlin-lsp`)

Evaluated against JetBrains' official repository (<https://github.com/Kotlin/kotlin-lsp>) and documentation (<https://kotlinlang.org/docs/kotlin-lsp.html>):

| Dimension | Finding |
| :--- | :--- |
| **Latest Release (Dec 2026)** | `v271.6135.0` (Alpha / pre-alpha weekly builds from `master`) |
| **Licensing & Redistribution** | GitHub source code is **Apache-2.0**, however the compiled server embeds proprietary parts of IntelliJ IDEA, JetBrains Air, and Fleet (VS Code extension uses the JetBrains Free Plugin License). **Decision: Do NOT bundle or redistribute** binaries in DroidForge. Users install `kotlin-lsp` independently and DroidForge discovers it on `PATH` or via Settings. |
| **Supported Platforms** | Standalone archives published for `macOS-x64`, `macOS-arm64`, `Linux-x64`, `Linux-arm64`, `Windows-x64`, `Windows-arm64`. |
| **Executable & Transport** | Uses `bin/intellij-server --stdio` (legacy `kotlin-lsp.sh` is deprecated). Stdio mode isolates JVM stdout from the LSP `Content-Length` framing channel (`v262.4739.0+`). |
| **Java Requirements** | Recent standalone builds bundle their own runtime (zero-dependency default). Unbundled builds require JDK 25 for the server runtime; Gradle/symbol resolution honors `JAVA_HOME` (JDK 17+ recommended for modern AGP/Gradle). |
| **Android Gradle Plugin (AGP)** | Explicitly **experimental**. Recent releases fixed `ClassCastException` on Android Gradle import (`v263.4702.0`), `R` class resolution in Android library modules (`v271.4960.0`), and `onVariants` script false positives (`v271.4960.0`). |

## 2. Installing Kotlin LSP

- **macOS (Homebrew)**: `brew install JetBrains/utils/kotlin-lsp`
- **Linux / Windows / Manual**: Download the standalone archive from <https://github.com/Kotlin/kotlin-lsp/releases>, unpack it, and either place `bin/intellij-server` (or a `kotlin-lsp` symlink) on `PATH` or set the executable path in **Settings → Editor → Kotlin LSP Executable Path**.

## 3. Architecture Overview

- **`crates/droidforge-lsp`** (new modular crate, zero new external dependencies, `unsafe_code = "forbid"`):
  - `protocol.rs`: JSON-RPC 2.0 `Content-Length` framing, Windows/POSIX `file://` URI conversion, UTF-8 ↔ UTF-16 position conversion, typed parsers for diagnostics, completion, signature help, hover, definition, references, organize imports, and semantic tokens.
  - `client.rs`: Non-blocking async stdio client with `initialize`/`initialized`/`shutdown`/`exit`, synchronized document version tracking (`didOpen`, `didChange`, `didSave`, `didClose`), request cancellation (`$/cancelRequest`), timeouts, crash detection (`Exited` notification), and `workspace/didChangeWatchedFiles` refresh.
- **`crates/droidforge-projects`**:
  - `inspect_gradle_project()`: detects Gradle root, `settings.gradle(.kts)`, root `build.gradle(.kts)`, `gradle-wrapper.properties` distribution version, `gradle/libs.versions.toml` version catalog (AGP/Kotlin versions), and Android application modules (`com.android.application`).
- **`crates/droidforge-core`**:
  - Orchestrates `LspClient` lifecycle and `SyncGradleProject` asynchronously off the GPUI UI thread.
  - Refreshes the language server via `workspace/didChangeWatchedFiles` when Gradle configuration files are saved.
  - Never labels `gradlew help`/`gradlew tasks` as a full Android project sync; runs explicit inspection + LSP notification + `:app:dependencies --configuration debugCompileClasspath` resolution.
- **`crates/droidforge-app`**:
  - Native GPUI editor autocomplete popup (keyboard `Up`/`Down`, `Enter`/`Tab` insert, `Esc` dismiss, click-to-accept), signature help bar, hover strip, live semantic highlighting (falling back to `tokenize_line` when offline), clickable Find References panel, inline current-line diagnostic banner + gutter markers, and Gradle Sync controls in the Right Gradle panel, Editor IntelliSense bar, Statusbar, and Settings.
  - Retains the lightweight line tokenizer as an automatic fallback when `kotlin-lsp` is unavailable.

## 4. Verification Status

### Verified Locally on Windows 11 x64
- **`cargo fmt --all -- --check`**, **`cargo clippy --workspace --all-targets -- -D warnings`**, and **`cargo test --workspace`** (**50/50 unit tests passing** across all 15 crates, zero failures).
- LSP JSON-RPC 2.0 `Content-Length` framing, POSIX/Windows URI encoding, and UTF-8 ↔ UTF-16 offset conversion (`crates/droidforge-lsp`).
- Full in-process mock LSP server test (`tokio::io::duplex`) covering `initialize`, `didOpen` + `publishDiagnostics`, `completion`, `signatureHelp`, `hover`, `definition`, `references`, `codeAction` (`source.organizeImports`), `semanticTokens/full`, `didChange`, `didSave`, `didClose`, `shutdown`, and `exit`, plus crash/disconnect handling and missing-binary checks (`crates/droidforge-lsp`).
- Gradle root, wrapper version (`gradle-8.11.1-bin.zip`), version catalog (`libs.versions.toml`), and Android app module inspection (`crates/droidforge-projects`).
- Editor prefix-completion insertion, reverse-order LSP organize-imports text edits, and Gradle task flag-injection guards (`crates/droidforge-app`, `crates/droidforge-build`).
- Sample Android Kotlin Gradle project added at `samples/android-kotlin-sample/` (run `gradle wrapper` inside the sample directory when a local Gradle distribution is available to generate `gradlew`/`gradle-wrapper.jar`).

### Remaining External Runtime Limitations
- Live end-to-end execution against JetBrains `kotlin-lsp` (`v271.6135.0+`) is opt-in and requires the user to install `kotlin-lsp` separately (`intellij-server` is not bundled due to JetBrains licensing).
- Full Android Studio parity is **not** claimed: AGP import in JetBrains `kotlin-lsp` remains experimental, and complex multi-variant / Compose compiler setups may still require Android Studio.
