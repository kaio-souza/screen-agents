# Screen Agents — Overview

Screen Agents puts a pixel-art desktop pet on your screen, above every window,
for each running Claude Code agent. The pet:

- **walks around on its own**, with gravity, a floor and walls;
- **can be dragged and thrown** with the mouse;
- **changes animation** depending on what the agent is doing (thinking, running
  Bash, reading, editing, waiting for permission, done, error…);
- shows a **speech bubble** when it matters (hover, needs you, finished);
- opens a **details window** with the session history when clicked;
- lets you **allow/deny permissions** right from the pet;
- lets you **send messages** to the agent (native agents or sessions in tmux).

![Pets on screen](img/pets.gif)

## Goals

| # | Goal |
|---|------|
| O1 | Run on Windows, Linux (X11, and Wayland via XWayland) and macOS with a single binary per platform |
| O2 | No runtime dependency besides Claude Code (no Node, no WebView) |
| O3 | Never get in Claude Code's way: if the app is not running, the hooks exit quietly |
| O4 | Replaceable art: PNG spritesheet + JSON, no recompiling |
| O5 | Lightweight: ~8% of one CPU core and ~90 MB RAM (mostly the GPU driver) with 5 pets |
| O6 | Zero setup: running the binary installs the hooks; open at login is opt-in |

## Non-goals (v1)

- Using other windows' edges as platforms (roadmap).
- Native Wayland (layer-shell) — we use XWayland.
- Injecting text into terminals other than tmux.

## Documents

1. [Overview](01-overview.md) — this file
2. [Architecture](02-architecture.md)
3. [Claude Code integration (hooks)](03-hooks.md)
4. [States, behavior and animations](04-states-and-animations.md)
5. [Sprites and art format](05-sprites.md)
6. [Interaction: panel, permissions, messages](06-interaction.md)
7. [Platforms](07-platforms.md)
8. [Gap review](08-gap-review.md)
