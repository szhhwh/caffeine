# Caffeine

[简体中文](README.md)

Caffeine keeps a Windows 10 or 11 x64 computer awake. A small Win32 background process owns the tray icon and power requests. The GPUI control center runs in a separate process while its window is open.

## Getting started

Use the Start menu or desktop shortcut after installation. The portable executable starts in the tray. Run it again, choose **Open control center** from the tray menu, or launch `Caffeine.exe --ui` to open the window. Both editions share the current user’s settings and background instance.

| Action | Result |
| --- | --- |
| Use the **Keep awake** switch or left-click the tray icon | Start, pause or resume the manual session |
| Choose **Duration** or **Display** | Configure a manual session. The switch stays off when idle |
| Open **···** in the title bar | Access presets, linked apps, sessions, automation, power and preferences, or quit |
| Middle-click the tray icon | Add 15 minutes to the running manual timer |
| Right-click the tray icon | Open the control center, start a timer or pinned preset, or change settings |
| Close the window | Release the UI process and keep background sessions running |
| Choose **Quit** in the tray menu | Pause the manual session, end independent sessions and restore power settings |

The home screen shows the estimated end time below the switch. An extra row appears when other sessions, power restrictions or lid settings need attention. Press `Esc` to close a menu or go back one level. Use the arrow keys, `Tab` or `Shift+Tab` to move through menu items and `Enter` to select.

Under **Preferences**, choose System, 简体中文 or English and select a light, dark or system theme. Built-in preset names follow the language. Names you enter stay as written. Select **Reduce motion** to disable switch, menu and page transitions. Caffeine also respects the Windows setting for disabled animations. Start at sign-in is opt-in on fresh installs.

## Choosing a session

- **Manual** sessions suit reading and meetings. Choose a quick duration or use **Custom** to enter minutes or a local 24-hour end time. A time that has passed refers to tomorrow. Pausing a countdown preserves the remaining time. A fixed end time still expires while paused. Confirming a new duration restarts a running timer or clears a paused timer and leaves the switch off. Timers and pinned presets in the tray menu start or replace the manual session directly.
- **Link an app** suits one-off downloads, builds or renders. Search by name or PID, select a process, choose its duration and power options, then select **Start linked session**. New links default to unlimited time, allow the display to sleep and leave lid behavior to Windows. A link ends on process exit or timer expiry, whichever happens first. Another instance with the same name cannot take over.
- **Presets** combine a duration, display behavior and lid behavior. Select the name to edit a preset or the play button to run it. The control center asks before replacing an existing manual session. Pin favorites to the tray menu. Reordering takes effect when you save. Change any rules using a preset before deleting it.
- **Automation** can respond to external power, multiple displays, a process name or a local time range. Add a power requirement if needed. A name-based rule ends when the last matching process exits. Overnight schedules use the start day for weekday checks. Enabled rules are evaluated on save and at background startup.

Sessions combine their power requests. The display stays on while any session requests it. **Sessions** shows the source, remaining time and combined effect. The home switch controls only the manual session. Ending one session leaves the others running. Confirming **End all** also clears the manual session. If the list changes during confirmation, review it again. After a manual stop or timer expiry, a rule waits for its next trigger.

## Power and recovery

Low battery protection defaults to 20%. Enter 0 to disable it. Closed-lid sessions require external power by default. The control center asks before a change to protection settings interrupts any sessions. Resume manual work after reconnecting power. Rules are evaluated again as conditions change. Recreate any app links that ended.

**Allow ventilation and end closed-lid sessions before putting the laptop in a bag.** Caffeine backs up the active power plan’s lid settings before changing them. The last closed-lid session restores them on exit. After an unexpected shutdown, Caffeine retries recovery at startup. Manual recovery is available under **Power & lid**. Hardware and system policies may override wake requests.

Settings live in `%APPDATA%\Caffeine\settings.json`. The first run imports an older `state.txt` if the JSON file is absent. Keep `lid-settings-backup.txt` until recovery finishes. Quit from the tray before upgrading or uninstalling. Uninstall preserves the settings and recovery files. Process matching runs locally and one-off links end when the background process exits.

## Building and testing

Use Rust MSVC, Visual Studio C++ Build Tools and the Windows SDK. The repository pins Rust in `mise.toml`. Inno Setup 6.5 or newer builds the installer.

```powershell
cargo fmt -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo test --release --locked -- --nocapture
cargo build --release --locked
iscc installer.iss
```

The executable is `target\release\caffeine.exe`. Installers go to `installer_output`. Run `pwsh -File assets/draw-icons.ps1` after changing `assets/mark.svg` to regenerate both tray icons.

Only the visible **Sessions** page requests per-second timer updates. The home screen receives updates when the remaining minute changes. Starting or ending sessions and changing settings still trigger immediate updates. The background timer stays off when there is no work, recovery or polling to do.

Debug tests use GPUI virtual windows to check layouts in both languages, click targets, menu navigation and intermediate animation frames. Release tests cover rendering, process lifecycles and full-capacity messages. Check actual GPU rendering, monitor scaling, IME input, physical lid behavior and installer workflows on the target machine before release.
