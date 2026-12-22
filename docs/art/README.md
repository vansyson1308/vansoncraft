# Drawing from intentions

> **Status:** first release of this work, 2026-12-22.

Say what is in a picture and how it relates. VansonCraft works out how the things are built, how they stand, bend,
balance, touch and take light, and lays them down as ordinary editable vector shapes. Later you change one thing in
words, and only that thing is redrawn. What a person drew or moved by hand stays theirs.

It is for people who have never drawn, and for AI models that draw badly when they have to work out coordinates. The
drawing knowledge is in the engine, in Rust: no model, service or download is involved, and the same scene with the
same seed gives the same picture.

| Document | What it holds |
|---|---|
| this page | how to use it, the commands, the scene, the design, what it can't do |
| [audit.md](audit.md) | what was there before, what made good pictures depend on a strong model, what was kept |
| [research.md](research.md) | sources behind each direction, what was tried, what was left out |
| [benchmark.md](benchmark.md) | the same brief given to three sizes of model, with and without these tools |
| [examples/scenes](../../examples/scenes/README.md) | the pictures, their scenes and their revisions |

## For someone who has never drawn

1. Connect an AI assistant to VansonCraft ([mcp.md](../mcp.md)) and say what you see in your head: "a vase of
   wildflowers on a wooden table by a window, late afternoon".
2. Look at the picture. Say what is wrong in your own words, in English or Vietnamese: "the flower on the left should
   feel heavier and older". Only that flower changes.
3. Change anything by hand. Every petal, leaf and shadow is a shape you can select. Your changes are kept.
4. Ask *why* when you want to learn: the reply to a problem gives the principle behind it, when it does not apply and
   what to look at.
5. Save the file, and export SVG or PNG.

Three ways of working, all with the same commands: **create for me** (say the picture, accept what comes), **create
with me** (compare small versions first, change one thing at a time), **teach me** (ask about a problem, look at the
construction, try it, see before and after).

## The commands

| Command | MCP tool | What it does |
|---|---|---|
| `art.draw` | `draw_scene` | draws a scene as editable shapes, one undo step |
| `art.revise` | `revise_scene` | changes some things and leaves the rest; `try: true` only shows; `back: n` goes back |
| `art.capabilities` | `scene_help {}` / `{kind}` / `{part}` | what can be drawn, with every setting, its range and its default |
| `art.explore` | `scene_help {explore}` | several compositions, gestures, lights, palettes, styles or views on one sheet |
| `art.look` | `scene_help {stage}` | the picture, or one stage of it: gesture, silhouette, construction, shapes, values |
| `art.critique` | `scene_help {critique}` | what can be measured, each problem with evidence and changes to try |
| `art.advise` | `scene_help {problem}` | a problem in plain words becomes a principle and changes for this scene |
| `art.status` | `scene_help {status}` | the scene, what is protected, what was changed by hand, the revisions |
| `art.resolve` | `run_command` | settles who owns a part: `redraw`, `mine`, or `forget` the scene |
| `art.construct` | `run_command` | axes, ellipses, joints and lines of action on a template layer that exports leave out |
| `art.stroke` | `run_command` | gives strokes varied weight as an editable width profile; the paths don't move |

They run in the desktop app (command palette, control channel), the CLI and MCP. Every reply names useful next steps,
and a mistake names what was meant.

## A scene

```json
{"things": ["wall", "window", "table",
            {"kind": "vase", "on": "table"},
            {"kind": "bouquet", "id": "flowers", "in": "vase", "count": 7}],
 "light": "lateAfternoon", "size": [1000, 1200]}
```

- **Things** are words, or words with settings. Relations place them: `on`, `in`, `near`, `holds`, `along`, `looksAt`.
  Positions in centimetres (`x`, `y`, `z`) exist and are seldom needed.
- **Kinds:** vase, bouquet, petals, table, wall, window, door, bench, chair, figure (robot, child, man, woman…), cat,
  boat, umbrella, bag, tree, land, rain, solid, mark.
- **Light** is an hour or a weather. It sets direction, colour, shadow and air together.
- **Style** is `narrative` (tone), `ink` (line and hatching that runs round the form) or `minimal` (flat shapes). They
  differ in construction and marks, not in a filter.
