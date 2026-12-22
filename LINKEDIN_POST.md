# Introducing DroidForge

I'm building **DroidForge**, an open-source Android development environment written in Rust and powered by GPUI.

The idea is to bring everyday Android workflows—projects, builds, devices, logs, terminal and AI assistance—into a focused native desktop workspace.

## What's inside

- **Android devices & ADB** — discover connected devices and run common install, launch and file-transfer workflows.
- **Gradle builds** — inspect Android projects, run Gradle Wrapper tasks, stream build output and locate generated APK/AAB artifacts.
- **SDK discovery** — find Android SDK components, platform-tools, JDK and related tooling.
- **Logcat** — stream and filter logs, with crash/ANR-oriented diagnostics and export support.
- **scrcpy integration** — manage official scrcpy mirroring sessions in a separate native window.
- **Source editor** — multi-tab editing for Kotlin, Java, XML, JSON, TOML and Gradle files.
- **Integrated terminal** — PTY-backed shell sessions.
- **AI assistant** — provider clients for OpenAI-compatible APIs, Gemini, Anthropic and local Ollama, with credential and consent safeguards.
- **Native architecture** — 14 Rust crates, GPUI desktop UI, Tokio services and SQLite persistence.

## Under the hood

Rust · GPUI 0.3.0 · Tokio · SQLite · ADB · Gradle · portable-pty · reqwest

DroidForge is currently at **0.1.0** and is under active development. The project needs continued UI polish, cross-platform validation and real-device testing before it can claim stable-release status. Android SDK/JDK and optional tools such as scrcpy and Ollama are installed separately.

I'm sharing the work in progress and would value feedback from Android developers, Rust engineers and people interested in desktop developer tooling.

**Repository:** https://github.com/jigs1188/DroidForge  
**Issues and ideas:** https://github.com/jigs1188/DroidForge/issues

#Rust #AndroidDevelopment #OpenSource #GPUI #DeveloperTools #ADB #Gradle #BuildInPublic