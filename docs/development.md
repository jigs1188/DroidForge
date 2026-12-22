# Development Guide

This guide is for contributors working on the DroidForge Rust/GPUI workspace.

## Get the source

```bash
git clone https://github.com/jigs1188/DroidForge.git
cd DroidForge
```

Use the stable toolchain declared by `rust-toolchain.toml` with rustfmt and Clippy installed.

## Daily development loop

Before committing a change:

```bash
cargo fmt --all
cargo check --workspace
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```

For a focused crate, use:

```bash
cargo test -p droidforge-ai
cargo check -p droidforge-app
```

Launch the desktop app with:

```bash
cargo run -p droidforge-app
```

## Workspace boundaries

- Keep GPUI view code in `droidforge-app`.
- Keep shared domain types in `droidforge-domain`.
- Keep orchestration and application services in `droidforge-core`.
- Keep OS process execution in `droidforge-process`.
- Keep ADB behavior in `droidforge-adb` and device coordination in `droidforge-devices`.
- Keep project inspection separate from Gradle build execution.
- Keep persistence and secret storage behind `droidforge-persistence`.
- Keep HTTP/provider-specific AI logic in `droidforge-ai`.

Avoid adding low-level dependencies to the UI crate when an application-core command/event can expose the needed behavior.

## GPUI dependency pinning

The workspace pins both `gpui` and `gpui_platform` to exactly 0.3.0. Keep them aligned. Before changing GPUI, review upstream release notes and validate the complete application, not only a small sample.

Use APIs actually exposed by the pinned GPUI version. Do not assume examples from older GPUI releases are compatible.

## External tools and tests

Unit tests should use injected mock implementations where appropriate so they do not require an attached phone, running Ollama server or installed Android project.

Mock mode must be explicit in the running application. Never use synthetic devices or mocked process output as evidence that a physical-device workflow works.

For hardware acceptance, follow [Manual Testing](manual-testing.md).

## Security rules

- Never interpolate user-controlled input into `sh -c`, `cmd /C` or similar shell command strings.
- Build process commands from an explicit program path and argument vector.
- Never persist API keys in SQLite or source files.
- Store credential references in application persistence and secret values in the OS credential store.
- Redact secrets and authorization material from logs and errors.
- Require explicit consent before sending local source code, build output or Logcat to a remote AI provider.
- Keep streamed output and Logcat buffers bounded.
- Ensure cancellation and application shutdown clean up child processes.

## Pull request expectations

A useful pull request should include:

1. A concise problem statement.
2. The implementation approach.
3. Tests added or updated.
4. Commands executed and their actual results.
5. Platform limitations or manual test steps.
6. Screenshots for visible UI changes.

Do not report a command as passing unless it was executed successfully. Separate unit-test coverage from real Android hardware verification.