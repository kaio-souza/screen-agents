# Architecture

## Stack

- **Rust** + **eframe/egui 0.38** (`glow`/OpenGL backend). Why: a single binary,
  and transparent, borderless, always-on-top, taskbar-less windows are already
  supported on Windows/macOS/X11; text and UI (bubbles, panel, chat) come for free.
- **tiny_http**: local HTTP server that receives the hook events.
- **image**: loading/generating the PNG spritesheet.
- **x11rb** (Linux) / Win32 / Quartz: global pointer position while dragging.
- **notify-rust**: desktop notifications. **tray-icon** (ksni backend on Linux,
  no GTK): tray / menu bar icon. **global-hotkey**: the hide/show shortcut.
- **ureq** + rustls (ring): the daily update check.

## Window model: one small window per pet

We evaluated two approaches:

| | Screen-sized overlay | **One window per pet (chosen)** |
|---|---|---|
| Click-through | Needs per-region toggling that behaves differently on each OS/compositor | Trivial: outside the window there is nothing |
| Cost | 1 window | 1 window per pet (up to ~10 is fine) |
| Wayland | Cannot position | Cannot position → we use XWayland |

The pet window has a **fixed size** (80×80 px: 32×32 sprite at 2.5× scale; it
only widens when there are mini-pets). The **bubble is a separate window**
placed above the pet; it is created invisible and only shown once its content
has been drawn. Resizing transparent windows on XWayland showed a black frame
and the WM sometimes ignored the move (G39).

Rendering: every window is drawn on the same thread, so **vsync is off** (with N
windows it would be N waits of ~16 ms per frame) (G40). The app redraws only when
something changes: 30 fps while a pet moves (60 while dragging), otherwise at the
next animation frame boundary (at most every 0.5 s). Pet timers use real time,
so spaced-out frames don't slow animations (G22).

Windows:

- **Root (control panel)**: a normal window listing sessions, settings and
  "New agent". It can be minimized; closing it quits the app.
- **Pet** (one per session; subagent mini-pets are drawn inside the parent's
  window): transparent, borderless, always-on-top, not in the taskbar.
- **Bubble** (one per pet, only while there is something to say).
- **Details** (one, on demand): history, pending permissions, chat.

## Components

```
┌──────────────────────── screen-agents process ─────────────────────────┐
│                                                                        │
│  server.rs (thread)          world.rs (Arc<Mutex<World>>)              │
│  POST /hook  ───────────────► sessions, agent state, log,              │
│  (PermissionRequest waits     pending permissions                      │
│   for a decision on a channel)          │                              │
│                                         ▼                              │
│  transcripts.rs (thread) ──► tokens, Esc (G4)                          │
│  native.rs (threads)        app.rs (UI thread, redraws on change)      │
│  `claude -p` stream-json ──► pets: physics + brain + animation         │
│                              windows: panel, pets, bubbles, details    │
│                                         │                              │
│  messaging.rs ◄─────────────────────────┤ send message                 │
│  alerts / tray / hotkey / updates ◄─────┘                              │
│  (claude --resume / tmux send-keys)                                    │
└────────────────────────────────────────────────────────────────────────┘
          ▲  HTTP 127.0.0.1:47777
          │
   `screen-agents hook <port>`  ◄── stdin JSON ── Claude Code ("type": "command" hooks)
```

### Modules

| File | Responsibility |
|---|---|
| `main.rs` | CLI (`run`, `hook`, `gen-sprites`, `hooks-snippet`, `install-hooks`), forces X11 on Linux, the hook forwarder |
| `config.rs` | Settings (port, permission timeout, scale, floor margin, autostart…) |
| `server.rs` | HTTP, hook parsing, permission long-poll, `/health` |
| `world.rs` | Domain model: `Session`, `AgentState`, subagents, log, permissions |
| `pet.rs` | Physics, body state machine, brain (weighted intents) |
| `sprites.rs` | Loads the spritesheet + `animations.json`; procedural mascot generator; variants; shades |
| `app.rs` | UI loop, windows, drawing, dragging, bubbles, panel, first-run setup |
| `cursor.rs` | Global pointer position (X11, Win32, Quartz) |
| `transcripts.rs` | Background reader of session transcripts: token usage, Esc interrupts (G4) |
| `alerts.rs` | Desktop notifications and synthesized sounds |
| `hotkey.rs` | Global hide/show shortcut |
| `tray.rs` | Tray / menu bar icon and its menu |
| `updates.rs` | Daily check for a newer GitHub release |
| `win_chrome.rs` | Windows 11: strips the DWM border, rounded corners and shadow from pet windows |
| `native.rs` | Native agents (`claude -p --output-format stream-json`) |
| `messaging.rs` | Sending messages: native, tmux |
| `hooks_install.rs` | Generates/merges the hook configuration in `settings.json` |
| `autostart.rs` | Open at login (Linux `.desktop`, macOS LaunchAgent, Windows `Run` key) |
| `discovery.rs` | Finds recent sessions from transcripts at startup |
| `applog.rs` | File log (start/stop, errors, panics) |

## Data flow

1. Claude Code fires a hook → runs `screen-agents hook <port>` with the event
   JSON on stdin. The forwarder `POST`s it to `/hook` (plus an `X-Tmux-Pane`
   header when available) and prints the reply. If nothing is listening it
   exits 0 silently.
2. `server.rs` parses it and applies it to the `World` (creating the session if
   needed, changing `AgentState`, adding a log line), then calls
   `ctx.request_repaint()`.
3. For `PermissionRequest`, the server registers a `PendingPermission` with a
   channel and **holds the HTTP response** until the user decides or it times out.
4. Every frame, the UI syncs pets with sessions, runs `pet.tick(dt)`, draws each
   window and moves it with its viewport position.

## Concurrency

- One shared `Mutex<World>`; short critical sections (no I/O inside the lock:
  `transcripts.rs` copies what it needs, reads files unlocked, then applies).
- Every HTTP request is handled on its own thread (the permission long-poll must
  not block other hooks).
- The UI never waits on the network.

## Coordinates

All positions are egui **logical points**, relative to the primary monitor. The
floor is `monitor_height - floor_margin` (48 px by default, so pets stay above
the taskbar/dock).

## Logs

`<cache>/screen-agents/screen-agents.log` (Linux `~/.cache/screen-agents/`,
macOS `~/Library/Caches/screen-agents/`, Windows `%LOCALAPPDATA%\screen-agents\`)
records start/stop, server errors, setup problems and panics with a backtrace.
It never records prompts or commands (G29). A missing "stop" line after a
"start" means the process was killed.
