# Gap review

A review of documents 01–07 done before implementation, extended with what came
up in testing and real use. Every gap has a decision: **[resolved]** items are in
the design and the code, **[roadmap]** items are for later and **[limitation]**
items are known constraints.

## Event flow

| # | Gap | Decision |
|---|---|---|
| G1 | Several pending permissions at once (agent + parallel subagents) — the design assumed one | **[resolved]** A per-session queue; the bubble shows the first one and "+N" |
| G2 | Subagent events (`agent_id` present) would change the parent's state | **[resolved]** With `agent_id`, the event updates the mini-pet (activity and its own state); the parent stays `Delegating` |
| G3 | A session dies without `SessionEnd` (crash, closed terminal, kill) → eternal pet | **[resolved]** No events for 30 min ⇒ sleeps; for 3 h ⇒ removed (except `Waiting`) |
| G4 | The user presses Esc (interrupt) — no event planned | **[resolved]** No working hook (G32), so after 1 s without events a busy pet reads what was appended to its transcript since the last hook; a `[Request interrupted by user` line ⇒ `Idle` |
| G5 | `PermissionDenied` and `Notification(permission_prompt)` after answering `{}` | **[resolved]** `PermissionDenied` goes to the log plus a short `Error`; `permission_prompt` becomes `Waiting` without buttons ("answer in the terminal") |
| G6 | Unknown event types / missing fields | **[resolved]** Tolerant parsing (`serde_json::Value`), event ignored without error, 200 OK |
| G7 | Installed hooks don't apply to already-open sessions | **[limitation]** Documented: restart the sessions (or review them in `/hooks`) |
| G8 | Pets for sessions opened before the app started | **[resolved]** `discovery.rs`: transcripts modified in the last 10 min become `Idle` pets (best-effort; the transcript format is not a contract) |
| G9 | Native sessions also fire `SessionStart` (duplication) | **[resolved]** The unique key is `session_id`; the native one is created first with the same id |

## Permissions

| # | Gap | Decision |
|---|---|---|
| G10 | The app closes while a hook is waiting | **[resolved]** The connection drops ⇒ the hook exits without a decision ⇒ normal terminal dialog |
| G11 | Claude Code's timeout shorter than the app's ⇒ the user's decision is lost | **[resolved]** Hook with `timeout: 120`, app at most 90 s (validated in the config) |
| G12 | The user wants to answer in the terminal but the dialog does not show while the hook waits | **[resolved]** "Terminal" button + 60 s default timeout + global toggle |
| G13 | Local processes forging events | **[limitation]** 127.0.0.1 only; a decision only answers connections opened by Claude Code. No authentication in v1 |

## UI and windows

| # | Gap | Decision |
|---|---|---|
| G14 | egui's default fonts lack most emoji (🔍 ✏) | **[resolved]** Bubbles use text/ASCII (`$`, `>`, `...`, `!`, `?`) |
| G15 | Blurry sprites when scaled (linear filter) and on HiDPI | **[resolved]** `Nearest` texture filter; configurable scale in 0.25 steps |
| G16 | Pet windows stealing focus when they appear | **[resolved]** `with_active(false)`, no decorations, not in the taskbar |
| G17 | The bubble enlarges the area that blocks clicks | **[resolved]** The bubble is its own window and only exists while shown (see G37, G39) |
| G18 | Many agents ⇒ many windows | **[resolved]** At most 12 visible pets (configurable); the rest only in the panel |
| G19 | Hiding a specific pet | **[resolved]** "hide"/"show" in the panel |
| G20 | Telling a click from a drag | **[resolved]** 4 px threshold |
| G21 | Pets "lost" off screen after a resolution change | **[resolved]** Positions clamped every frame to the current monitor size |
| G22 | CPU usage with sleeping pets | **[resolved]** Redraw only on change: 30 fps while something moves, otherwise at the next animation frame (≤ 0.5 s) — ~40 % fewer frames with a pet working in place |

## Messages

| # | Gap | Decision |
|---|---|---|
| G23 | Multi-line message via tmux (a newline sends early) | **[resolved]** Newlines become spaces for tmux |
| G24 | `claude -p --resume` on a session still open in the terminal ⇒ divergence | **[resolved]** "Continue as native" behind an explicit confirmation |
| G25 | `claude` not on the PATH (common for GUI apps on macOS) | **[resolved]** Looks in `$SCREEN_AGENTS_CLAUDE`, PATH, `~/.local/bin`, `~/.claude/local`; clear error in the panel |
| G26 | Sending a message while the native agent is still answering | **[resolved]** Button disabled until the current process ends (queue of 1) |

## Operations

