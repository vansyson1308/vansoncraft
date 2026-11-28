# ADR 0004: SVG that comes back as it went out

- **Status:** accepted (2026-11-28), for 0.26.0
- **Defect:** VC-11 in `PLAN.md`

## Context

An agent exported a poster to SVG and opened it again:
- the title grew from 348.6 to 450.8 pt wide, and the subtitle from 267.6 to 302.4 pt;
- 160 objects came back as 702;
- the document's units became pixels.

The causes:
1. **Faces.** The export writes the typographic family and a CSS weight/slant
   (`font-family="Sitka, sans-serif" font-weight="bold"`) and drops the face's own style name
   ("Banner Bold"). The import takes the first family, makes a generic style name ("Bold"), and
   the font database picks the first face of that weight and slant, ignoring optical size (Small,
   Text, Subheading, Heading, Display, Banner).
2. **Structure.**
   - The import makes every `<path>` with several subpaths a compound path with one child per
     subpath, even when it was one path with several subpaths.
   - Type with an object-level fill or stroke is written as a group of glyph outlines plus the
     `<text>`, and comes back as a group, a compound path and the text.
   - An appearance with several fills or strokes is written as one element per item.
3. **Units.** The root's `width`/`height` are unitless (or absent when responsive), and an SVG
   without units opens in pixels.

## Decision

VansonCraft already writes private `data-vc-*` attributes in every export (`data-vc-layer`,
`data-vc-midpoint`, `data-vc-blend`). It adds these:

| Attribute | On | Says | Import |
|---|---|---|---|
| `data-vc-family`, `data-vc-style` | `<text>`, and a `<tspan>` in another face | the run's family and face style as stored (`Sitka`, `Banner Bold`) | used while the element still asks for that face: its `font-family` names the family and its weight and slant are those the style was written with. A font, weight or slant changed elsewhere wins |
| `data-vc-psname` | same | the face's PostScript name | for other readers |
| `data-vc-kind="compound"` | a compound path's `<path>`, or the group a compound path with several fills or strokes is written as | it is a compound path | the paths there come back as compound paths |
| `data-vc-kind="type"` | the group of type's glyph outlines (outlined type, or type with an object-level fill) | glyph outlines | the paths there come back as compound paths, as before |
| `data-vc-units` | `<svg>` | the document's units (`millimeters`, …) | the document opens in them; the file is VansonCraft's own, and its other `<path>`s of several subpaths come back as one path each |

- `font-family` lists, in order:
  - the face's legacy family when it differs from the typographic one (`'Sitka Banner'`);
  - then the typographic family;
  - then the generic family of the face's class, as before.

  So other readers find the right optical size too. The legacy family and the PostScript name
  are written only when the font database has that very face: a face standing in for a missing
  family or style is never named, or other readers, and VansonCraft reopening the file, would
  set the type in the stand-in.
- Without the attributes (an SVG from elsewhere), the first family of `font-family`, when it is
  a legacy family name, is read as its face (`'Sitka Banner'` with `Bold` → `Sitka` /
  `Banner Bold`). Otherwise type keeps the first family (reported missing when it is) and the
  style its weight and slant name, as before.
- **`clean: true`**, the SVG export's new option, leaves out every `data-vc-*` attribute (and
  `data-vansoncraft-mask`), for a file meant only for other readers. They are taken out of start
  tags only: text, comments and other attributes' values stay whatever they hold. Reopened, the
  file comes back as an SVG from elsewhere does. `clean` and `preserveEditing` are refused
  together: `clean` would drop the editing data.
- The full native document inside the SVG (`preserveEditing`) is unchanged: opt-in on Save As,
  absent from Export As.

## Not covered yet

Type with an object-level fill or stroke is written as a group of its glyph outlines and the
`<text>`, and an appearance with several fills or strokes as one element per item. Reopened,
these come back as a group with their parts, which keeps their look but not their structure.
`docs/gaps.md` lists it. An SVG Tiny 1.2 file leaves out `font-variation-settings`, so type with
a `wght` setting reopens in the style of that weight. A file that must keep them is saved with Preserve Editing (`preserveEditing`), or
as `.vansoncraft`, PDF or `.ai`, which carry the native document.

## Consequences

- An SVG exported by VansonCraft reopens with the same faces, units, paths and compound paths,
  except for what "Not covered yet" lists. A face is kept even where its font isn't installed:
  the file names it.
- Other applications ignore `data-*` attributes. Browsers draw the same file as before, and the
  `font-family` list finds the optical size where the font has one.

## Tests

`crates/engine/tests/svg_roundtrip.rs`, its own process: an optical-size family is built in the
test from bundled fonts, with only its `name` table replaced (no font file committed). It checks:
- a `Banner Bold` run keeps its face and width within 0.5 pt;
- an SVG from elsewhere naming `'Testka Banner'` finds `Banner Bold`;
- a path of two subpaths and a compound path keep their kinds and count, and the units are kept;
- `clean` writes no `data-vc-*`.

The same file checks that a document saved as `.vansoncraft` in each version 1 to 4, then
exported to SVG and reopened, keeps its kinds, units and face, and that PDF and `.ai` files do.

It also checks that a `<tspan>` in another face keeps it, that a font or weight changed by
another application wins, that `clean` keeps user `data-*` attributes and text that mentions
` data-vc-`, that a missing font's stand-in is not named, and that a compound path with two fills
and type with an object-level fill come back with their compound paths.

`crates/svg/tests/it/font_weights.rs`: a style the family doesn't have keeps its name in
VansonCraft's SVG and its weight in a clean one.
