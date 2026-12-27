# DroidForge Design System (`DESIGN.md`)

## 1. Visual Direction & Art Direction
- **Chosen Direction**: **Obsidian Forge (Android Studio Islands)** — a quiet, precision-engineered desktop IDE inspired by JetBrains New UI / Android Studio Ladybug+ Islands, built around distinct docked tool-window surfaces separated by crisp 1px hairlines rather than floating SaaS cards or neon gradients.
- **Rejected Alternatives**:
  1. *Generic Dark Navy + Purple/Cyan Glassmorphism*: rejected as generic AI-template slop; wrong contrast and low code readability.
  2. *Flat Monolithic Darcula Grey*: rejected because uniform `#2B2D30` loses spatial separation between tool rails, editor canvas, and bottom console.
- **Anti-Patterns Banned**:
  - No emojis as UI icons (crisp geometric monograms, file-type chips, and drawn symbols only)
  - No decorative eyebrow kickers above headings or numbered `01 / 02 / 03` badges
  - No nested card-inside-card stacks or rainbow gradient accents
  - No Inter, Roboto, or Arial defaults

## 2. Typography Pairing (Bundled & Embedded)
Registered at startup via `cx.text_system().add_fonts(...)` from `crates/droidforge-app/assets/fonts/`:
- **UI & Display Family**: `Manrope` (weights 400 Regular, 500 Medium, 600 SemiBold, 700 Bold)
  - Used for: Welcome landing headlines, navigation rails, toolbars, project list, New Project wizard, settings, and dialog copy.
  - Scale: `26px` Welcome hero title (`Bold`, tight tracking), `18px` view title (`SemiBold`), `14px` section header (`SemiBold`), `12px–13px` primary UI controls, `11px` dense IDE metadata/status bar.
- **Code & Technical Family**: `JetBrains Mono` (weights 400 Regular, 500 Medium, 600 SemiBold)
  - Used for: Code editor, line numbers, file paths, breadcrumbs, terminal PTY, Logcat stream, Gradle build output, keycap shortcut pills (`Ctrl+K`, `Shift+F10`), and file/API badges.

## 3. Color Tokens (HEX & OKLCH)

### Dark Theme — Obsidian Forge (Default)
| Token | HEX | OKLCH (approx) | Role |
|---|---|---|---|
| `bg_app` | `#16171A` | `oklch(0.205 0.007 265)` | Outer IDE canvas & island gaps |
| `bg_editor` | `#191B1F` | `oklch(0.220 0.008 265)` | Primary code editor & Welcome canvas |
| `bg_sidebar` | `#1E2024` | `oklch(0.242 0.008 265)` | Tool window islands (Explorer, Rail, Right Dock) |
| `bg_panel` | `#212429` | `oklch(0.258 0.009 265)` | Secondary panels, bottom console, forms |
| `bg_card` | `#262930` | `oklch(0.280 0.011 265)` | Elevated list items, tabs, toolbar strip |
| `bg_floating` | `#2E323B` | `oklch(0.318 0.014 265)` | Inputs, pills, keycaps, hoverable chips |
| `bg_hover` | `#343944` | `oklch(0.345 0.016 265)` | Row & button hover state |
| `bg_active` | `#22324B` | `oklch(0.315 0.055 255)` | Active selection & focused nav item |
| `bg_toolbar` | `#1C1E22` | `oklch(0.232 0.008 265)` | Top main IDE toolbar |
| `bg_statusbar` | `#1A1C20` | `oklch(0.224 0.008 265)` | Bottom status bar |
| `border` | `#323640` | `oklch(0.335 0.015 265)` | Primary 1px hairline dividers |
| `border_subtle` | `#282B33` | `oklch(0.288 0.010 265)` | Subtle row dividers |
| `text_primary` | `#EBEEF5` | `oklch(0.945 0.008 265)` | Primary headings, active code, labels |
| `text_secondary` | `#A4ACB9` | `oklch(0.742 0.018 265)` | Supporting labels, inactive tabs |
| `text_muted` | `#727A88` | `oklch(0.578 0.020 265)` | Line numbers, paths, subtle hints |
| `accent` | `#548AF7` | `oklch(0.642 0.165 260)` | Studio Cobalt (focus rings, active tab bar, primary CTA) |
| `android` / `success` | `#3DDC84` | `oklch(0.802 0.175 152)` | Android Emerald (Run button, device online, build pass) |
| `warning` | `#E5B567` | `oklch(0.795 0.115 78)` | Gradle & XML amber |
| `danger` | `#F47067` | `oklch(0.678 0.178 24)` | Errors, crashes, destructive actions |
| `purple` | `#B88CFF` | `oklch(0.725 0.165 295)` | Kotlin & AI Assistant accent |
| `cyan` | `#56C2D6` | `oklch(0.758 0.105 205)` | Live Studio / TOML / diagnostics info |

