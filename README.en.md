<div align="center">
  <img src="src/icons/mark.svg" width="112" height="112" alt="Caffeine icon">
</div>

<h1 align="center">Caffeine</h1>

<p align="center">
  <strong>A native keep-awake utility for Windows 10 / 11 x64</strong><br>
  Start a session in one click, or manage display and lid behavior with scenes, linked apps, and automation rules. Caffeine stays in the tray and opens its control center only when you need it.
</p>

<p align="center">
  <a href="https://github.com/szhhwh/caffeine/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/szhhwh/caffeine?style=flat-square&logo=github&label=release"></a>
  <a href="https://github.com/szhhwh/caffeine/actions/workflows/build.yml"><img alt="Build status" src="https://github.com/szhhwh/caffeine/actions/workflows/build.yml/badge.svg?branch=main"></a>
  <img alt="Windows 10 / 11 x64" src="https://img.shields.io/badge/Windows-10%20%7C%2011%20x64-0078D4?style=flat-square&logo=windows11&logoColor=white">
  <img alt="Rust 2024" src="https://img.shields.io/badge/Rust-2024-000000?style=flat-square&logo=rust&logoColor=white">
</p>

<p align="center">
  <a href="https://github.com/szhhwh/caffeine/releases/latest"><strong>Download latest release</strong></a>
  · <a href="#-screenshots">Screenshots</a>
  · <a href="#-key-features">Features</a>
  · <a href="#-quick-start">Quick Start</a>
  · <a href="#-development">Development</a>
  · <a href="README.md">简体中文</a>
</p>

# 🌠 Screenshots

<p align="center">
  <img src=".github/images/readme/home-dark-en.png" width="410" alt="Caffeine home screen in dark mode with the Keep awake switch, duration, display, and scenes">
</p>
<p align="center"><sub><strong>Home and scenes</strong> — control wake sessions from Home or the tray and apply saved setups in one click.</sub></p>

<p align="center">
  <img src=".github/images/readme/scenes-dark-en.png" width="380" alt="Caffeine Manage scenes screen in dark mode">
  <img src=".github/images/readme/automation-dark-en.png" width="380" alt="Caffeine Automation overview in dark mode">
</p>
<p align="center"><sub><strong>Automation and customization</strong> — start scenes from process, display, power, or schedule conditions, with light and dark themes and English or Chinese UI.</sub></p>

# 🌟 Key Features

## 🖱️ Quick Controls and Tray

- ⚡ Use the **Keep awake** switch on Home or left-click the tray icon to start, end, pause, or resume a session.
- ⏱️ Choose **unlimited**, a **countdown**, or a **fixed end time**. Home and the tray offer the same quick durations.
- ☕ Middle-click the tray icon to add **15 minutes** to the current timer.
- 🪟 Closing the control center releases its UI process while background sessions keep running. Quit from the tray when you want to stop everything.

## 🎬 Scenes

- 🎯 Start with **Everyday**, **Reading**, **Presentation**, and **Overnight download**, or create scenes of your own.
- 🧩 A scene bundles duration, display, and lid behavior. Temporary changes never overwrite the saved scene or your usual settings.
- 📌 Pin favorite scenes to the tray menu; reordering takes effect when you save.
- 🛡️ Caffeine asks before switching scenes while a session is active, so an accidental click cannot interrupt your work.

## 🧲 Linked Apps

- 🔍 Pick a process by name or PID, and Caffeine stays awake for as long as that app keeps running.
- 🧯 The session ends on process exit or timer expiry—whichever happens first.
- 🧵 Another instance with the same name cannot take over. Linked apps and the Home switch run independently.
- 🧮 Active sessions combine automatically: as long as any session requests the display, the screen stays on.

## ⏰ Automation

