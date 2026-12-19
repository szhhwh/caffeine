# Caffeine

[简体中文](README.md)

Caffeine keeps a Windows 10 or 11 x64 computer awake. A small Win32 background process owns the tray icon and power requests. The GPUI control center runs in a separate process while its window is open.

## Getting started

Use the Start menu or desktop shortcut after installation. The portable executable starts in the tray. Run it again, choose **Open control center** from the tray menu, or launch `Caffeine.exe --ui` to open the window. Both editions share the current user’s settings and background instance.

| Action | Result |
| --- | --- |
| Use the **Keep awake** switch or left-click the tray icon | Start or end unlimited sessions, or pause and resume timed sessions |
| Change the duration or display setting from Home or the tray | Adjust just that option. The switch stays off when idle |
| Choose a scene from **Scenes** or a pinned shortcut | Apply its settings and start immediately. Confirm first if a session is running or paused |
| Open **···** in the title bar | Link an app, Automation, Power & lid, Preferences, Quit Caffeine |
| Middle-click the tray icon | Add 15 minutes to the current timer only |
| Right-click the tray icon | Check time left, pause, resume or end a session, change settings or open the control center |
| Close the window | Release the UI process and keep background sessions running |
| Choose **Quit** in the tray menu | Preserve timed progress, end unlimited and other sessions, then restore power settings |

The home screen shows the estimated end time below the switch. Select a status message to review other sessions, power restrictions or lid settings. Press `Esc` to close a menu or go back one level. Use the arrow keys, `Tab` or `Shift+Tab` to move through menu items and `Enter` to select.

Under **Preferences**, choose System, 简体中文 or English and select a light, dark or system theme. Built-in scene names follow the language. Names you enter stay as written. Select **Reduce motion** to disable switch, menu and page transitions. Caffeine also respects the Windows setting for disabled animations. Start at sign-in is opt-in on fresh installs. Timer notifications apply only to the session controlled from Home and the tray.

## Duration and scenes

**My settings** remembers the duration, display and lid behavior you use with the home switch or a left-click on the tray icon. Home and the tray offer the same durations. Choose **Custom** to enter minutes or a local 24-hour end time. A time that has passed refers to tomorrow.

**Pause** applies to countdowns and fixed end times. A countdown preserves its remaining time, while a fixed end time still expires when paused. Confirming a new duration restarts a running timer or resets a paused timer without resuming it. **Add 15 min** extends this session only. Turning off an unlimited session ends it immediately. Choose **End session** in the tray menu or under **Duration** to clear a timed session.

**Scenes** temporarily apply a duration, display and lid behavior together. For example, if you start **Overnight download** and then choose 30 minutes, the display can still sleep and the scene reads **Custom**. These changes leave the saved scene and your usual settings intact. Pausing a timed session or quitting preserves its progress. An unlimited session ends when you turn it off or quit. Ending the session or letting it expire restores your original settings, even after several scene changes.

Open **Scenes** on Home or in the tray menu and choose **Manage scenes** at the bottom. Select a name to edit or press play to start. Pin favorites to the tray menu. Reordering takes effect when you save. Editing a saved scene leaves a running session unchanged. Update any rules that use a scene before deleting it.

## Linked apps and automation

- **Link an app** suits one-off downloads, builds or renders. Search by name or PID, select a process, choose its duration and power options, then select **Link and start**. New links default to unlimited time, allow the display to sleep and leave lid behavior to Windows. A link ends on process exit or timer expiry, whichever happens first. Another instance with the same name cannot take over.
- **Automation** can respond to external power, multiple displays, a process name or a local time range. Add a power requirement if needed. A name-based rule ends when the last matching process exits. Overnight schedules use the start day for weekday checks. Enabled rules are evaluated on save and at background startup.

Linked apps and automation run independently of the home switch. The display stays on while any session requests it.

**Other sessions keeping awake** appears on Home and in the tray menu only while linked apps or automation are keeping the computer awake. The count includes only those independent sessions. Select the message to open **Sessions** and check each source, the remaining time and the combined effect. Ending one session leaves the others running. Confirming **End all** also clears paused progress. If the list changes during confirmation, review it again. After you stop a session or its timer expires, a rule waits for its next trigger.

## Power and recovery

Low battery protection defaults to 20%. Enter 0 to disable it. Closed-lid sessions require external power by default. The control center asks before a change to protection settings interrupts any sessions. Resume timed sessions from Home after reconnecting power. Restart unlimited sessions manually. Rules are evaluated again as conditions change. Recreate any app links that ended.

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

The executable is `target\release\caffeine.exe`. Installers go to `installer_output`. Application icons are managed in `src/icons`. Run `pwsh -File src/icons/draw-icons.ps1` after changing `src/icons/mark.svg` to regenerate both tray icons.

Only the visible **Sessions** page requests per-second timer updates. The home screen receives updates when the remaining minute changes. Starting or ending sessions and changing settings still trigger immediate updates. The background timer stays off when there is no work, recovery or polling to do.

Debug tests use GPUI virtual windows to check layouts in both languages, click targets, menu navigation and intermediate animation frames. Release tests cover rendering, process lifecycles and full-capacity messages. Check actual GPU rendering, monitor scaling, IME input, physical lid behavior and installer workflows on the target machine before release.
