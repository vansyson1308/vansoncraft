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
| `data-vc-family`, `data-vc-style` | `<text>`, and a `<tspan>` in another face | the run's family and face style as stored (`Sitka`, `Banner Bold`) | used when the element's `font-family` still names that family (an edit elsewhere that changed the font wins) |
| `data-vc-psname` | same | the face's PostScript name, when the face is installed | for other readers |
| `data-vc-kind="compound"` | a compound path's `<path>` | it is a compound path | a `<path>` of several subpaths in a VansonCraft SVG without it comes back as one path |
| `data-vc-units` | `<svg>` | the document's units (`millimeters`, …) | the document opens in them; the file is VansonCraft's own |

- `font-family` lists, in order:
  - the face's legacy family when it differs from the typographic one (`'Sitka Banner'`);
  - then the typographic family;
  - then the generic family of the face's class, as before.

  So other readers find the right optical size too.
- Without the attributes (an SVG from elsewhere), a legacy family name in `font-family`, met before
  any family named as itself, is read as its face (`'Sitka Banner'` with `Bold` →
  `Sitka` / `Banner Bold`). Otherwise type keeps the first family and the style its weight and
  slant name, as before.
- **`clean: true`**, the SVG export's new option, leaves out every `data-vc-*` attribute and the
  editing data, for a file meant only for other readers. Reopened, it comes back as an SVG from
  elsewhere does.
- The full native document inside the SVG (`preserveEditing`) is unchanged: opt-in on Save As,
  absent from Export As.

## Not covered yet

Type with an object-level fill or stroke is written as a group of its glyph outlines and the
`<text>`, and an appearance with several fills or strokes as one element per item. Reopened,
these come back as a group with their parts, which keeps their look but not their structure.
`docs/gaps.md` lists it. A file that must keep them is saved with Preserve Editing (`preserveEditing`), or
as `.vansoncraft`, PDF or `.ai`, which carry the native document.

## Consequences

- An SVG exported by VansonCraft reopens with the same faces, path and compound path count and
  units.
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

`crates/svg/tests/it/font_weights.rs`: a style the family doesn't have keeps its name in
VansonCraft's SVG and its weight in a clean one.