### Light Theme — Studio Daylight
| Token | HEX | Role |
|---|---|---|
| `bg_app` | `#ECEEF2` | Outer IDE canvas |
| `bg_editor` | `#FFFFFF` | Primary code editor & Welcome canvas |
| `bg_sidebar` | `#F6F7FA` | Tool window islands |
| `bg_panel` | `#F3F5F8` | Secondary panels |
| `bg_card` | `#FFFFFF` | Elevated cards & active tabs |
| `bg_floating` | `#E7EAF0` | Controls, keycaps, pills |
| `bg_hover` | `#E2E6EE` | Hover state |
| `bg_active` | `#DCE6FA` | Active selection |
| `bg_toolbar` | `#F2F4F7` | Main toolbar |
| `bg_statusbar` | `#E9ECF2` | Status bar |
| `border` | `#D5DAE3` | Primary hairlines |
| `border_subtle` | `#E4E8EF` | Row dividers |
| `text_primary` | `#181A1F` | Primary text |
| `text_secondary` | `#4C5361` | Secondary text |
| `text_muted` | `#747C8C` | Muted text |
| `accent` | `#2C6BED` | Studio Cobalt |
| `android` / `success` | `#1A9E58` | Android Emerald |
| `warning` | `#A86400` | Amber |
| `danger` | `#CC3333` | Error red |
| `purple` | `#7240D8` | Kotlin / AI purple |
| `cyan` | `#0B7C91` | Info cyan |

## 4. Layout Architecture
1. **Welcome / Landing Screen (Android Studio Welcome Window)**:
   - Left Studio Navigation Rail (`232px`): DroidForge Android Forge mark, version badge, `Projects`, `New Project`, `SDK & Toolchain`, `AI Studio`, `Appearance & Fonts`.
   - Main Welcome Surface:
     - Top bar: Search Projects input (`Ctrl+F` / click-to-type), `+ New Project` primary CTA, `Open...` folder picker, `Open Editor`.
     - **New Project Studio Wizard** (expandable inline flow on Welcome / Projects): Template cards (*Empty Activity*, *Bottom Navigation Views*, *Basic Views*, *No Activity*), Name, Package Name (`com.example.*`), Save Location with Browse, Kotlin/Java toggle, Min SDK API pills (`24`–`35`), Create button wired to `AppCommand::CreateProject`.
     - **Recent Projects List**: Colored 2-letter monogram avatars (`WA`, `DF`, etc.), project name, package ID, path, SDK/Kotlin pills, 1-click **Open in Editor**.
     - **Environment Readiness Strip**: Live ADB, Android SDK, JDK, Build Tools, Emulator/AVDs, scrcpy, SQLite status with 1-click `Setup Check`.
2. **IDE Workspace Shell (JetBrains New UI)**:
   - Top Menu & Main Toolbar (`40px`): Welcome/Home button, Project Pill, Build Target Pill, Target Device Pill, Android Emerald `▶ Run` button, `Build`, `Mirror`, `Search Everywhere (Ctrl+K)`, `Settings`, `Theme Toggle`.
   - Left Tool-Window Icon Rail (`42px`): Quick-switch badges for `Project`, `Code`, `Devices`, `Build`, `Logcat`, `Mirror`, `SDK`, `AI`, `Welcome`, `Settings`.
   - Collapsible Project Explorer (`240px`): Grouped Android view (`manifests`, `kotlin/java`, `res`, `Gradle Scripts`).
   - Center Full-Bleed Workspace / Code Editor with breadcrumb bar, syntax highlighting, line numbers, active-line highlight, and tab close buttons.
   - Right Tool-Window Drawer (`Gradle`, `Device`, `AI`) + Bottom Tool-Window Dock (`Build`, `Logcat`, `Terminal`, `Problems`, `Event Log`).
   - Bottom Status Bar (`24px`): Live core status, active cursor/language, ADB status, device count, version.
