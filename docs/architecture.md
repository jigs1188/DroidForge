# DroidForge Architecture

## Workspace Modules (14 Crates)

1. `droidforge-app` — GPUI 0.3.0 desktop UI shell and views. Depends **only** on `droidforge-core`, `droidforge-domain`, and `droidforge-util`.
2. `droidforge-core` — Background Tokio actor (`AppCore`) and `CoreHandle` exposing typed `AppCommand` and `AppEvent` channels.
3. `droidforge-domain` — Shared domain models (`Device`, `Project`, `BuildRecord`, `SdkStatus`, `LogEntry`, `AiProviderConfig`, `AppSettings`, `AppCommand`, `AppEvent`).
4. `droidforge-devices` — `DeviceManager` orchestrating `AdbClient` discovery, `getprop` enrichment, and real-device history persistence.
5. `droidforge-adb` — `AdbClient` trait, executable discovery, `adb version` and `adb devices -l` parsers, `CliAdbClient`, and `MockAdbClient`. Ready for a future native Rust ADB backend.
6. `droidforge-build` — Milestone 2 boundary: `BuildEngine` trait and deterministic Gradle Wrapper `ProcessSpec` planner.
7. `droidforge-sdk` — Read-only Android SDK root and component discovery.
8. `droidforge-logcat` — Milestone 4 boundary: `BoundedLogBuffer` ring buffer and `LogFilter`.
9. `droidforge-streaming` — Milestone 3 boundary: `scrcpy` executable discovery and `ScreenStreamer` trait.
10. `droidforge-projects` — Android project inspector (`gradlew`, Kotlin/Java, `applicationId`) and SQLite-backed `ProjectManager`.
11. `droidforge-ai` — Milestone 5 boundary: permission-gated `AiAssistantClient` trait and `ToolPermission` scopes.
12. `droidforge-persistence` — SQLite `Database` with versioned migrations and `SecretStore` trait (secrets never stored in SQLite columns).
13. `droidforge-process` — Async `ProcessRunner` trait, `TokioProcessRunner` (no shell interpolation, streaming, timeout, cancellation, `kill_on_drop`), and `MockProcessRunner`.
14. `droidforge-util` — Cross-platform OS directories (`directories`), `PATH` lookup, executable checks, SDK path candidates, UTF-8-safe truncation.

## Threading & Data Flow

```text
[GPUI Main Thread]
   DroidForgeApp
     |-- try_send(AppCommand) --> [Tokio Core Thread: AppCore]
     |<-- try_recv(AppEvent) ----    |-- DeviceManager -> AdbClient -> ProcessRunner
                                     |-- ProjectManager -> Database (SQLite)
                                     |-- SdkManager
                                     |-- discover_scrcpy_executable
```

- **Never block the UI thread:** `DroidForgeApp` uses `try_send` and a 75ms `cx.spawn` timer calling `try_recv`.
- **No silent mock fabrication:** `MockAdbClient` is opt-in and every mock device sets `is_mock: true`, displays a `[MOCK]` badge in the UI, and is skipped during `record_device` history persistence.
- **No shell command strings:** `ProcessSpec` accepts an explicit `PathBuf` program and `Vec<String>` args.