- **A partial scene is fine.** A window implies a wall, an umbrella someone holds is over them, a tree stands on land.
- **Plain words work:** `"bent": true` on a tree, `"color": "red"`, `"feeling": "buồn"`.

A change is a path and a value: `robot.mood`, `flowers.leftmost.age`, `boat.emphasis`, `light`, `style.detail`,
`things.+` to add, `null` to remove.

## How it works

```
words → scene → placing → construction → light and shadow → shapes → document
                                                      ↘ checks, critique, advice ↗
```

- `crates/art` (layer L2) holds the knowledge. It knows nothing of documents or commands: a scene goes in, named
  groups of vector pieces and notes come out. Things are built in centimetres in front of a camera, so perspective,
  contact, occlusion and cast shadow agree with each other.
- Variation comes from stable names, not from a running random sequence: the third flower keeps its character when the
  second is removed.
- Nothing is roughened to look human. Differences have causes: weight, age, wind, light, which leg carries the body.
- The scene is stored with the drawing in the native file. A revision compiles it again and merges
  three versions: what was drawn, what stands there now, what would be drawn. Equal parts are not touched; parts a
  person changed are kept, or redrawn where they were moved to; both-changed parts are reported.
- What counts as changed by hand: a shape, a look, a lock, a name, a mask, a note, a move to another layer, a deletion.
  It is remembered while the thing is out of the picture, so taking a flower away and bringing it back finds it as it
  was left. A locked layer protects everything on it. `art.resolve` with `redraw` is the way to give a part back.
- What runs over the edge of the picture is hidden by an ordinary clipping path on the scene's layer, first in it and
  named "Page". Release it like any other to see, or print, beyond the edge.
- `crates/engine/src/cmd/art.rs` is the command layer: one undo step each, bounded pictures in replies.

## Vietnamese

These are understood by `scene_help {problem}` and tested:

| Said | What it changes |
|---|---|
| Nhân vật này trông cứng quá. | the gesture: weight on one leg, a turned head |
| Cho chú robot có cảm giác đang đợi một ai đó. | the pose waits, and the empty place stays empty |
| Đừng vẽ thêm nước mắt, hãy thể hiện bằng dáng ngồi. | posture, no symbols |
| Tôi muốn cái cây này có cảm giác đã sống ở đây hàng trăm năm. | age, girth, roots |
| Giữ nguyên nhân vật nhưng đổi góc nhìn. | only the camera |
| Cho bức tranh bớt hoàn hảo và gần gũi hơn. | natural variation, not roughness |
| Đơn giản hóa nhưng đừng làm mất cảm xúc. | less detail away from the focus |
| Đừng sửa những phần tôi vừa tự vẽ. | what is yours is listed and protected |

## Cost

Measured 2026-12-22 over MCP with a development build on an idle four-core cloud machine, no graphics card. A release
build was not measured.

| Scene | Draw | Draw and send the picture | Critique | Reply (characters, picture aside) |
|---|---|---|---|---|
| a mark | 6 ms | 0.3 s | 0.2 s | 700 |
| a chair | 0.06 s | 0.3 s | 0.2 s | 850 |
| the vase, about 550 shapes | 0.27 s | 0.5 s | 0.3 s | 1,200 |
| two people under an umbrella | 0.4 s | 0.6 s | 0.4 s | 1,500 |
| an old tree on a coast | 1.3 s | 1.6 s | 0.8 s | 1,000 |

Changing one flower of the vase takes 0.8 to 1 s (the scene is worked out before and after, to say what follows from the
change), another light 0.7 s, about 1.1 s with the before and after picture.

## What it can't do

- It draws the kinds listed above. For another thing it says so, and offers `solid` (the right mass, perspective, light
  and shadow, to finish with the drawing tools). It does not guess.
- Figures are simple storybook figures. No detailed hands, no close-up faces, no likeness of a real person, no
  crowds. A cat crouches or sits, no more.
- The critique measures balance, contact, contrast, overlap and the order of attention. It does not know whether a
  picture is beautiful or moving, and ends with questions for someone who is looking.
- Good freehand work by a strong model, or a person, can be richer than these scenes: see
  [benchmark.md](benchmark.md). The tools give a sound picture to start from, not a ceiling.
- Reflections are vertical mirror shapes; shadows are cast on one ground, one table and the back wall; there is no
  bounced light between things beyond a tint near the ground.
