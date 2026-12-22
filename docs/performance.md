# Binary Size and Performance

This page separates measured facts from performance targets. Do not publish startup, memory or build-speed claims without recording the machine, OS, build and measurement method.

## Supplied Windows executable

The Windows executable provided for the repository audit has these static properties:

| Property | Measurement |
|---|---:|
| File size | 19,590,144 bytes |
| Binary size | 18.68 MiB (19.59 MB) |
| Format | PE32+ |
| Architecture | x86-64 |
| Windows subsystem | Console (CUI) |
| Authenticode signature | No certificate table detected |
| SHA-256 | c8077e78a4eb7ac3f838d30de90ad1e0a6f43fc344a6b568b37c785c207a8860 |

This is a portable executable, not an installer. It was inspected without executing it. Static inspection does not establish that it is malware-free, that it works on all Windows versions, or that runtime dependencies are present.

## Startup measurement

The repository includes `scripts/measure-startup.ps1` for Windows. It measures **time to first visible top-level DroidForge window** by launching the executable and waiting for a window owned by that process whose title is `DroidForge`. This is a UI-startup proxy, not a measurement of when project indexing, ADB discovery or all background services are ready.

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

No startup-time figure is published yet because this audit environment cannot run Windows GUI executables. Do not infer startup speed from Rust, file size or static metadata.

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