# Sprites and art format

![Every animation and variant](img/animations.gif)

The art is loaded at runtime — swap the files and restart the app, no
recompiling.

```
assets/
  spritesheet.png        # frame grid, transparent background
  animations.json        # where each animation lives
  spritesheet_guide.png  # copy with a grid and colored rows, to draw on top of
```

Search order (first match wins):

1. `$SCREEN_AGENTS_ASSETS`
2. `<config>/screen-agents/assets` — **use this one for custom art**; it works
   with any install method (`~/.config/screen-agents/assets` on Linux,
   `~/Library/Application Support/screen-agents/assets` on macOS,
   `%APPDATA%\screen-agents\assets` on Windows)
3. `./assets` (current directory)
4. `<executable folder>/assets` (release archives ship it there)
5. `<executable folder>/../../assets` (`cargo run`)

If nothing is found the built-in mascot is generated in memory, so the app
always works — including after `cargo install`.

## Format

- Frame: **32×32 px** (configurable in `animations.json`).
- **One row per animation**, frames from left to right.
- Image width = `frame_w × max_frames` (8), height = `frame_h × number of rows`.
- The character **faces right**, feet on the bottom row of the frame (y = 31),
  horizontally centered — physics uses the bottom of the frame as the "feet".
- Colors: the mascot has a **coral-orange** body and `"tint": false`. With
  `"tint": true` the sprite is multiplied by the project color (meant for art in
  light/neutral tones).
- **Per-pet shades**: the app builds 5 copies of the texture with the orange
  body lightened/darkened (`sprites::SHADES`) and gives each new pet the
  least-used shade. Only "orange" pixels change (`r ≥ 170`, `70 ≤ g ≤ 170`,
  `b < g`); accessories stay the same. Custom art in other colors is simply not
  affected.

## `animations.json`

```json
{
  "frame_w": 32,
  "frame_h": 32,
  "tint": false,
  "animations": {
    "idle":     { "row": 0,  "frames": 4, "fps": 4,  "loop": true },
    "idle@2":   { "row": 1,  "frames": 6, "fps": 5,  "loop": true },
    "walk":     { "row": 2,  "frames": 6, "fps": 10, "loop": true },
    "typing":   { "row": 11, "frames": 4, "fps": 12, "loop": true },
    "typing@2": { "row": 12, "frames": 6, "fps": 8,  "loop": true }
  }
}
```

(abridged — `screen-agents gen-sprites` writes the full file.)

### Variants (`name@N`)

An entry called `name@N` is a **variant** of `name`. Whenever the pet switches
animation it picks one of `name` and its variants at random, so it doesn't get
repetitive. To add a hand-drawn variant, add a row to the PNG and an entry such
as `"typing@6"` to the JSON — no recompiling.

| Animation | Used for | Built-in variants |
|---|---|---|
| `idle` | idle | blinking · `@2` drinking coffee · `@3` stretch and yawn · `@4` bubblegum |
| `walk` | walking | — |
| `sit` / `sleep` | resting / sleeping | `sleep@2` nightcap and pillow · `sleep@3` snot bubble |
| `fall` / `dragged` | falling / being dragged | — |
| `think` | thinking | `@2` wizard with a wand · `@3` light bulb |
| `typing` | Bash and other tools | laptop · `@2` laptop + coffee · `@3` headphones · `@4` `</>` rising from the screen · `@5` typing fast, sweating |
| `read` | Read/Grep/Web | magnifying glass · `@2` detective · `@3` book |
| `edit` | Edit/Write | hammer · `@2` pencil on paper · `@3` paintbrush |
| `wave` / `jump` | waving / calling for attention | `wave@2` both arms |
| `celebrate` | done | confetti · `@2` party hat · `@3` trophy |
| `error` / `look` | error / looking around | `error@2` rain cloud |
| `wake` / `startle` | transitions: waking up, startled | — (always played as is) |

A missing animation falls back to `idle` (with a warning in the log). You can
change `frames`/`fps`/`row` freely and use bigger frames (e.g. 48×48).

## Skins

Several art sets can live side by side in `<config>/screen-agents/skins/<name>/`
(each with its own `spritesheet.png` + `animations.json`). Pick one in the
panel (**Settings → skin**); it loads without restarting. A broken skin falls
back to the default art and logs why.

## Generating the built-in art

```bash
screen-agents gen-sprites            # writes to ./assets
screen-agents gen-sprites my/folder
```

This writes `spritesheet.png`, `spritesheet_guide.png` (grid and a colored band
per row) and `animations.json`; run from the repository it also refreshes the
installer icons in `packaging/`. The mascot is drawn in code (`src/sprites.rs`,
the `clawd` function plus accessories); you can also use the guide to **draw on
top of it** in Aseprite/Piskel/LibreSprite.

## Drawing tips

- Keep the feet on the same pixel across frames so the pet doesn't "float".
- `walk` in 6 frames: contact, passing, contact (other side)…
- `celebrate` does not loop: the last frame is held until the animation changes.
- Quick test: `screen-agents --demo` creates fake pets in every state.
- On-screen size is `32 × scale` (default 2.5 ⇒ 80 px), adjustable in the panel.
