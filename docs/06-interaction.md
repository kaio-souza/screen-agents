# Interaction: panel, permissions, messages

## Gestures on the pet

| Gesture | Action |
|---|---|
| Hover | Bubble with project, state and current action |
| Click (without dragging) | Opens/focuses the **Details** window for that session |
| Drag | The pet follows the mouse (kicking its legs); releasing drops/throws it |
| Right-click | Pins/unpins the pet in place (G35). Hiding: control panel |
| Ctrl+Alt+H (global, configurable) | Hides/shows every pet |
| Allow / Deny / Terminal in the bubble | Answers the pending permission |

A click only counts as a click if the mouse moved < 4 px between press and
release. Dragging reads the global mouse position from the OS (X11, Win32 or
Quartz, `src/cursor.rs`), so moving over other windows neither "drops" the pet
nor makes it jitter.

## When the bubble appears

The bubble only shows up when it is worth it, to save screen space:

| Situation | Bubble |
|---|---|
| Mouse over the pet | project, state, time on the current prompt, tokens, current action and subagent |
| Permission request / waiting for you | stays until resolved |
| Answer ready (`Stop`) or error | start of the answer for 8 s |
| Working (reading, editing, commands) | does not appear |

![Permission from the bubble](img/permission.gif) ![Waiting for you](img/waiting.gif)

A permission requested by a subagent names it: `may I? [Explore] $ ls`.

## Details window

- Header: project, `cwd`, `session_id`, origin (terminal/tmux/native), state,
  time on the current prompt, tokens (in incl. cache / out, from the transcript), model.
- **Pending permission** (if any): tool, full input, *Allow*, *Deny* and
  *Decide in the terminal* buttons.
- **History**: last 200 lines (prompts, tools, answers, errors).
- **Message** (text box + Send), enabled depending on the available channel.

## Message channels

| Session origin | How we send | Notes |
|---|---|---|
| **Native** (created by the app) | `claude -p "<msg>" --resume <id> --output-format stream-json --verbose` in the `cwd` | Fully supported; the answer shows up in the history and the bubble |
| **Terminal inside tmux** (`X-Tmux-Pane` present) | `tmux send-keys -t <pane> -l "<msg>"` + `Enter` | Goes to the interactive prompt as if you typed it |
| **Plain terminal** | unavailable | The app explains why and suggests tmux or "Continue as native" |

**Continue as native**: for **idle** terminal sessions that were already closed
in the terminal, the app can resume the conversation headless (`--resume`). It
sits behind a warning: if the terminal still has the session open, the two copies
diverge.

## Native agents

Panel → **New agent**: working folder, initial prompt, permission mode
(`default`, `acceptEdits`, `plan`, `bypassPermissions` — the last one with a
warning).

The app runs `claude -p ... --session-id <uuid> --output-format stream-json --verbose --permission-mode <mode>`.
Since `-p` mode has no interactive dialog, permissions that need confirmation go
through the `PermissionRequest` hook → the pet (when hooks are installed);
otherwise Claude Code itself denies them.

`stream-json` output is read line by line:

- `{"type":"assistant", "message":{"content":[{"type":"text","text":…}|{"type":"tool_use","name":…}]}}` → log/bubble
- `{"type":"result", "result":…, "is_error":…}` → `Done` or `Error`

A native session's pet exists even without hooks (the app creates the session
when it starts the process); with hooks the states are more detailed.

## Control panel (root window)

![Control panel](img/panel.png)

- Server status (port, number of events received, hooks installed?).
- Buttons: Install hooks / Remove hooks.
- Session list (pet color, project, state) → click to open Details; hide/show.
- A link when a newer version is out (checked once a day).
- Settings: approve from the pet, permission timeout, scale, open at login,
  floor margin, max pets, pets sleep when idle, hide/show shortcut, skin,
  update check, notifications (and after how long), sounds and volume.
- New agent.

## Tray / menu bar icon

*Open panel*, *Hide / show pets* and *Quit*. On Linux it is a
StatusNotifierItem (KDE, XFCE…; GNOME needs the AppIndicator extension).

## Notifications and sounds

- Notification when a permission has waited `notify_after_s` (20 s) without an
  answer, and when a task of 60 s or more finishes.
- Optional sounds, synthesized as small WAVs in the cache folder and played by
  the system (`pw-play`/`paplay`/`aplay`, `afplay`, `PlaySound`): a chime on
  finishing, a ping on a new permission.
