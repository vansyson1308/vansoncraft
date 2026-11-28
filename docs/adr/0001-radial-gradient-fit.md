# ADR 0001: Radial gradients that fit the ellipse of their object

- **Status:** accepted (2026-11-28), for 0.26.0
- **Defect:** VC-08 in `PLAN.md`

## Context

In the 0.25.0 trial, an agent gave a 140 × 330 pt ellipse a radial gradient whose last stop had
opacity 0, to draw a soft glow. A hard rim showed at the narrow sides. With no vector given, a
radial gradient is placed by `GradientGeom::fit` (`crates/color/src/gradient.rs`):
- it is centred on the bounds;
- its radius is half the larger side;
- its aspect is 1.

So the ramp reaches its end at the top and bottom, but only 42 % of the way at the sides (measured
3 pt inside the edge: alpha 152/255 at the sides, 5/255 at the top and bottom). Passing `aspect`
alone did not help: the radius stayed half the larger side, so the gradient became an ellipse of
165 × 389 pt.

That placement is fitted afresh each time the object is drawn (`GradientPaint::geom` is `None`).
It is what every existing document, every recorded action and journal, and every call the app
makes relies on.

## Decision

1. **A new placement, `fit`.** `paint.setFill`, `paint.setStroke` and `appearance.setItem` take
   `gradient.fit`; `paint.editGradient` takes `fit`. Its values are `"circle"` and `"ellipse"`.
   - `"circle"` is what a gradient without `fit` gets: the engine's default is unchanged.
   - `"ellipse"` places a radial gradient that has no vector on the ellipse inscribed in the
     bounds (`GradientGeom::fit_ellipse`), when the command runs: centred, with the radius
     reaching the edge along the vector and `aspect` = the other half-side / that one.
2. **Only gradients without a placement are placed.**
   - `paint.editGradient` places one only when the edit makes it radial or sets its `aspect`. An
     edit of the stops or colours alone never places a gradient, so objects of old files keep
     drawing as before when an agent recolours them.
   - A gradient swatch keeps the placement it fits each object with.
   - A gradient given `start`/`end` keeps them.
3. **The vector runs along the box's axis nearest `angle`.** A radial gradient without a focal
   point looks the same at any angle, and only on an axis does its ellipse match the box's (a
   focal point needs `start`/`end`, which `fit` doesn't use).
4. **The placement is pinned, not fitted at each draw.** The geometry is stored as any placed
   gradient's is, so:
   - transforms map it with the object (`GradientGeom::transform` maps the ellipse exactly);
   - the native format, SVG, PDF and EPS need no change;
   - a file that uses it opens in 0.25.0 and draws the same.
5. **MCP tools default to `"ellipse"`.** `crates/mcp/src/backend.rs` › `AgentDefaults` wraps the
   backend of every tool call. It adds `fit: "ellipse"` to:
   - a radial `gradient` without a vector, a `fit` or a swatch (`paint.setFill`, `paint.setStroke`,
     `appearance.setItem`);
   - `paint.editGradient` with `kind: "radial"` or `aspect`;
   - the steps of `command.batch` and `action.batch`.

   It is skipped for a desktop app whose `app.identity` doesn't name `radialFit` in its
   `features` (ADR 0002). An app from before `fit` (0.25.0) would ignore the key anyway and draw
   the circle, since it doesn't check those commands' keys.
6. **The app's own panels keep the circle.** The Gradient panel and the Gradient tool send no
   `fit`.

## Why not change the engine's default?

Changing what a gradient without `fit` draws would change how recorded actions and journals
replay, and what every panel that sends a gradient draws (Swatches, Appearance, Graphic Styles,
Color Guide, Symbols, the eyedropper, the clipboard). Each of them would have to send
`fit: "circle"` to keep its behaviour.

The public help page that might describe the reference application's behaviour could not be read
(it refuses automated access), so this ADR makes no claim about it. The app keeps the behaviour it
has. The difference between the app and the MCP tools is written down in `docs/mcp.md`, and the
agent guide (0.26.0's batch D) repeats it.

## Consequences

- Agents get a soft glow on an ellipse with no extra parameters.
- `doc_inspect` must report the placement, so an agent can see which fit an object has (VC-09).
- New art drawn after the default fill is set to a radial gradient still fits a circle when it is
  drawn. New art takes its paint before it has bounds, from more than ten creation paths; this is
  left for batch C.

## Tests

- `crates/color/src/gradient/tests.rs` › `radial_fit_to_the_ellipse_reaches_its_edge_all_round`.
- `crates/engine/src/tests/radial_fit.rs`:
  - every edge pixel of a 140 × 330 ellipse;
  - the same after a 50 % horizontal scale, a 30° rotation and an artboard scaled with its art;
  - `aspect` without a vector;
  - `editGradient`;
  - stops-only edits;
  - the engine's circle without `fit`.
- `crates/mcp/src/tests/gradient.rs`: the MCP tools' default through `draw_shape`, `command_run`
  and `command_batch`; what the default leaves alone; the version gate.
- The seven files in `examples/` export to PNG byte for byte as on `main` (checked for the pull
  request).
