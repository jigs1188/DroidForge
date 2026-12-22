Introducing DroidForge — an open-source, lightweight alternative to Android Studio, built in Rust.

After feeling the weight of Android Studio's multi-GB install and slow startup, I decided to build something different: a modular, fast, transparent Android development environment that gets out of your way.

🔧 What's inside DroidForge:
• Device & ADB management — install APKs, launch apps, screenshots, push/pull, TCP connect
• Gradle builds — assembleDebug, assembleRelease, bundleRelease, clean, test with cancellation
• Logcat streaming — live threadtime logs, severity filters, crash/ANR detection, export
• Live Studio — scrcpy device mirroring in separate native windows
• Code editor — Kotlin, Java, XML, JSON, TOML, Gradle with undo/redo and dirty tracking
• Integrated PTY terminal — cross-platform interactive shell
• AI Assistant — OpenAI-compatible, Gemini, Anthropic, and local Ollama with secret redaction
• SQLite persistence — stores only secret references, never plaintext keys

🛠 Tech stack: Rust + GPUI 0.3.0 + Tokio + SQLite + portable-pty + reqwest + tracing

📦 Single binary. No 5 GB install. No Android Studio required.

🖥️ Windows launch via Start Menu/Desktop shortcut — runs detached from terminal, so closing your shell won't kill the app.

🔗 Open source on GitHub: https://github.com/your-org/droidforge

If you're tired of Android Studio's heaviness and want a fast, hackable Android dev tool, give DroidForge a try. Contributions welcome!

#Rust #AndroidDevelopment #OpenSource #AndroidStudioAlternative #DeveloperTools #scrcpy #ADB #Gradle #BuildInPublic
