# Product

<!-- impeccable:product-schema 1 -->

## Platform

android

## Users

Android engineers and indie mobile developers on Windows, Linux, and macOS who want a fast, lightweight native alternative to full Android Studio for editing Kotlin/Java/XML/Gradle projects, managing ADB devices, running Gradle builds, inspecting Logcat, mirroring screens via scrcpy, and debugging with local or cloud AI.

## Product Purpose

Deliver a sub-second, low-memory native Rust desktop IDE (`gpui`) that covers the daily Android build-run-debug loop without JVM bloat while preserving the familiar Android Studio mental model.

## Positioning

A 100% pure-Rust, GPUI-accelerated Android IDE (~20 MB native binary) with real Gradle builds, live ADB/Logcat/scrcpy integration, SQLite persistence, OS-keyring AI provider credentials, and zero WebView or Electron overhead.

## Operating Context

- Local Gradle Android projects (`settings.gradle(.kts)`, `build.gradle(.kts)`, `AndroidManifest.xml`, Kotlin/Java/XML sources)
- Physical USB / TCP/IP Android devices and local Android Virtual Devices via `adb` and `emulator`
- Optional `scrcpy` native screen mirroring windows
- Local Ollama or user-consented cloud AI providers (OpenAI, Gemini, Anthropic, OpenAI-compatible)

## Capabilities and Constraints

- 100% Rust workspace (`droidforge-app` + 13 core/domain/platform crates); Android-only scope
- Real OS dialogs via `rfd`, SQLite storage via `rusqlite`, OS keyring secrets via `keyring`
- Bundled offline typography (`Manrope` + `JetBrains Mono`) embedded directly in the binary via `include_bytes!`
- Strict `unsafe_code = "forbid"`, `cargo fmt`, and `cargo clippy --workspace --all-targets -- -D warnings`
- Never silently download SDK components or send source/logs to remote AI without explicit user consent

## Brand Commitments

- Name: DroidForge
- Visual language: Native Android Studio (JetBrains New UI / Islands) — structured, restrained, high-signal, developer-first, no emojis as UI icons
- Dual theme: Obsidian Forge (Dark, default) and Studio Daylight (Light)

## Product Principles

1. Earned studio familiarity: every toolbar slot, tool window rail, project tree, and shortcut follows Android Studio muscle memory.
2. Zero decorative fluff: no fake metrics, no placeholder badges, no nested card bloat.
3. Immediate actionability: Welcome landing screen lets users create a new Android project, open an existing Gradle project, or launch straight into the editor in one click.
4. Honest environment telemetry: real ADB, SDK, JDK, Build Tools, AVD, and scrcpy status surfaced clearly.
5. Legible hierarchy: Manrope for studio UI chrome and headings; JetBrains Mono for code, logs, terminal, paths, and keycaps.
