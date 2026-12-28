# Binary Size and Performance

This page separates measured facts from performance targets. Do not publish startup, memory or build-speed claims without recording the machine, OS, build and measurement method.

## Measured Windows release executable

The release Windows executable built from the workspace (`target/release/droidforge.exe`, `v0.1.0`) has these measured properties:

| Property | Measurement |
|---|---:|
| File size | 23,718,400 bytes |
| Binary size | 22.62 MiB (23.72 MB) |
| Format | PE32+ |
| Architecture | x86-64 |
| Windows subsystem | GUI (Windows) |
| Authenticode signature | Unsigned (portable `.exe`) |
| SHA-256 | `2b7d3e74d7842ad4df591e1560e436c249f94db5066c0e4b93eeb1d2a86c82cf` |

This is a portable standalone executable containing bundled `Manrope` and `JetBrains Mono` TrueType fonts, bundled SQLite (`rusqlite`), and GPU-accelerated `gpui` 0.3.0.

## Measured runtime benchmarks

Measured on **Intel(R) Core(TM) i5-10210U CPU @ 1.60GHz · 19.8 GB RAM · Microsoft Windows 11 Home Build 26300 (x64)**:

| Metric | Result | Method / Sample Breakdown |
|---|---:|---|
| Time to first visible window (median) | **699.8 ms** | `scripts/measure-startup.ps1` (1 warm-up + 5 runs) |
| Time to first visible window (mean) | **689.9 ms** | Samples: `589.1`, `736.7`, `732.7`, `699.8`, `691.1` ms |
| Idle Working Set (Welcome) | **62.54 MiB** | `Process.WorkingSet64` ~1.2 s after launch |
| Idle Private Memory (Welcome) | **31.25 MiB** | `Process.PrivateMemorySize64` ~1.2 s after launch |
| Idle Working Set (IDE `--ide`) | **61.71 MiB** | `Process.WorkingSet64` ~1.2 s after launch |
| Idle Private Memory (IDE `--ide`) | **30.66 MiB** | `Process.PrivateMemorySize64` ~1.2 s after launch |

## Direct local footprint comparison (same Windows machine)

| Software / Binary | Measured Path | File / Directory Size | Relative Footprint |
|---|---|---:|---|
| **DroidForge (`droidforge.exe`)** | `target\release\droidforge.exe` | **22.62 MiB** (`23,718,400 bytes`) | **1× baseline** |
| **Android Studio (`251.26094.121.0-AI`)** | `D:\Program Files (x86)\Android` | **3,136.64 MiB / 3.06 GiB** (`3,289,010,007 bytes`, `2,819` files) | DroidForge is **138.7× smaller** |
| **Android `platform-tools` folder** | `%LOCALAPPDATA%\Android\Sdk\platform-tools` | **17.05 MiB** (`17,876,259 bytes`) | Only **5.57 MiB** smaller than DroidForge |
| **Standalone `adb.exe` (`1.0.41 / 37.0.3`)** | `%LOCALAPPDATA%\Android\Sdk\platform-tools\adb.exe` | **8.26 MiB** (`8,659,608 bytes`) | DroidForge is **2.74× `adb.exe`** (daemon idle: `14.66 MiB` WS / `3.74 MiB` Private) |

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