| # | Gap | Decision |
|---|---|---|
| G27 | Two instances / port in use | **[resolved]** Bind failure ⇒ message in the panel and the log; port via `SCREEN_AGENTS_PORT`, written into the hook command (G43) |
| G28 | Installing hooks over the user's own hooks | **[resolved]** Idempotent merge + backup + `uninstall-hooks` |
| G29 | Privacy: where do prompts and commands end up? | **[resolved]** In memory only; the file log never records them |
| G30 | Huge request bodies (enormous tool_input) | **[resolved]** 2 MB limit; texts truncated |
| G31 | Testing without Claude Code | **[resolved]** `--demo` creates pets in every state and cycles events |

## Found in integration tests

| # | Gap | Decision |
|---|---|---|
| G32 | The installed Claude Code (tested 2026-12-24) rejects the `Interrupt` event ("Unknown hook event … was ignored") even though it is documented | **[resolved]** Removed from the installed list; the handler is kept |
| G33 | No way to inspect the app's state from outside (tests, scripts) | **[resolved]** `GET /health` returns the event count and sessions |
| G34 | GNOME Wayland has no non-interactive screenshots → no automated visual checks | **[resolved]** A full-screen grab is black, but each X window can be captured: `ffmpeg -f x11grab -window_id <id> -i :0` (that is how the GIFs in `docs/img/` were made) |
| G35 | A right-click context menu does not fit in a 96 px window | **[resolved]** Right-click toggles "pin in place"; hide/show live in the panel and details |

## Found in real use (2026-12-24)

| # | Gap | Decision |
|---|---|---|
| G36 | `http` hooks make Claude Code show "connection refused" when the app is closed | **[resolved]** `command` hooks calling `screen-agents hook`, which exits quietly if the port is closed |
| G37 | A bubble for every tool took too much space | **[resolved]** Bubble only on hover, when the agent needs something, or with the final answer/error (8 s) |
| G38 | A beginner has to run `install-hooks` and set up autostart | **[resolved]** The app installs the hooks on its own (reinstalling if the binary moved); open at login is opt-in in Settings; "Remove hooks" turns reinstalling off |
| G39 | Resizing the pet window for the bubble: black frame on XWayland and wrong position (the WM ignored the move) | **[resolved]** Fixed-size pet window; the bubble is its own window, shown only after it has been drawn |
| G40 | Stutters when clicking/switching windows: vsync per window (N × 16 ms) and "window moved" events causing endless repaints | **[resolved]** vsync off + fps limiter (30/60/8); frame time went from ~12 ms to ~1.6 ms, CPU from up to 43% to ~8% |
| G41 | Dragging over other windows' buttons "dropped" the pet or made it jitter | **[resolved]** While dragging, position and button state come from X11 (`QueryPointer`), not from the moving window |
| G42 | Several identical pets get mixed up | **[resolved]** 5 body shades; each new pet takes the least-used one |
| G43 | `SCREEN_AGENTS_PORT` set for the app never reached the hook (it runs in Claude Code's environment) | **[resolved]** The port is written into the hook command (`screen-agents hook 47777`); changing it reinstalls the hooks |
| G44 | Custom art in `./assets` is not found after `cargo install` | **[resolved]** Also searched in `<config>/screen-agents/assets`; release archives ship `assets/` next to the binary |
| G45 | The panel's colored dots no longer matched the pets | **[resolved]** The dot uses the pet's body shade |
| G46 | The app once closed with no clue why | **[resolved]** File log with start/stop, errors and panics with a backtrace |
| G47 | A permission requested by a subagent did not say which one; mini-pets were always "typing" | **[resolved]** The bubble says `[Explore] …`; each mini-pet animates for its own state |
| G48 | Only Linux was ever built | **[resolved]** CI builds, tests and lints on Linux and Windows on every push and on macOS on demand (hosted macOS runners are scarce); tags publish binaries |
| G49 | Esc state, tokens and long-running timers needed the transcript, but file I/O in the UI loop/lock stalls frames | **[resolved]** `transcripts.rs` thread reads outside the lock |
| G50 | Windows 11 drew a white border/shadow around pet windows | **[resolved]** DWM attributes off (`win_chrome.rs`); untested on real hardware yet |
| G51 | No way to know a permission is waiting when the pets are off-screen or hidden | **[resolved]** Desktop notification after 20 s (configurable) |
| G52 | Releases were plain archives that triggered SmartScreen/Gatekeeper | **[partial]** Installers (`.deb`, `.dmg`, setup `.exe`) and README instructions; code signing is still open |

## Roadmap (beyond v1)

- Window edges as platforms, and climbing walls (`climb`).
- Native Wayland with `wlr-layer-shell` (KDE/Sway).
- Multi-monitor as a single virtual area.
- macOS: showing above full-screen apps (`canJoinAllSpaces`).
- Messages to terminals other than tmux (e.g. IDE extension integration).
- The Agent SDK (TypeScript/Python) as an alternative backend to `claude -p`.
- Authentication for the local server (G13).
