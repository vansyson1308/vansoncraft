# Changelog

What changed in each VansonCraft release, newest first. Releases and their files are on the
[release page](https://github.com/vansyson1308/vansoncraft/releases); how a release is made is in
[docs/releasing.md](docs/releasing.md).

## 0.26.0 (unreleased)

Agents drawing over MCP make fewer guesses and fewer silent mistakes. The defects come from an agent's trial of 0.25.0,
in which it drew an A4 poster; `PLAN.md` lists each one, with its cause and its test.

### Changed

- **Radial gradients from agents fit their object (VC-08).** Through the MCP tools, a radial gradient without
  `start`/`end` fits the ellipse of each object's bounds: its last stop reaches the edge all round, so a glow that
  fades to opacity 0 has no hard rim on an ellipse. It is the new `fit: "ellipse"` of `paint.setFill`,
  `paint.setStroke`, `appearance.setItem` and `paint.editGradient`. The engine's default, which the app's panels,
  recorded actions and journals keep, is unchanged (`fit: "circle"`). Files are unchanged: the placement is stored as
  any placed gradient's is. ([ADR 0001](docs/adr/0001-radial-gradient-fit.md))
- **Misspelt keys inside parameters are refused (VC-16).** Before, `paint.setFill {gradient: {type: "radial"}}`
  silently drew a linear gradient. The keys of the objects inside parameters are now checked, among them:
  - the gradient of `paint.setFill` and `paint.setStroke`;
  - the anchors of `path.create`;
  - the artboard layout of `file.new`;
  - the others listed in `NESTED_CHECKED`.

  The error names the key's path and the key it may have meant (`gradient.type`: did you mean `gradient.kind`?).
  `paint.setFill` and `paint.setStroke` now check their top-level keys too. A call that sent such a key is refused
  where it used to be mishandled. Recorded actions and journals still play.
  ([ADR 0005](docs/adr/0005-nested-parameter-keys.md))
