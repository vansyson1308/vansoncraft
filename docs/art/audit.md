# Audit: what made good pictures depend on a strong model

> **Status:** audit of commit `95f081a2` (0.26.0), 2026-12-22, by reading the code and by drawing through the MCP
> server.

## What was good and was kept

| Strength | Where | What was built on it |
|---|---|---|
| Everything is a command, reached from the app, the CLI and MCP | `crates/engine/src/cmd` | eleven more commands, no second engine |
| Unlimited undo by structural sharing | `engine` history | a scene, or a revision of one, is one step |
| Editable width profiles, gradients, blend modes, clipping | `doc`, `render` | the shapes scenes are made of |
| Booleans and offsets | `pathops` | shade shapes cut from the form they lie on |
| Study commands: values, balance, lines, block-in, hatching | `study.*` | still the way to measure and to draw by hand; `study.hatch` gained `bend` |
| Method notes after Harold Speed, as resources and prompts | `crates/mcp/src/method` | one more topic, `scenes` |
| Structured hints for failed calls, `find_command`, `howto` | `crates/mcp` | synonyms and a tested recipe for scenes |
| Headless and desktop servers, file roots, `expect_document` | `crates/mcp` | the new tools follow the same rules |

Nothing was removed or renamed. The example files of [examples/speed](../../examples/speed/README.md) are unchanged.

## Why results depended on the model

Checked against drawings made through the server (round 1 of [benchmark.md](benchmark.md)):

1. **The model did the geometry.** `draw_path` takes coordinates, so perspective, contact, symmetry of a turned form and
   where a shadow falls were worked out in text. A small model left a band of bare background across the picture, a
   head beside its body and an umbrella over nobody.
2. **Relationships were not kept.** A stem and its flower were two paths. Moving one left the other.
3. **Advice was prose.** The method notes say what to look for, not which command would change it here.
4. **Revision meant redrawing.** "Make the flower older" had no object to act on. A model rebuilt it by hand and changed
   its neighbours.
5. **Nothing remembered the intent.** A second session saw shapes, not a vase.
6. **Checking needed an eye.** The studies measure tone and line, not "she would fall over".
7. **Ownership was unknown.** An agent could not tell a person's own change from its earlier work.
8. **There are many tools.** Hundreds of commands, and no short path from "draw me this" to a picture.

## What each became

| Cause | Answer |
|---|---|
| 1, 2 | things built in space in front of one camera and one light, related by `on`, `in`, `near`, `holds` |
| 3 | lessons that come with changes for the scene at hand (`art.advise`) |
| 4, 5 | the scene is kept with the document; a change is a path and a value (`art.revise`) |
| 6 | checks with evidence in every reply, and `art.critique` |
| 7 | three-way merge of drawn, present and wanted; `art.status`, `art.resolve` |
| 8 | three MCP tools listed first: `draw_scene`, `revise_scene`, `scene_help` |
