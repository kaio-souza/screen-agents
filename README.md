# Screen Agents

A pixel-art pet on your screen for every **Claude Code** session. It walks
around your desktop, changes animation as the agent reads, edits or runs
commands, shows a bubble when it needs you, and lets you **approve permissions**
without going back to the terminal.

Linux (X11 and Wayland) • macOS • Windows — a single Rust binary.

![Pets on screen](docs/img/pets.gif)

![A permission request in the bubble](docs/img/permission.gif)

---

## Contents

1. [Requirements](#1-requirements)
2. [Installation, step by step](#2-installation-step-by-step)
3. [First use](#3-first-use)
4. [Everyday use](#4-everyday-use)
5. [Settings](#5-settings)
6. [Updating](#6-updating)
7. [Uninstalling](#7-uninstalling)
8. [Troubleshooting](#8-troubleshooting)
9. [Custom art](#9-custom-art)
10. [Technical docs](#10-technical-docs)

---

## 1. Requirements

**On every system** you need **Claude Code** (`claude --version`) — it tells
the app what each agent is doing. Then:

| System | Supported versions | Anything else? |
|---|---|---|
| **Windows** | Windows 10 and 11 (x86_64) | nothing |
| **macOS** | macOS 11 Big Sur or newer (Apple Silicon or Intel) | nothing |
| **Linux** | any x86_64 desktop on X11 or Wayland (GNOME, KDE, XFCE…) | a compositor for transparency — every modern desktop already has one |

Optional extras:

| What | For | Systems |
|---|---|---|
| **Rust** 1.85+ and **git** | only if you build from source (option B) | all |
| **tmux** | sending messages to sessions open in a terminal | macOS, Linux (or WSL) |

---

## 2. Installation, step by step

Pick **one** of the two options.

### Option A — download a ready-made binary (easiest)

1. Open the [Releases page](https://github.com/kaio-souza/screen-agents/releases)
   and download the file for your system:

   | System | Installer (easiest) | Plain archive |
   |---|---|---|
   | Linux (x86_64), Debian/Ubuntu | `…-x86_64-unknown-linux-gnu.deb` | `…-x86_64-unknown-linux-gnu.tar.gz` |
   | macOS (Apple Silicon and Intel) | `…-universal-apple-darwin.dmg` | `…-universal-apple-darwin.tar.gz` |
   | Windows | `…-x86_64-pc-windows-msvc-setup.exe` | `…-x86_64-pc-windows-msvc.zip` |

   With an installer you can skip step 2: install it (`sudo apt install ./file.deb`,
   drag the app to *Applications*, or run the setup) and open **Screen Agents**.
   The Windows setup installs for your user only (no admin) and removes the
   hooks and the open-at-login entry when uninstalled.

2. Extract it and **move the folder somewhere permanent** — the hooks and
   "open at login" point to wherever the executable lives. For example:

   ```bash
   # Linux / macOS
   tar xzf screen-agents-*.tar.gz
   mkdir -p ~/.local/share && mv screen-agents-*/ ~/.local/share/screen-agents
   ~/.local/share/screen-agents/screen-agents
   ```

   On Windows, extract the `.zip` into e.g. `C:\Users\<you>\AppData\Local\screen-agents\`
   and double-click `screen-agents.exe`.

   **Security warnings.** The binaries are not code-signed yet, so the first
   run may be blocked even though nothing is wrong:

   - **Windows SmartScreen** ("Windows protected your PC"): click **More info →
     Run anyway**. If **Defender** quarantines the file (a false positive common
     to new unsigned programs), restore it under **Windows Security → Virus &
     threat protection → Protection history**.
   - **macOS Gatekeeper** ("unidentified developer" / "cannot be opened"):
     right-click the file → **Open** → **Open**, or remove the quarantine flag
     once: `xattr -d com.apple.quarantine ~/.local/share/screen-agents/screen-agents`.

   Prefer not to trust a binary? Build it yourself (Option B).

### Option B — build from source

1. Install Rust if you don't have it (Linux/macOS):

   ```bash
   curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
   ```

   On Windows use the installer from <https://rustup.rs>. Then **close and
   reopen the terminal** so the `cargo` command exists.

2. Download the code and install:

   ```bash
   git clone https://github.com/kaio-souza/screen-agents.git
   cd screen-agents
   cargo install --path .
   ```

   This takes a few minutes the first time and puts the executable in
   `~/.cargo/bin/` (Windows: `%USERPROFILE%\.cargo\bin\`), which is already on
   your `PATH`.

3. Run it:

   ```bash
   screen-agents
   ```

### What happens on the first run

There is nothing else to configure. The app, on its own:

- connects itself to Claude Code (adds hooks to `~/.claude/settings.json`,
  backing up the previous file);
- sets itself to open automatically when you log in.

The Screen Agents panel opens with the notice *"Claude Code hooks installed…"*.

### Last step — open (or restart) Claude Code

Sessions that were already open do **not** see the new hooks. Close and reopen
them, or just start a new one:

```bash
claude
```

A pet falls from the top of the screen and starts walking along the bottom. 🎉

> Want to see it first, without Claude Code? Run `screen-agents --demo`: it
> creates fake pets in every state.

---

## 3. First use

| You do | The pet does |
|---|---|
| Send a prompt | thinks ("…" or a wizard hat) |
| The agent runs commands | types on its laptop (sometimes with coffee, headphones, or `</>` rising from the screen) |
| The agent reads files or searches | uses a magnifying glass (sometimes as a detective) |
| The agent edits files | hammers or writes with a pencil |
| The agent asks for permission | jumps and shows a bubble with buttons |
| The agent finishes | celebrates and shows the start of the answer |
| Nothing happens for a while | wanders, sits, drinks coffee, then sleeps |

Each pet gets a **different shade of orange** so you can tell several agents
apart. Subagents show up as **mini-pets** next to the main one, each animated for
what it is doing.

![Every animation](docs/img/animations.gif)

---

## 4. Everyday use

### Gestures

| Gesture | What happens |
|---|---|
| Hover | Bubble with project, state and current action |
| Drag | Moves the pet; releasing while moving throws it |
| Click | Opens the session's **Details** window |
| Right-click | Pins the pet in place (right-click again to release) |
| **Ctrl+Alt+H** (anywhere) | Hides/shows every pet — handy for screen sharing (configurable) |

The **tray / menu bar icon** has the same toggle, plus *Open panel* and *Quit*
(on GNOME it needs the *AppIndicator* extension).

Hovering also shows how long the agent has been on the current prompt and how
many tokens the session has used.

### Notifications and sounds

A desktop notification appears when a permission has waited 20 s without an
answer, or when a task that took a minute or more finishes. Optional sounds
(off by default) chime when a task finishes and ping when a permission is
requested. Both are in **Settings**.

### Bubbles

The bubble only appears when it matters, so it doesn't take over your screen:

- when you hover the pet;
- when the agent **needs you** (permission or waiting for an answer);
- for a few seconds when the agent **finishes** or hits an **error**.

### Approving permissions from the pet

When Claude Code asks for permission (e.g. to run a command), the pet shows:

- **Allow** — the agent goes on;
- **Deny** — refuses;
- **Terminal** — sends the question back to the normal terminal dialog.

If a subagent asked, the bubble says which one (`[Explore] …`). If you don't
answer within 60 s (configurable) the question goes back to the terminal. If the
app is closed nothing changes: Claude Code asks in the terminal as always.

The pet's words and these buttons follow your **system language** (English,
Portuguese, Spanish, French or German; anything else falls back to English).
Override it with `SCREEN_AGENTS_LANG=pt` (for example). The panel is in English.

### Details window

Click a pet to see the session history (your prompts, tools, answers and
errors), the full pending permission, and a box to **send a message** to the
agent:

| Where the session runs | Messages |
|---|---|
| Inside **tmux** | ✅ the text is typed into the session's prompt |
| Created from the panel (**New agent**) | ✅ |
| Plain terminal | ❌ — use tmux, or "Continue as native" after closing the session in the terminal |

### Panel

The panel lists sessions, lets you hide/show pets and create new agents
(**New agent**: pick a folder, a prompt and a permission mode).

![Panel](docs/img/panel.png)

Closing the panel quits the app. Pets leave on their own when their session
ends (or after 3 h without any sign of it).

---

## 5. Settings

In the panel, open **Settings**:

| Option | Default | What it does |
|---|---|---|
| Approve permissions from the pet | on | off ⇒ every permission goes straight to the terminal |
| Permission timeout | 60 s | how long the pet waits for your answer |
| Scale | 2.5 | pet size (32 px × scale) |
| Open at login | off | starts the app when you log in |
| Floor margin | 48 px | room for the taskbar / dock |
| Max pets | 12 | extra pets only appear in the panel |
| Pets sleep when idle | on | |
| Hide/show all pets | Ctrl+Alt+H | global shortcut; empty = none |
| Skin | default | art from the skins folder (see Custom art) |
| Check for new versions | on | asks GitHub once a day; the panel shows a link |
| Desktop notifications | on | permission waiting, long task finished |
| Notify after waiting | 20 s | |
| Sounds | off | with volume and a *Test* button |

Settings live in `~/.config/screen-agents/config.json`
(macOS: `~/Library/Application Support/screen-agents/`, Windows: `%APPDATA%\screen-agents\`).

Environment variables (optional):

| Variable | Purpose |
|---|---|
| `SCREEN_AGENTS_LANG` | language of the pet's words and buttons (`en`, `pt`, `es`, `fr`, `de`) |
| `SCREEN_AGENTS_PORT` | use another local port (default 47777) |
| `SCREEN_AGENTS_ASSETS` | use another sprite folder |
| `SCREEN_AGENTS_CLAUDE` | path to the `claude` executable if it is not on the `PATH` |
| `SCREEN_AGENTS_PROFILE=1` | print each frame's time (diagnostics) |

---

## 6. Updating

- **Binary:** download the new release and replace the old folder (same place).
- **From source:**

  ```bash
  cd screen-agents
  git pull
  cargo install --path .
  ```

Then close the app (close the panel) and open it again.

---

## 7. Uninstalling

1. Run `screen-agents uninstall` (the Windows uninstaller does this for you).
   It removes Screen Agents' hooks from `settings.json` (your other hooks stay)
   and the open-at-login entry, if you turned it on. From the panel: click
   **Remove hooks** and untick **Open at login** in Settings.
2. Close the app and delete it: the folder you extracted, or
   `cargo uninstall screen-agents`.
3. (Optional) Delete the settings and log: `~/.config/screen-agents` and
   `~/.cache/screen-agents`.

---

## 8. Troubleshooting

**No pet shows up**
1. Is the app open? The "Screen Agents" panel should be visible (or run `screen-agents`).
2. Did you restart your Claude Code session after installing? Old sessions don't send events.
3. Check that the app is receiving events:
   ```bash
   curl localhost:47777/health
   ```
   `"events"` should go up while the agent works.
4. In the panel, check that it says "Hooks: installed".

**Port error in the panel ("Server: …")**
Another copy of the app is already open (for example the one started at login).
Close one of them. If another program uses port 47777, set
`SCREEN_AGENTS_PORT=47778` permanently in your user environment (so the copy
started at login sees it too) and reopen the app; the hooks are updated to the
new port automatically.

**Pets with a black background (Linux)**
Your desktop has no compositor. Turn on your desktop environment's
effects/compositing.

**macOS: "claude not found" when sending messages**
Apps opened from Finder don't inherit the terminal `PATH`. Set
`SCREEN_AGENTS_CLAUDE` to the output of `which claude`.

**I moved the executable**
Open the app again: it notices and updates the hooks (and "open at login", if it is on).

**I'd rather answer permissions in the terminal**
Turn off *Approve permissions from the pet* in Settings.

**The app closed by itself**
Look at the log: `~/.cache/screen-agents/screen-agents.log`
(macOS `~/Library/Caches/screen-agents/`, Windows `%LOCALAPPDATA%\screen-agents\`).
Errors and crashes are recorded there — please attach it to an issue.

---

## 9. Custom art

Sprites are a `spritesheet.png` + `animations.json` pair, read when the app
starts — no recompiling. Put your own in `~/.config/screen-agents/assets/`
(macOS `~/Library/Application Support/screen-agents/assets/`, Windows
`%APPDATA%\screen-agents\assets\`). To start from the default mascot:

```bash
screen-agents gen-sprites ~/.config/screen-agents/assets
```

**Skins.** To switch between several sets, put each in its own folder under
`~/.config/screen-agents/skins/<name>/` (same two files) and pick it in
**Settings → skin** — no restart. *open skins folder* creates and opens it.

Each animation can have **variants** (`typing@2`, `typing@3`…) that the app
picks at random. Full format in [docs/05-sprites.md](docs/05-sprites.md).

---

## 10. Technical docs

1. [Overview](docs/01-overview.md)
2. [Architecture](docs/02-architecture.md)
3. [Hooks](docs/03-hooks.md)
4. [States and animations](docs/04-states-and-animations.md)
5. [Sprites](docs/05-sprites.md)
6. [Interaction](docs/06-interaction.md)
7. [Platforms](docs/07-platforms.md)
8. [Gap review](docs/08-gap-review.md)

### Development

```bash
cargo test                          # model, physics, sprites, hooks, forwarder, i18n
cargo clippy --all-targets          # lint (CI runs it with -D warnings)
cargo run --release -- --demo       # fake pets in every state
curl localhost:47777/health         # app state as JSON
```

CI (`.github/workflows/ci.yml`) builds, tests and lints on Linux and Windows on
every push; run it by hand (Actions → CI → Run workflow) to include macOS.
Pushing a `v*` tag runs `.github/workflows/release.yml`, which builds the
binaries and installers and attaches them to a GitHub Release.

Executable commands:

```
screen-agents                   open the app
screen-agents --demo            open with demo pets
screen-agents gen-sprites DIR   write the default spritesheet
screen-agents hooks-snippet     print the hook configuration
screen-agents install-hooks     install the hooks manually
screen-agents uninstall-hooks   remove the hooks
```

---

## License

[MIT](LICENSE).

## Disclaimer

An unofficial fan project, not affiliated with Anthropic. "Claude" and the
Claude Code mascot are trademarks of Anthropic; the art here is a
reinterpretation drawn in code (`src/sprites.rs`).
