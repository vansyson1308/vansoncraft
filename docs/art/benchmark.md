# Benchmark: the same brief, with and without the scene tools

> **Status:** two small rounds, 2026-12-22. One run per cell. No person has judged the pictures.

## What was asked

Two briefs, each with one local revision, on 1200 × 1000 points:

1. *Early evening. A child stands under an old tree bent by years of wind, holding a red umbrella, looking for their
   lost cat. The cat sits a little way off and the child has not seen it yet.* Revision: *Make the child look more
   tired, and keep everything else the same.*
2. *First light on a quiet morning. An old woman sits on a chair beside a window with a cup of tea, and a cat sits on
   the floor looking up at her.* Revision: *Make it evening, and let the woman look tired.*

The engine was improved after round 1 with brief 1 in view, so brief 1 is a **tuned** brief. Brief 2 was written
afterwards and is **held out**: nothing was changed for it before these runs. A cup of tea is on purpose something the
engine cannot draw.

Agents of three sizes from one model family (small, medium, strong) got only the brief, an MCP connection to a headless
server and one condition:

| | Tools | Guidance |
|---|---|---|
| A | everything but the scene tools | none |
| B | as A | seven lines of drawing advice: one idea, whole before part, weight, one light, depth, palette, look and fix |
| C | everything | round 1: one line that the scene tools exist; round 2: none, the server's own descriptions had to do |
| D | everything | the advice of B, `vansoncraft://method/scenes`, and told to compare small versions, look, critique and revise |

## What came out

Calls and characters are of tool calls, without listing tools. "Sent" is what the model had to write as arguments.

| Brief | Model | Condition | Calls | Errors | Sent (characters) |
|---|---|---|---:|---:|---:|
| 1, round 1 | small | A | 37 | 2 | 5,296 |
| 1, round 1 | small | B | 18 | 2 | 33,965 |
| 1, round 1 | small | C | 10 | 1 | 2,054 |
| 1, round 1 | small | D | 15 | 0 | 2,133 |
| 1, round 1 | medium | A | 29 | 1 | 16,811 |
| 1, round 1 | medium | C | 20 | 0 | 2,538 |
| 1, round 1 | strong | A | 58 | 2 | 1,311,489 |
| 1, round 1 | strong | C | 36 | 0 | 4,943 |
| 1, round 2 | small | C | 9 | 1 | 1,924 |
| 1, round 2 | medium | C | 17 | 0 | 1,549 |
| 2, held out | small | A | 15 | 0 | 7,051 |
| 2, held out | small | C | 28 | 4 | 3,470 |
| 2, held out | medium | A | 41 | 1 | 20,311 |
| 2, held out | medium | C | 42 | 1 | 9,433 |

The strong model in A wrote a program that computed its coordinates.

Two reviewers (a strong and a medium model, not people) then saw only the first pictures, in mixed order, without being
told what made them: for C the newest run of each model, and not D or the round 1 runs that round 2 repeated. They scored drawing, light, story and finish from 1 to 10. The table has the mean of the four, one
number per reviewer.

| Brief 1 | Reviewer 1 | Reviewer 2 | | Brief 2 (held out) | Reviewer 1 | Reviewer 2 |
|---|---:|---:|---|---|---:|---:|
| strong, A | 8.8 | 8.0 | | medium, A | 8.3 | 8.3 |
| medium, A | 7.8 | 7.3 | | medium, C | 5.3 | 5.8 |
| small, C (round 2) | 5.5 | 5.3 | | small, C | 4.0 | 5.3 |
| medium, C (round 2) | 5.5 | 5.0 | | small, A | 1.5 | 2.3 |
| strong, C (round 1) | 4.3 | 4.3 | | | | |
| small, B | 2.0 | 2.8 | | | | |
| small, A | 1.3 | 1.8 | | | | |

## What it says

- **For a small model the tools make the difference between a broken picture and a whole one.** Without them heads and
  ears floated, a figure had no legs, a black band stood for the ground. With them bodies held together, things touched
  and the light agreed, on the held-out brief too. Advice without tools (B) helped much less.
- **For a medium or strong model, drawing freehand gave better pictures than the scene tools**, on both briefs and for
  both reviewers. The engine's people are plain, and its scenes emptier than what these models draw themselves. Those
  models should use the scene tools for structure, light and revision, and draw what matters most by hand, or not use
  them at all. The tools don't hold them back: every low-level command is still there.
- **It takes far less to say.** In A the models wrote 2 to 265 times as many characters of arguments as in C.
- **The size of the model still shows with the tools.** The small model left out the tea it had no tool for (its
  hand-drawn cup did not show); the medium one drew a cup and put it in the hand.

## What it found, and what changed

| Found | Change |
|---|---|
| Another hour moved a window nobody had placed, once out of the picture | the window stays where it was put when the light changes (test: `another_hour_leaves_the_window_where_it_is`) |
| `"age": "old"`, `"hair": "grey"`, `"bend"` on a tree were refused | understood |
| The cat stood on the child | things without a place find a free spot that hides nothing else |
| "Tired" hardly showed | a pose for it, heavier lids, dropped shoulders |
| `light` was a closed list for strict clients | any word is allowed, the known ones are examples |

The first, second and last changes came after the held-out runs. They have not been benchmarked.

## What this isn't

One run per cell can't separate the condition from luck. The reviewers are models from the family that drew, which may
favour its own habits. The briefs suit the kinds the engine knows; a brief about a helicopter would say something else.
No person has compared the pictures, so nothing here says which ones people like. To repeat it: start
`vansoncraft-cli mcp --headless`, give the briefs above to an agent, and for A and B leave `draw_scene`, `revise_scene`,
`scene_help` and `art.*` out of what it may call.
