# Drawing from intentions

For a picture of things, people or places, say what is in it. The engine knows how the things are built, how they
stand, bend, balance, touch and take light, and lays them down as editable vector shapes. You decide what the picture
is about; it works out where the lines go.

## The shortest way there

1. `draw_scene {things, light?, brief?}`. Use words and relationships: `"on"`, `"in"`, `"near"`, `"holds"`, `"along"`.
   No coordinates. Leave out every setting you have no reason for.
2. Look at the picture in the reply. Say to yourself what is seen first, who is there and what they are doing.
3. If one thing is wrong, `scene_help {problem: "…"}` in your own words. It answers with changes.
4. `revise_scene {changes, why, try: true}` shows before and after. Keep it by sending it again without `try`.
5. Stop when the picture says what it should. More passes do not make it better by themselves.
6. `save_file` and `export {format: "svg"}`.

## Before you settle: three small versions

`scene_help {explore: "composition"}` puts versions side by side in three tones; `{explore: "gesture"}` does it for the
pose. Choose on this sheet, not after the detail is in.

## What to decide yourself

- What the picture is about, in one sentence (`brief`). What was left out on purpose.
- What is seen first. Give it `emphasis`, or take emphasis from the rest.
- Who feels what: `mood`. Let the body say it. No tears, no words, no symbols unless you were asked for them.
- One light. The hour (`light: "dusk"`) sets direction, colour and shadow together.

## Revising

- A path is `thing.setting`: `robot.mood`, `vase.height`. One of several: `flowers.2.age`, `flowers.leftmost.age`.
- The reply says why each part changed. If something changed that should not have, go back with `{back: n}`.
- Shapes the person changed by hand stay theirs (`keptByHand`). `art.resolve` settles it when they want it redrawn, or
  want it left alone for good. Never draw the scene again under another name to get round it.

## What it can't do

- It knows the kinds that `scene_help {}` lists. For another, it says so: use `{"kind": "solid", "stands": "piano"}` for
  the right mass, perspective, light and shadow, then finish it with `draw_path`; or draw it whole that way.
- Figures are simple. There are no detailed hands, no close-up faces, and no likeness of a real person.
- The critique measures balance, contact, contrast, overlap and order of attention. It cannot tell whether the picture
  moves anyone, and it does not pretend to: it ends with questions for someone who is looking.
- A logo or a technical drawing needs `{"kind": "mark"}` or the shape tools, and no humanising at all.
