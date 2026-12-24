# Claude Code integration (hooks)

Reference: https://code.claude.com/docs/en/hooks

## Why `type: "command"` hooks running our own binary

Every event runs `"<path>/screen-agents" hook <port>`, which reads the event JSON
from stdin, forwards it over HTTP to `127.0.0.1:<port>/hook` and prints the reply
(used by `PermissionRequest`). If the app is **not running**, the command exits
with code 0 and no output — Claude Code carries on as usual, with no error
messages.

The first version used `type: "http"` hooks, but with the app closed Claude Code
showed "connection refused" on every event (G36). Forwarding takes ~8 ms.

The port is part of the command because the hook runs in Claude Code's
environment, which cannot see the app's `SCREEN_AGENTS_PORT`.

## Events used

| Event | Fields we use | Effect on the pet |
|---|---|---|
| `SessionStart` | `session_id`, `cwd`, `source`, `model` | Creates the pet (falls from the top) |
| `UserPromptSubmit` | `prompt` | State `thinking`; log "you: …" |
| `PreToolUse` | `tool_name`, `tool_input` | State depends on the tool (table below) |
| `PostToolUse` | `tool_name` | Back to `thinking` |
| `PostToolUseFailure` | `tool_name`, `error` | State `error` for a few seconds |
| `PermissionRequest` | `tool_name`, `tool_input`, `agent_id` | State `waiting`; bubble with Allow/Deny/Terminal — **blocking**. From a subagent the bubble says which one: `[Explore] …` |
| `Notification` | `notification_type`, `message` | `permission_prompt` → `waiting`; `idle_prompt` → `idle` |
| `SubagentStart` | `agent_id`, `agent_type` | A mini-pet appears |
| `SubagentStop` | `agent_id` | The mini-pet goes away |
| `Stop` | `last_assistant_message` | State `done` (celebrates), answer goes to the log |
| `StopFailure` | — | State `error` |
| `Interrupt` | — | State `idle`. **Not installed**: the current Claude Code rejects this event (see G32); the handler is there for future versions |
| `PermissionDenied` | `tool_name` | Log + short `error` |
| `SessionEnd` | `reason` | The pet walks away and is removed |

Fields common to every event: `session_id`, `transcript_path`, `cwd`,
`hook_event_name`. Unknown events are ignored (forward compatibility).

Events that carry an `agent_id` (other than `SubagentStart`/`SubagentStop`/
`PermissionRequest`) update that subagent's mini-pet — its activity text and
its own state (`PreToolUse` → the tool's state, `PostToolUse` → thinking,
`PostToolUseFailure` → error) — while the parent stays in `delegating` (G2).

### Tool → state

| `tool_name` | State | Animation |
|---|---|---|
| `Bash`, `BashOutput`, `KillShell` | `bash` | typing on the laptop |
| `Read`, `Glob`, `Grep`, `LS`, `NotebookRead` | `reading` | magnifying glass |
| `Edit`, `Write`, `MultiEdit`, `NotebookEdit` | `editing` | hammer / pencil |
| `WebFetch`, `WebSearch` | `reading` | magnifying glass |
| `Task`, `Agent` | `delegating` | wave / think (mini-pet appears on `SubagentStart`) |
| `mcp__*` and others | `working` | typing on the laptop |

## Generated configuration

**Nothing needs to be run**: on startup the app installs the hooks if they are
missing or point to another binary path or port (G38), backing up the previous
file as `settings.json.bak-<timestamp>`. `screen-agents hooks-snippet` prints
the result, and `install-hooks` / `uninstall-hooks` are still available.

```json
{
  "hooks": {
    "SessionStart":      [{ "hooks": [{ "type": "command", "command": "\"/path/screen-agents\" hook 47777 #screen-agents", "timeout": 3 }] }],
    "PermissionRequest": [{ "hooks": [{ "type": "command", "command": "\"/path/screen-agents\" hook 47777 #screen-agents", "timeout": 120 }] }]
    // ... every other event like the first one
  }
}
```

- The `#screen-agents` comment marks our entries (the shell ignores it).
- Short `timeout` (3 s) on informational events: if the app hangs, Claude Code
  does not wait.
- `PermissionRequest` uses a timeout longer than the app's (app default: 60 s)
  so the **app** answers "no decision" before Claude Code gives up.
- The tmux pane (`$TMUX_PANE`) is read from the environment by `hook` and sent in
  the `X-Tmux-Pane` header.
- Installing is **idempotent**: our entries (including legacy `http` ones) are
  replaced, everything else is preserved.
- **Remove hooks** in the panel (or `uninstall-hooks`) removes only our entries
  and turns off automatic reinstalling.

## Permission protocol

1. A `PermissionRequest` arrives → the server creates `PendingPermission { id, tool, summary }`.
2. If "Approve permissions from the pet" is **off**, it answers `{}` right away
   (Claude Code shows its normal terminal dialog).
3. If it is on, it waits up to `permission_timeout_s` for the user's decision:
   - Allow → `{"hookSpecificOutput":{"hookEventName":"PermissionRequest","decision":{"behavior":"allow"}}}`
   - Deny → `{"hookSpecificOutput":{"hookEventName":"PermissionRequest","decision":{"behavior":"deny","message":"Denied by the user via Screen Agents"}}}`
   - "Terminal" or timeout → `{}` (the dialog appears in the terminal)
4. The pending entry is removed in every case.

> While the hook is waiting, the terminal dialog does **not** appear. That is why
> the default timeout is moderate and there is a "Terminal" button.

## Security

- The server listens **only on 127.0.0.1**.
- Any local process can send fake events. For permissions this is not a
  privilege-escalation risk (the pet only *answers* a hook that Claude Code
  itself opened; a fake event has nowhere to send a decision).
- `tool_input` is treated as text (truncated in the bubble and to 4 KB in the log).
