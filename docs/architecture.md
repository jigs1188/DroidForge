# Architecture

DroidForge is a Rust workspace with 15 crates. The desktop UI is built with GPUI 0.3.0 and communicates with application services through typed commands and events.

## Workspace map

| Crate | Responsibility |
|---|---|
| `droidforge-app` | GPUI application shell, views, editor, dialogs, UI state and input handling. |
| `droidforge-core` | `AppCore` orchestration, command dispatch, service coordination and event production. |
| `droidforge-domain` | Shared domain types, settings, commands and events. |
| `droidforge-adb` | ADB client abstraction, CLI integration, executable discovery and output parsing; includes an explicit mock client for development/tests. |
| `droidforge-devices` | Device discovery, property enrichment and device lifecycle coordination. |
| `droidforge-projects` | Android Gradle project inspection and project registry/persistence integration. |
| `droidforge-build` | Gradle task execution planning, build process lifecycle, Gradle `--stop` daemon control, and artifact discovery. |
| `droidforge-lsp` | Asynchronous JSON-RPC stdio Kotlin Language Server (`kotlin-lsp`) client, framing, and document sync. |
| `droidforge-sdk` | Android SDK, JDK, Gradle, platform-tools and related environment discovery. |
| `droidforge-logcat` | Logcat parsing, severity filtering, crash/ANR detection and bounded buffers. |
| `droidforge-streaming` | `scrcpy` discovery and managed process/session lifecycle. |
| `droidforge-ai` | AI provider request clients, prompt construction, consent enforcement and secret redaction. |
| `droidforge-persistence` | SQLite database, versioned migrations and secret-store abstraction. |
| `droidforge-process` | Asynchronous process runner and PTY terminal management. |
| `droidforge-util` | Shared path, executable discovery, platform and filesystem utilities. |

## Dependency and communication model

```text
GPUI application (droidforge-app)
          |
          v
Application core (droidforge-core)
          |
          +---- domain types (droidforge-domain)
          |
          +---- device services ---- ADB client ---- process runner
          |
          +---- project services --- SQLite persistence
          |
          +---- build services ----- Gradle wrapper process
          |
          +---- SDK discovery
          |
          +---- Logcat services
          |
          +---- scrcpy lifecycle
          |
          +---- AI provider clients
```

The UI submits typed `AppCommand` values and consumes typed `AppEvent` values. Long-running work is coordinated away from the GPUI main thread. The UI should remain responsive while builds, device discovery, streaming and AI requests run.

## Process execution

External tools are invoked as programs with explicit argument lists rather than by interpolating user input into shell command strings. Process operations should support output streaming, cancellation and cleanup.

Relevant external executables include:

- `adb` for Android device and package operations.
- Project Gradle Wrapper (`gradlew` / `gradlew.bat`) for builds, dependency resolution (`:dependencies`), and explicit daemon termination (`--stop`). Never uses shell interpolation, `taskkill`, or `pkill`.
- `scrcpy` for screen mirroring.
- A platform shell for the integrated PTY terminal.

## Mock implementations

Mocks are useful for deterministic unit tests and deliberate development previews. They must be selected explicitly and remain distinguishable from real devices and real process results.

- Mock devices must be visibly identified as mock data.
- Mock results must not be presented as real hardware verification.
- Production initialization must use the real ADB client by default.
- Tests should inject mock clients/runners rather than silently changing production defaults.

## Persistence and secrets

SQLite stores application data and versioned schema migrations. API credentials are handled through the `SecretStore` abstraction backed by the operating system credential store. SQLite should contain references to secrets, not plaintext secret values.

Never log API keys, authorization headers or other credentials. AI requests involving remote providers must pass the application's consent policy before sending local diagnostics or source context.

## UI boundaries

The application UI should depend on stable application-facing types and commands, not directly on low-level ADB, Gradle, SQLite or HTTP implementation details. Keep platform-specific process handling in service crates and avoid blocking the UI thread.

## Versioning

The workspace version is currently 0.1.0, Rust edition 2024, with a declared minimum Rust version of 1.95. GPUI and gpui_platform are pinned together at 0.3.0 because the dependency is pre-1.0.