- 🔌 Start a scene when external power connects, multiple displays appear, a process is running, or a local time window begins.
- 🕒 Use daily or weekday schedules, including overnight ranges, with an optional **AC power only** requirement.
- 🎛️ Enable or disable each rule independently. A rule stops when its condition clears or its scene expires, then waits for the next trigger.
- 📋 Home and the tray report **other sessions keeping awake**, so you can review each source, remaining time, and combined effect—and end tasks individually.

## 🔋 Power Protection and Recovery

- 🪫 Low-battery protection triggers at **20%** by default; set it to `0` to disable it.
- 🔒 Closed-lid sessions require external power by default, and Caffeine warns you before a protection change interrupts active tasks.
- 💾 Lid settings are backed up before any change and restored when the last relevant session ends or Caffeine exits. After an unexpected shutdown, recovery is retried at startup.
- ⚠️ Keep laptops ventilated during closed-lid sessions and end them before putting a device in a bag. Hardware, organization policies, or forced system sleep may still override wake requests.

## 🪶 Native Experience and Local Data

- 🦀 A Win32 background process owns the tray, power requests, and timers, while the GPUI control center opens only when needed. Idle background work does not spin up periodic timers without a reason.
- 🌐 Switch between English and 简体中文 instantly, with light, dark, system themes, and a **Reduce motion** option.
- ⌨️ Full keyboard control: arrow keys, `Tab` / `Shift+Tab`, `Enter`, and `Esc` to close menus or go back one level.
- 🔐 Processes are enumerated locally, settings and recovery data stay in `%APPDATA%\Caffeine`, and no account or cloud service is required.

# 🚀 Quick Start

