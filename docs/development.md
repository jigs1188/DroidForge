# Development Guide

## Running Without an Android Device

Unit and integration tests use `MockProcessRunner` and `MockAdbClient` so no attached device or Android SDK is required:

```bash
cargo test --workspace
```

Inside the running desktop app, open **Devices** and click **Enable Mock ADB (Dev)** to preview online and unauthorized device states. Mock devices are explicitly badged `[MOCK]` and never written to SQLite device history.

## GPUI Dependency Pinning

Upstream GPUI moved to `https://github.com/zed-industries/gpui` and published `0.3.0` on crates.io in December 2026. Because GPUI is pre-1.0:
- Keep `gpui` and `gpui_platform` pinned to the exact same version (`=0.3.0`) in the root `Cargo.toml`.
- Entry point uses `gpui_platform::application().run(...)` instead of the pre-0.3 `Application::new()`.
- Check GPUI `RELEASE_NOTES.md` before bumping versions.

## Security Rules

- Never pass user-controlled strings into a shell (`sh -c` / `cmd /C`). Always construct `ProcessSpec`.
- Never persist API keys or credentials in SQLite; store only a `secret_ref` and use a `SecretStore` backed by the OS credential vault.
- Always bound in-memory buffers for streaming output and Logcat.
