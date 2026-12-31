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
  - `inspect_gradle_project()`: detects Gradle root, `settings.gradle(.kts)` (including multi-line `include(...)`, Groovy/Kotlin DSL, and nested modules such as `:mobile:app`), root & module `build.gradle(.kts)` (`buildscript` classpath and plugin versions), `gradle-wrapper.properties` distribution version, `gradle/libs.versions.toml` version catalog (`[versions]` and `[plugins]`), and Android application modules (`com.android.application`).
- **`crates/droidforge-build`**:
  - `plan_gradle_task()` & `plan_stop_gradle_daemons()`: executes the selected project's Gradle Wrapper (`gradlew` / `gradlew.bat`) asynchronously through `ProcessRunner` — never via shell interpolation, `taskkill`, or `pkill`.
- **`crates/droidforge-core`**:
  - Orchestrates `LspClient` lifecycle, `SyncGradleProject` (`CancelGradleSync`), and `StopGradleDaemons` asynchronously off the GPUI UI thread.
  - Refreshes the language server via `workspace/didChangeWatchedFiles` when Gradle configuration files are saved, inspecting the actual `Result` before reporting `lsp_import_active`.
  - Distinguishes **Gradle inspection**, **Gradle dependency resolution** (`<discovered_app_module>:dependencies --configuration debugCompileClasspath`), **Kotlin LSP workspace refresh**, and **Kotlin symbol indexing**, and emits explicit errors when the Gradle Wrapper is missing.
- **`crates/droidforge-app`**:
  - Native GPUI editor autocomplete popup (`Up`/`Down`, `Enter`/`Tab`, `Esc`), signature help bar, hover strip, live semantic highlighting (falling back to `tokenize_line` when offline), clickable Find References panel, inline diagnostic banner + gutter markers, and Gradle Sync / Cancel Sync controls.
  - **Build Manager → Stop Daemons**: opens a warning confirmation dialog explaining that Gradle's `--stop` stops background daemons **of the same Gradle version for the current OS user across all projects**, disables itself during active builds or when no wrapper is present, prevents duplicate in-flight requests, logs output to the Event/Build log, and pairs with an opt-in **Settings → General → Stop Gradle Daemons After Build** toggle (disabled by default).

## 4. Verification Status

Verification distinguishes **deterministic mock/unit tests** from **real-project and live-LSP checks**:

### Verified Locally with Mock / Unit Tests (Windows 11 x64)
- **`cargo fmt --all -- --check`**, **`cargo clippy --workspace --all-targets -- -D warnings`**, and **`cargo test --workspace`** (**64/64 unit tests passing** across all 15 crates, zero failures, zero `unsafe` blocks).
- **LSP JSON-RPC (`crates/droidforge-lsp`)**: `Content-Length` stdio framing, POSIX/Windows `file://` URI encoding, UTF-8 ↔ UTF-16 offset conversion, and full in-process mock server (`tokio::io::duplex`) covering `initialize`, `didOpen` + `publishDiagnostics`, `completion`, `signatureHelp`, `hover`, `definition`, `references`, `codeAction` (`source.organizeImports`), `semanticTokens/full`, `didChange`, `didSave`, `didClose`, `shutdown`, `exit`, crash/disconnect detection (`connected` state check), cancellation, and missing binary handling.
- **Gradle Sync & Module Inspection (`crates/droidforge-projects`, `crates/droidforge-core`)**: Kotlin DSL, Groovy DSL, nested multi-module (`:mobile:app`), version catalogs, wrapper missing failure emission, discovered app-module dependency resolution, LSP workspace-refresh error preservation, and clean sync cancellation.
- **Gradle Daemon Management (`crates/droidforge-build`, `crates/droidforge-core`)**: Mock-process tests covering Windows `gradlew.bat --stop`, Unix `gradlew --stop`, `--stop` argument + working directory assertions, missing wrapper handling, non-zero exit failures, duplicate stop-request rejection, and active-build protection.

### Verified with Real Local Android Projects & Tooling
- **Real Android Kotlin Project (`OpenSkydive`, AGP `8.7.3`, Kotlin `2.0.21`, `:app` Jetpack Compose + NDK/CMake)**:
  - Verified `:app:dependencies --configuration debugCompileClasspath` (exit `0`, 475 lines resolved, `45.33s`), `:app:testDebugUnitTest` (exit `0`, `14.43s`), and `:app:assembleDebug` (exit `0`, `248.74s`, producing `app-debug.apk`) via cached Gradle `8.13` without modifying tracked project files, signing config, or `local.properties`.
  - Opened live in DroidForge UI: verified `MainActivity.kt` syntax highlighting, IntelliSense bar, Settings General controls, Build Manager `Stop Daemons` disabled state when no root wrapper exists, and `Sync Project with Gradle` accurately reporting `Sync failed` (`Gradle Wrapper missing`) instead of silently succeeding.
- **Real Gradle Wrapper Daemon Stop**:
  - Verified `gradlew.bat --stop` (Gradle `8.10.2`) against a wrapper-equipped local Android project cleanly terminating a live background daemon (`1 Daemon stopped`, exit `0`).
- **Real Android Capacitor Monorepo (`Whisper Notes`, AGP `8.7.2`, Gradle `8.11.1`, `:app` + auto-selected Android Studio JBR 21)**:
  - Verified automatic monorepo Android root resolution (`client/android`), live Gradle Sync (`Synced`, `:app` dependency resolution), Explorer filtering/scrolling, and clean Java/JS syntax badge display inside the live GPUI interface.

### Blocked by Missing Prerequisite / Remaining Limitations
- **Real JetBrains `kotlin-lsp` Integration Tests (`Blocked by missing prerequisite`)**: `kotlin-lsp` / `intellij-server` is not installed on the validation machine (DroidForge does not bundle JetBrains' proprietary binaries). Live end-to-end completion, hover, diagnostics, go-to-definition, references, organize imports, and semantic tokens against the real server remain unverified until the user installs `kotlin-lsp`.
- **No Android Studio Parity Claim**: AGP import in JetBrains `kotlin-lsp` remains experimental; full Android Studio parity and production-ready Compose Preview are **not** claimed.