Download the latest build from **[Releases](https://github.com/szhhwh/caffeine/releases/latest)**:

| Edition | File | Best for |
| --- | --- | --- |
| **Installer (recommended)** | `Caffeine_Setup_<version>_x64.exe` | Everyday use with Start menu and optional desktop shortcuts |
| **Portable** | `Caffeine_Portable_<version>_x64.zip` | Unzip and run without installing into a system directory |
| **Single executable** | `Caffeine.exe` | Direct launches, scripts, or custom shortcuts |

> **Requirements:** Windows 10 / 11 x64. All editions share the current user’s settings and a single background instance.

## Up and running in 30 seconds

1. Open the control center and click **Keep awake**, or left-click the tray icon.
2. Pick a **Duration** and **Display** behavior. Timed sessions show their estimated end time under the switch.
3. Want a complete preset? Open **Scenes** and choose Everyday, Reading, Presentation, or Overnight download.
4. Open **···** in the title bar for **Link an app**, **Automation**, **Power & lid**, and **Preferences**.
5. Closing the control center only releases the UI process. To quit completely, choose **Quit Caffeine** from the tray menu.

## Tray shortcuts

| Action | Result |
| --- | --- |
| Left-click | Start or end unlimited sessions, or pause and resume timed sessions |
| Middle-click | Add 15 minutes to the current timer for this session only |
| Right-click | Check time left, pause, resume, or end a session, change settings, or open the control center |
| Close the control center | Keep background sessions running while releasing the UI process |
| Tray menu **Quit** | Preserve timed progress, end unlimited and other sessions, and restore lid settings |

# 🧭 Usage Notes

## ⏱️ Duration, pause, and extra time

- **My settings** remembers the duration, display, and lid behavior you use with the Home switch or a left-click on the tray icon.
- **Custom duration** accepts minutes or a local 24-hour end time. A time that has already passed refers to tomorrow.
- **Pause** applies to countdowns and fixed end times. A countdown preserves its remaining time; a fixed end time still expires while paused.
- Confirming a new duration restarts a running timer or resets a paused timer without resuming it.
- **Add 15 min** extends the current session only. Turning off an unlimited session ends it immediately.

## 🎬 Scenes and my settings

- Scenes temporarily apply a duration, display, and lid behavior together. For example, starting **Overnight download** and then changing it to 30 minutes with display sleep allowed shows **Custom** without altering the saved scene or your usual settings.
- Ending a session or letting it expire restores your usual settings, even after switching through several scenes.
- Under **Scenes → Manage scenes**, you can create, rename, edit, and reorder scenes and pin favorites to the tray.
- Editing a saved scene leaves a running session unchanged. Update any automation rules that use a scene before deleting it.

## 🧲 Linked apps and automation

- **Link an app** defaults to unlimited time, allows display sleep, and leaves lid behavior to Windows. The session ends on process exit or timer expiry—whichever comes first—and another process with the same name cannot take over.
- A process-based **automation** rule runs until the last matching process exits. Overnight schedules use the start day for weekday checks. Enabled rules are evaluated on save and at background startup.
- Linked apps and automation run independently of the Home switch. The **other sessions keeping awake** notice on Home and in the tray counts only those independent sessions.
- Open **Sessions** to inspect each source, remaining time, and combined effect, or end tasks one at a time or all at once after confirming.
- After you stop a session or its timer expires, a rule whose condition stays true waits until that condition becomes true again. If protection settings interrupt tasks, reconnect power before resuming timed sessions; restart unlimited sessions and recreate any ended app links.

## 🔋 Power, lid, and data

- Closed-lid wake requests temporarily change the active power plan. Caffeine backs up the original values first and restores them when the last relevant session ends or the app quits. After an unexpected interruption, recovery is retried at startup, and **Power & lid** also offers a manual restore.
- Quit from the tray before upgrading or uninstalling. The installer waits for the app to exit, and uninstalling preserves user settings and recovery files.
- Process matching stays local, and one-off app links end when the background process exits.

| Location | Purpose |
| --- | --- |
| `%APPDATA%\Caffeine\settings.json` | Appearance, language, usual settings, session progress, scenes, rules, and protection settings |
| `%APPDATA%\Caffeine\state.txt` | Legacy settings, read and migrated only when no JSON file exists |
| `%APPDATA%\Caffeine\lid-settings-backup.txt` | Lid recovery backup; keep it until recovery completes |
| `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` | Writes the `Caffeine` value only after you opt into starting at sign-in |

# 💻 Development

Use the Rust MSVC toolchain, Visual Studio C++ Build Tools, and the Windows SDK. `mise.toml` pins the Rust version. Building the installer requires Inno Setup 6.5 or newer.

```powershell
cargo run --locked -- --ui
cargo fmt -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo test --release --locked -- --nocapture
cargo build --release --locked
iscc installer.iss
```

- The executable is written to `target\release\caffeine.exe`; installers go to `installer_output`.
- Application icons live in `src/icons`. After changing `src/icons/mark.svg`, run `pwsh -File src/icons/draw-icons.ps1` to regenerate them.
- The release workflow checks that the tag matches the EXE version, then packages a standalone EXE, an installer, and a portable ZIP.

## Implementation at a glance

- `src/app.rs`: owns power requests and commands in one place.
- `src/automation.rs`: chooses trigger conditions and polling cadence. When idle with no rules or pending recovery, no periodic timer runs. Process-name rules scan about every 4 seconds, schedules about every 15 seconds, and countdowns and process handles update about once per second.
- `src/ipc.rs`: sends commands and the latest snapshot over inherited pipes. Only a visible Sessions page subscribes to per-second timer updates.
- `src/ui/`: contains the GPUI control center, custom title bar, menus, forms, and shared motion. Debug tests use virtual windows to check layouts in both languages, hit targets, keyboard navigation, and intermediate animation frames.

Release tests cover page rendering, session lifecycles, process exit, message limits, and full-capacity states. Headless tests do not cover real GPU rendering, cross-monitor scaling, IME input, physical lid behavior, or installer workflows. Verify those on target hardware before release.

# 🤝 Feedback

Found a bug or have an idea? Open an issue on **[GitHub Issues](https://github.com/szhhwh/caffeine/issues)**. Including your Windows version, reproduction steps, and expected result makes issues easier to diagnose.

<p align="center"><sub>Caffeine · Windows 10 / 11 x64 · Runs locally · Control center opens on demand</sub></p>
