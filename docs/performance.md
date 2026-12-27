# Binary Size and Performance

This page separates measured facts from performance targets. Do not publish startup, memory or build-speed claims without recording the machine, OS, build and measurement method.

## Measured Windows release executable

The release Windows executable built from the workspace (`target/release/droidforge.exe`, `v0.1.0`) has these measured properties:

| Property | Measurement |
|---|---:|
| File size | 22,437,888 bytes |
| Binary size | 21.40 MiB (22.44 MB) |
| Format | PE32+ |
| Architecture | x86-64 |
| Windows subsystem | GUI (Windows) |
| Authenticode signature | Unsigned (portable `.exe`) |
| SHA-256 | `d23d9a8198e38ad02014756a453c57be5fe04ce686505f2fe63a1ff80393fd0d` |

This is a portable standalone executable containing bundled `Manrope` and `JetBrains Mono` TrueType fonts, bundled SQLite (`rusqlite`), and GPU-accelerated `gpui` 0.3.0.

## Measured runtime benchmarks

Measured on **Intel(R) Core(TM) i5-10210U CPU @ 1.60GHz · 19.8 GB RAM · Microsoft Windows 11 Home Build 26300 (x64)**:

| Metric | Result | Method / Sample Breakdown |
|---|---:|---|
| Time to first visible window (median) | **671.5 ms** | `scripts/measure-startup.ps1` (1 warm-up + 5 runs) |
| Time to first visible window (mean) | **676.7 ms** | Samples: `719.0`, `671.5`, `660.0`, `660.6`, `672.2` ms |
| Idle Working Set (Welcome Window) | **62.25 MiB** | `Process.WorkingSet64` ~1.2 s after launch |
| Idle Private Memory (Welcome Window) | **31.07 MiB** | `Process.PrivateMemorySize64` ~1.2 s after launch |
| Idle Working Set (IDE `--ide`) | **62.30 MiB** | `Process.WorkingSet64` ~1.2 s after launch |
| Idle Private Memory (IDE `--ide`) | **31.07 MiB** | `Process.PrivateMemorySize64` ~1.2 s after launch |

## Startup measurement

The repository includes `scripts/measure-startup.ps1` for Windows. It measures **time to first visible top-level DroidForge window** by launching the executable and waiting for a window owned by that process whose title starts with `DroidForge`. This is a UI-startup proxy, not a measurement of when background Gradle daemons or ADB device scans finish.

Run it on the target Windows machine:

```powershell
powershell -ExecutionPolicy Bypass -File .\scripts\measure-startup.ps1 -ExecutablePath .\droidforge.exe -Runs 5
```

The script performs a warm-up run and then reports individual samples and the median. Record at least:

- CPU model and RAM.
- Windows version/build.
- Executable SHA-256 and file size.
- Whether the run is the first launch after reboot or a warm launch.
- Number of measured runs and the median time.

## Other performance measurements to collect

For a meaningful comparison, use the same project, SDK, JDK, Gradle version, device and machine for each run.

| Workflow | Measurement | Suggested method |
|---|---|---|
| Application launch | Time to visible window | Run the startup script on Windows; use an equivalent native measurement on Linux/macOS. |
| Project open | Time until project tree and metadata are ready | Use fixed small and large Android projects; measure from Open Project to ready state. |
| ADB discovery | Refresh duration | Record `adb devices -l` baseline and app refresh duration with the same connected devices. |
| Gradle build | Clean and incremental build duration | Run identical tasks with the same caches and toolchain; report clean and warm builds separately. |
| Logcat | Sustained memory and event handling | Stream for a fixed interval and record event throughput and buffer size. |
| Terminal | Spawn latency and output responsiveness | Start the same shell and run a fixed harmless command. |
| scrcpy | Window startup and stream stability | Use the same device, cable, resolution and scrcpy version. |

Do not compare one warm Gradle build with another machine's clean build. Do not publish a single run as a representative performance result.