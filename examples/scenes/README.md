# Pictures from words

Every file here was drawn by VansonCraft through its MCP tools (`draw_scene`, `revise_scene`, `scene_help`), with no
hand edits except where it says so. Sheets are those pictures side by side. How it works and where it stops:
[docs/art](../../docs/art/README.md).

## The vase revisited

*A ceramic vase with a small collection of wildflowers, standing on a wooden table beside a window in the late
afternoon.*

```json
{"things": ["wall", "window", "table", {"kind": "vase", "on": "table"},
            {"kind": "bouquet", "id": "flowers", "in": "vase", "count": 7},
            {"kind": "petals", "on": "table", "count": 2, "color": "#c23a22"}],
 "light": "lateAfternoon"}
```

| File | What it shows |
|---|---|
| [vase.png](vase.png), [vase.svg](vase.svg) | the picture |
| [vase-stages.png](vase-stages.png) | gesture, silhouette, construction, shapes, values, colour |
| [vase-compositions.png](vase-compositions.png), [vase-palettes.png](vase-palettes.png) | what `scene_help {explore}` offers to choose from |
| [vase-left-flower.png](vase-left-flower.png) | *Make the flower on the left feel heavier and older. Let it bend toward the table.* Before and after. |
| [vase-variants.png](vase-variants.png) | other vessels, numbers of flowers, hours, colours and heights of view |
| [vase-changed-by-hand.png](vase-changed-by-hand.png) | drawn; its glaze repainted by hand; the hour changed: the hand-chosen colours stay |
| [vase.vansoncraft](vase.vansoncraft) | the editable file after the revision, with its scene and history |

The revision was `{"flowers.leftmost.age": 0.85, "flowers.leftmost.weight": 2.6, "flowers.leftmost.bend": 0.8}`. It
changed that flower and the shadows on the table. The other 13 parts were not touched: not redrawn the same, but left
alone. The test is `the_flower_on_the_left_grows_old_and_its_neighbours_do_not`.

The first pictures of a vase of flowers made with VansonCraft, drawn call by call with coordinates, are in
[examples/speed](../speed/README.md) and are unchanged.

## The waiting robot

*A small maintenance robot sits alone on a long bench in the rain, waiting for someone who may not come back.* No
text, no tears: the head is down, one hand holds a paper boat, the other lies on the empty place beside it.

| File | What it shows |
|---|---|
| [robot.png](robot.png), [robot.svg](robot.svg), [robot.vansoncraft](robot.vansoncraft) | the picture |
| [robot-gestures.png](robot-gestures.png) | several ways to act it, before choosing one |
| [robot-stages.png](robot-stages.png) | from the line of action to colour |
| [robot-hopeful.png](robot-hopeful.png) | *hopeful instead of defeated*: body, head, arms and what they hold or shade; 10 parts untouched |
| [robot-morning.png](robot-morning.png) | *the same pose, the morning after the rain*: light and rain, not the pose |
| [robot-simpler.png](robot-simpler.png) | *less decorative detail*: 5 parts changed, 13 untouched |
| [robot-boat.png](robot-boat.png) | *the paper boat second in importance*: only the boat |

## Other briefs

Their scenes are in [briefs.json](briefs.json), which the test `every_brief_draws_whole_and_exports_as_vectors` draws.

| File | Brief |
|---|---|
| [wind-tree.png](wind-tree.png) | an old tree shaped by years of wind |
| [heavy-bag.png](heavy-bag.png) | a small person with a bag far too heavy |
| [door.png](door.png) | someone about to knock who doesn't |
| [umbrella.png](umbrella.png) | two under one umbrella; the one who holds it gets wet |
| [chair.png](chair.png) | an old empty chair by a window |
| [cat.png](cat.png) | a cat about to jump |
| [poses.png](poses.png) | one child, five poses |
| [styles.png](styles.png) | one scene as tone, as ink and as flat shapes |
| [mark-orbit.png](mark-orbit.png), [mark-orbit.svg](mark-orbit.svg) | a geometric mark: exact, never made to look hand-drawn |
| [few-words.png](few-words.png) | the least a small model can say: `["child", "tree", "cat"]` at dusk |

A helicopter is not among them. Asked for one, the engine says it doesn't know how one is built, lists what it can
draw and offers a plain solid to start from.
