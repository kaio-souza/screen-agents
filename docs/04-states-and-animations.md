# States, behavior and animations

The pet has **two layers of state**:

1. **Agent state** (`AgentState`) — comes from the hooks: what Claude is doing.
2. **Body state** — physics + current intent: what the pet is doing on screen.

The agent state decides *which intents are likely*. Physics and user interaction
(dragging) take priority over everything.

![Pets in different states](img/pets.gif)

## Agent states

| `AgentState` | Source | Bubble | Duration |
|---|---|---|---|
| `Idle` | `SessionStart`, Esc (from the transcript, G4), `Notification(idle_prompt)` | — | until the next event |
| `Thinking` | `UserPromptSubmit`, `PostToolUse` | — | until the next event |
| `Bash` | `PreToolUse(Bash)` | on hover: `$ command` | until `PostToolUse` |
| `Reading` | `PreToolUse(Read/Grep/...)` | on hover: `> file/pattern` | until `PostToolUse` |
| `Editing` | `PreToolUse(Edit/Write)` | on hover: `* file` | until `PostToolUse` |
| `Working` | other tools | on hover: tool name | until `PostToolUse` |
| `Delegating` | `PreToolUse(Task/Agent)` | on hover | until `PostToolUse` |
| `Waiting` | `PermissionRequest`, `Notification(permission_prompt)` | **always**: question + buttons | until a decision / next event |
| `Error` | `PostToolUseFailure`, `StopFailure`, `PermissionDenied` | 8 s | 4 s → `Thinking` |
| `Done` | `Stop` | 8 s: start of the answer | 3 s celebrating → `Idle`; falls asleep after 120 s `Idle` |
| `Leaving` | `SessionEnd` | — | walks off screen → removed |

## Body: physics

- Gravity 1800 px/s², terminal velocity 1400 px/s.
- Floor: `monitor_h - floor_margin`; walls: `0` and `monitor_w - pet_width`.
- Throwing: velocity = average of the last drag positions; bounces off walls with
  0.4 restitution; friction on the floor.
- Falling more than ~400 px → `fall` animation, then a little daze on landing.

## Body: intents (brain)

Every 2–6 s (or when the current intent ends) the brain picks an intent, with
weights that depend on the `AgentState`:

| AgentState | Intents (weight) |
|---|---|
| Idle | wander 5, sit 3, look 2, idle 2 (after 120 s: sit 1.5 s, then sleep) |
| Thinking | pace 6, think 4 |
| Bash / Working | typing 10 |
| Reading | read 7, slow wander 3 |
| Editing | edit 10 |
| Delegating | wave 3, think 7 |
| Waiting | jump 6, wave 4 (always visible; never sleeps) |
| Error | error 10 |
| Done | celebrate 10 (once), then Idle |
| Leaving | exit (walks to the nearest edge) |

Priority: dragged > falling > reaction to an event (e.g. celebrating) > picked intent.

Transitions: a pet sits down before dozing off, and when work arrives while it
sleeps it plays `wake` (a stretch) before starting.

### Spreading out

The screen is split into one slice per pet, ordered by current position (so
dragging a pet past another just swaps their slices). A pet wanders only inside
its slice and walks back if it ends up outside. With few pets each pet's center
stays half a bubble (125 px) away from its slice edges, so neither sprites nor
bubbles overlap; with many pets the slices shrink and they simply keep apart.

### Pets meeting each other

When two walking pets get within ~40 px of each other, both stop, face each
other and wave for 1.5 s. 20 s cooldown per pet.

A pet dropped from more than 150 px startles the pets next to it (they hop with
`startle`). When a subagent finishes, its parent gives a quick wave.

## Animations

| Animation | Frames | FPS | Loop | Used for | Variants |
|---|---|---|---|---|---|
| `idle` | 4 | 4 | yes | standing, blinking | `@2` coffee, `@3` stretch and yawn, `@4` bubblegum |
| `walk` | 6 | 10 | yes | walking / pacing / leaving | — |
| `sit` | 2 | 2 | yes | sitting | — |
| `sleep` | 4 | 2 | yes | sleeping (Zzz) | `@2` nightcap and pillow, `@3` snot bubble |
| `fall` | 2 | 8 | yes | falling | — |
| `dragged` | 4 | 10 | yes | being dragged | — |
| `think` | 4 | 4 | yes | thinking ("…") | `@2` wizard hat and wand, `@3` light bulb |
| `typing` | 4 | 12 | yes | Bash / Working | `@2` laptop + coffee, `@3` headphones, `@4` `</>` rising, `@5` typing fast, sweating |
| `read` | 4 | 4 | yes | Reading | `@2` detective hat, `@3` book |
| `edit` | 4 | 8 | yes | Editing | `@2` pencil on paper, `@3` paintbrush |
| `wave` | 4 | 8 | yes | greeting / delegating | `@2` both arms |
| `jump` | 4 | 8 | yes | Waiting (calling for attention) | — |
| `celebrate` | 6 | 10 | no | Done | `@2` party hat, `@3` trophy |
| `error` | 4 | 6 | yes | Error | `@2` rain cloud |
| `look` | 4 | 3 | no | looking around | — |
| `wake` | 6 | 8 | no | waking up (transition) | — |
| `startle` | 3 | 10 | no | something landed nearby | — |

Every time the pet switches animation it picks one of the variants at random
(see [05-sprites](05-sprites.md)). Sprites face **right**; the app mirrors them
to walk left.

![All animations](img/animations.gif)

## Per-session identity

- **Body shade**: each new pet gets the least-used orange shade among the pets on
  screen (5 shades, from darkest to lightest), so several agents don't blend
  together. The panel's dot uses the same shade.
- **Name**: the `cwd` folder name, shown on hover and in the panel.
- **Mini-pets** (subagents): the same sprite at half size next to the parent, each
  animated for its own state (reading, editing, typing, thinking, error).
