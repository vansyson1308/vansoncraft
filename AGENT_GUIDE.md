# VansonCraft for AI agents

> **Last updated:** 2026-11-29 (after 0.26.0: the errors' `hint` and `related`) · The MCP server also serves this guide as `vansoncraft://guide`.

This guide is for an AI agent that draws in VansonCraft through its MCP server, and for the person who sets it up.
The full reference is `docs/mcp.md`
(<https://github.com/vansyson1308/vansoncraft/blob/main/docs/mcp.md>); this page is the order to work in and the
habits that keep the work safe.

## 1. Which program is which

- **`vansoncraft`** (`vansoncraft.exe` on Windows) is the desktop app, with its window. It is not an MCP server.
- **`vansoncraft-cli`** (`vansoncraft-cli.exe`) is the command-line tool, and `vansoncraft-cli mcp` is the MCP server.
  `vansoncraft --help` prints where `vansoncraft-cli` is.
- Connect an AI app once: `vansoncraft-cli setup claude-desktop|claude-code|codex --apply`. It edits only
  VansonCraft's entry in that app's settings, and `--remove` takes it out again. The Windows installer's
  "Connect AI apps" page does the same for the apps you tick.
- The entry runs `vansoncraft-cli mcp --connect 127.0.0.1:7979 --launch`:
  - the server draws in the desktop window the person sees;
  - with `--launch` (everywhere but macOS), the first tool call that needs the app starts it, the agent's files
    confined to `Documents/VansonCraft` (`vansoncraft-cli mcp --connect … --launch --folder DIR` for another folder).
    When VansonCraft is already open without the control port, its window asks the person whether an agent may
    control it;
  - on macOS, start the app with `vansoncraft --control 7979` first.
- Without a window: `vansoncraft-cli mcp --headless --automation-read-root DIR --automation-write-root DIR` (or
  `setup … --headless --folder DIR`, which writes both). Nothing appears on screen, and work not saved with
  `save_file` is lost when the server stops.
- A failed connect says why: "VansonCraft isn't running with `--control 7979`" means nothing listens on that port;
  another program on the port is refused, and with `--launch` so is an app that may reach files outside its folder.

## 2. Start every session the same way

1. **`doc_inspect {mode: "summary"}`.** A few KB whatever the document holds: its `uid`, artboards, top layers with
   their counts, the selection, the last undo steps, `backend` (the desktop window or headless). Keep the `uid`.
2. Read the full tree only where you need it: `doc_inspect {depth, ids, kind, limit, offset}`, or
   `vansoncraft://object/{id}` for one object.
3. Coordinates are points (1/72 in), y down, from the top-left of the first artboard. A new document is 612 × 792.
4. After the app restarts, every call but a few reads is refused until you call `doc_inspect` again: ids and uids
   you hold may name other things now.

## 3. Find the command before guessing it

- **`find_command {intent}`**: describe what you want in plain English or Vietnamese, with or without diacritics;
  small typos are forgiven. "làm mờ", "bo tròn góc", "flip horizontally" each give the commands, best first, with
  their Vietnamese label, menu and params.
- **`howto {topic?}`**: worked recipes (a soft glow, a drop shadow, centring type, uniting or clipping shapes, a
  radial repeat, an atomic batch, checking before an export…). Each is a list of tool calls with why each step is
  there, and each runs in the server's tests.
- `command_list {filter}` lists commands by id, label or menu; `vansoncraft://command/{id}` gives one command's
  params. `apply_effect` without `effect` lists the effects and their params.
- An unknown key in `params` is an error that names the nearest key the command takes, or lists the keys it takes:
  read it, don't drop it.
- **A failed call can carry a JSON text block `{hint, related}`** after the error and its notes: what to do next, and
  the commands (`{id, label, labelVi}`) or tools (`{tool}`) you may have meant. An unknown command id names the nearest
  ones; a command id given as a tool's name says to use `run_command`.

## 4. Draw

- **A picture of things, people or places: `draw_scene`.** Say what is in it and how it relates
  (`{"things": ["bench", {"kind": "robot", "on": "bench", "mood": "waiting"}], "light": "rain"}`); the engine works out
  construction, pose, balance, contact, perspective and light, and lays down editable vector shapes. Don't work out
  coordinates for such a picture yourself. `revise_scene {changes: {"robot.mood": "hopeful"}}` changes one thing and
  keeps the rest, hand-made changes included; `scene_help {problem: "trông cứng quá"}` turns a problem said in English
  or Vietnamese into changes; `scene_help {}` lists what can be drawn. A kind that isn't known is refused with a way
  round it. Read `vansoncraft://method/scenes`. Without these tools (an older client), the same commands run through
  `run_command`: `art.draw`, `art.revise`, `art.advise`, `art.look`, `art.explore`, `art.critique`, `art.status`,
  `art.resolve`, `art.capabilities`.
- Everything else (a sign, a diagram, a layout, a finish by hand on top of a scene) uses the tools below.

- Shapes and paths: `draw_shape {shape, …}`, `draw_path {points | d}`, and `path.create {through: [[x, y]…]}` for a
  smooth curve through points (one anchor at each).
- Paint: `set_paint {fill, stroke, strokeWidth, ids?}`, or `paint.setFill` / `paint.setStroke` for gradients,
  swatches and patterns. What you set also becomes the paint of the next object drawn without one: give that
  object its own paint.
- **Radial gradients from these tools fit the ellipse of their object**, so a glow that fades to opacity 0 reaches
  every edge. The app's own panels keep the circle. To fade, keep the same colour at both ends and change only the
  opacity.
- **Pass paints back as they are.** Each path, shape, compound path and type object `doc_inspect` lists has
  `fillPaint` and `strokePaint`: the exact params that give another object the same paint.
- Type: `add_text {text, x, y, size, font, width?, height?, fit?}`. A reply with `overflow: true` means some text
  isn't drawn: enlarge the frame, shorten the text or give `fit`.
- Ready-made constructions: `guide.layout {kind: thirds|golden|circles|ratio}`, `artboard.preset {preset}` (logo,
  icon, favicon, social-square, social-story, social-landscape, A4, A3, a 90 × 54 mm business-card with 3 mm bleed;
  pass the `index` it returns as `artboard` to `guide.layout`) and
  `effect.preset {preset: glow|softShadow|rimLight}`.
- Live effects (`apply_effect`) stay editable; a glow in "screen" mode shows nothing over white, and `rimLight`
  (screen too) is for dark art.

## 5. Several steps at once, safely

- **`command_batch {steps, atomic: true, label}`** makes the steps one undo step. When a step fails, the steps before
  it are undone (`rolledBack: true`). `"$0.id"` in a later step's params is what step 0 made; `"$last.id"` the step
  before.
- **`command_batch {dry_run: true, …}`** checks the batch as the run checks it (options, commands, the keys of their
  params, drawing steps' arguments, references) and runs nothing. Values are checked when a step runs.
- **`checkpoint {action: "create", name}`** before a risky series; `checkpoint {action: "restore", name}` goes back in
  one undo step, without counting undo steps. Checkpoints live while the document is open and are never saved.
- **`doc_diff {from}`** lists what changed since a checkpoint: objects added, removed and changed (which of their
  properties, or their place in the stack), and the document's own properties.
- `undo` / `redo` take back or redo one step: an atomic batch, a restore and a preset are one step each.

## 6. Look before you say it is done

- **`render_preview {max_side?, artboard?, region?}`** shows the artboard as an export draws it. Look at it.
- **`doc_lint`** finds what an agent can't see: empty or unpainted objects, invisible ones, stacked duplicates, art
  off every artboard, stray anchors, needless groups, overflowing type and hairline strokes. Each finding says how
  to fix it (`addon.cleanup.fix {scope: "document", kinds}`).
- **Vietnamese type:** `font.coverage {family}` lists the letters a font has no glyph for (Vietnamese by default);
  pick a font that covers all 186 before you set the text. `text.fontList {family}` says whether it is variable and
  where it comes from.

## 7. Files

- When the server or the app was started with folders (`--folder`, `--automation-read-root`,
  `--automation-write-root`), files are read and written only inside them, links followed; other paths are refused.
  Without them, nothing confines the files: keep to the folder the person named.
- `save_file {path?}` saves in the document's own format; `export {path, format, scale?, artboard?}` writes SVG, PDF,
  PNG and the other formats `export` lists.
- `open_file` of a file already open replies `alreadyOpen`; give `reload: true` to read it again (a document with
  unsaved changes also needs `discardChanges: true`).

## 8. Habits that keep the person's work safe

- **`request_id` on every call that changes something**: an id you choose (a UUID). If a reply is lost, send the same
  call with the same `request_id`; it runs once, and the second reply says `replayed`.
- **`expect_document: <uid>`** on calls that change a document or write a file: if the person switched tabs, the call
  is refused with nothing run, instead of changing the wrong document.
- Draw in the person's document only what they asked for; use a new document (`file.new`) for experiments.
- `_meta.elapsedMs` says how long each call took. A slow call (over 5 s) says so in its reply.

## 9. When something goes wrong

| What you see | What it means | What to do |
|---|---|---|
| "VansonCraft isn't running with `--control 7979`" | No app on the port | Start it with `--control 7979`, or use `--launch` |
| A call refused after a restart | The app restarted; ids may be stale | `doc_inspect`, then carry on |
| A refusal naming another document, with `expect_document` | Another tab is in front; nothing was run | `doc_inspect`, then `document.activate {index}` (its place in `documents`), or ask the person |
| `invalid parameters … did you mean …` | A misspelt key | Use the key it names |
| `overflow: true` on type | Text cut off | Enlarge the frame, shorten the text, or `fit` |
| A glow or shadow that doesn't show | Screen mode over white, or a fade to another colour | Normal mode; the same colour at both ends |
| A path refused outside the folder | The read or write root | Open and save inside the folder you were given |
