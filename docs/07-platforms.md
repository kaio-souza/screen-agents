# Platforms

| Feature | Windows | macOS | Linux X11 | Linux Wayland |
|---|---|---|---|---|
| Transparency | ✅ | ✅ | ✅ (needs a compositor) | via XWayland ✅ |
| Always-on-top | ✅ | ✅ | ✅ | via XWayland ✅* |
| Positioning windows | ✅ | ✅ | ✅ | ❌ natively → XWayland |
| Hidden from the taskbar | ✅ | ✅ (no Dock icon: `LSUIElement`, see below) | ✅ (`_NET_WM_STATE_SKIP_TASKBAR`) | via XWayland |
| Drag via global pointer | ✅ `GetCursorPos` | ✅ `CGEventGetLocation` | ✅ X11 `QueryPointer` | ✅ (XWayland) |
| Tray icon | ✅ | ✅ menu bar | ✅ StatusNotifierItem | ✅ (GNOME: AppIndicator extension) |
| Installer | per-user setup `.exe` | `.dmg` with `.app` | `.deb` | `.deb` |
| Open at login | `Run` registry key | LaunchAgent | `~/.config/autostart` | `~/.config/autostart` |

\* On GNOME/Mutter, always-on-top XWayland windows work; on some compositors a
focus change may briefly bring another window on top — the app re-applies the
level every 5 s.

CI builds and tests on Linux and Windows on every push (macOS on manual runs and in releases); day-to-day use has been verified on
Linux (GNOME Wayland). macOS and Windows reports are welcome.

## Linux

- At startup, if `WAYLAND_DISPLAY` is set and `SCREEN_AGENTS_WAYLAND` is not
  `1`, the app removes `WAYLAND_DISPLAY` from its own environment so winit uses
  X11/XWayland. (Without it, windows cannot be positioned on Wayland.)
- Needs `libGL`/`libEGL`, `libX11`, `libxkbcommon` (present on any desktop).
- Without a compositor (old bare X11) the background is black.
- Screenshots: a full-screen capture is black on XWayland, but each window can be
  captured with `ffmpeg -f x11grab -window_id <id> -i :0` (that is how the GIFs
  in `docs/img/` were made).

## macOS

- The release `.dmg` holds a `.app` with `LSUIElement = true` (no Dock icon;
  `packaging/macos/Info.plist`). It is not signed or notarized yet.
- Showing above full-screen apps needs `NSWindowCollectionBehavior.canJoinAllSpaces`,
  which egui does not expose — a documented limitation (roadmap).
- GUI apps do not inherit the terminal `PATH`; if `claude` is not found, set
  `SCREEN_AGENTS_CLAUDE`.

## Windows

- Release builds use `windows_subsystem = "windows"` so no console opens.
- Windows 11 draws a border, rounded corners and a shadow on undecorated
  windows; `win_chrome.rs` turns them off for pet windows through DWM.
- The setup (Inno Setup, `packaging/windows/installer.iss`) installs per user in
  `%LOCALAPPDATA%\Programs\screen-agents` and removes the hooks on uninstall.
  Unsigned: SmartScreen warns on first run.
- The hooks (`screen-agents.exe hook`) work the same and are installed in
  `%USERPROFILE%\.claude\settings.json`; autostart uses the `Run` registry key.
- tmux does not exist → messages only for native agents (or WSL + tmux, out of scope).

## Multiple monitors

v1 uses the monitor the root window is on. Pets stay within it.
(Roadmap: one virtual area across every monitor.)

## Build

```bash
cargo build --release
# Linux/macOS: target/release/screen-agents ; Windows: target\release\screen-agents.exe
```

Each GitHub Release (`.github/workflows/release.yml`) has, for Linux x86_64,
macOS (one universal binary for Apple Silicon and Intel) and Windows x86_64, a plain archive plus an
installer (`.deb`, `.dmg`, setup `.exe`). If one platform's build fails (e.g. no
macOS runner available), the release is still published with the others.
