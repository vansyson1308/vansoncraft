//! Embroidery machine files (`vansoncraft_cad::embroidery`): `document.export` and Export As in the
//! formats of [`FILES`] (one design of an artboard, or one per artboard with Use Artboards), with
//! the options parsed from the params, and `document.stitchPreview`, which draws the stitches on a
//! layer of their own.

use serde::Deserialize;
use serde_json::{Value, json};
use vansoncraft_cad::embroidery::{Embroidery, EmbroideryOptions, FABRICS, Format as Machine, MAX_THREADS, WIDTH_RANGE, fabric, stitch};
use vansoncraft_color::{Color, Paint};
use vansoncraft_doc::{Appearance, Document, Node, NodeId, NodeKind};
use vansoncraft_geom::{BezPath, PathData, Rect};

use super::super::{Result, bad, number_or, text_param};
use super::{ArtboardPick, Encoded, Format, FormatOption};
use crate::Session;

/// The formats written, by id.
const FILES: [(&str, Machine); 6] =
    [("dst", Machine::Dst), ("pes", Machine::Pes), ("jef", Machine::Jef), ("exp", Machine::Exp), ("vp3", Machine::Vp3), ("xxx", Machine::Xxx)];
/// The most threads a design may be asked to use.
const THREADS_LIMIT: f64 = 64.0;
/// The layer [`preview`] draws on.
const PREVIEW_LAYER: &str = "Stitch Preview";
/// How wide a thread is drawn, mm.
const THREAD_MM: f64 = 0.35;

const STITCH_WIDTH: FormatOption = FormatOption {
    name: "stitchWidth",
    ty: "number",
    default: "null",
    description: "the width of the sewn art in millimeters (5 to 1000), its height in proportion; null: its size in the document",
};
const FABRIC: FormatOption = FormatOption {
    name: "fabric",
    ty: "string",
    default: "\"woven\"",
    description: "the material sewn on, which sets the density, the underlay and the pull compensation: woven, pique, jersey, fleece, towel, denim, leather, cap or silk",
};
const FABRIC_COLOR: FormatOption = FormatOption {
    name: "fabricColor",
    ty: "string",
    default: "null",
    description: "the fabric's own color as \"#rrggbb\": art in that color isn't sewn and leaves the fabric bare, also where it covers other art; null: all the art is sewn",
};
const THREADS: FormatOption = FormatOption {
    name: "maxThreads",
    ty: "integer",
    default: "15",
    description: "the most thread colors (1 to 64): past it the closest colors are joined, with a warning",
};

/// Is `id` one of the embroidery formats?
pub fn is_embroidery(id: &str) -> bool {
    FILES.iter().any(|(f, _)| *f == id)
}

/// The options `document.formats` lists for an embroidery format.
pub(super) const OPTIONS: &[FormatOption] =
    &[super::ARTBOARD, super::ARTBOARDS, super::RANGE, super::USE_ARTBOARDS, STITCH_WIDTH, FABRIC, FABRIC_COLOR, THREADS];

/// The embroidery options in `p` (the region is set per design).
fn parse(p: &Value, c: &str) -> Result<EmbroideryOptions> {
    let mut o = EmbroideryOptions::default();
    if p.get("stitchWidth").is_some_and(|v| !v.is_null()) {
        let (key, w) = ("stitchWidth", number_or(p, "stitchWidth", 0.0, c)?);
        if !WIDTH_RANGE.contains(&w) {
            return Err(bad(c, format!("`{key}` must be from {} to {} mm (got {w})", WIDTH_RANGE.start(), WIDTH_RANGE.end())));
        }
        o.width = Some(w);
    }
    if let Some(id) = text_param(p, "fabric", c)? {
        let key = "fabric";
        o.fabric = fabric(id).ok_or_else(|| bad(c, format!("`{key}` must be one of {}", FABRICS.map(|f| f.0).join(", "))))?;
    }
    if let Some(v) = p.get("fabricColor").filter(|v| !v.is_null()) {
        o.fabric_color = Some(super::hpgl::hex(v).ok_or_else(|| bad(c, "`fabricColor` must be a #rrggbb color"))?);
    }
    let threads = number_or(p, "maxThreads", MAX_THREADS as f64, c)?;
    if threads.fract() != 0.0 || !(1.0..=THREADS_LIMIT).contains(&threads) {
        let key = "maxThreads";
        return Err(bad(c, format!("`{key}` must be a whole number from 1 to {THREADS_LIMIT} (got {threads})")));
    }
    o.max_threads = threads as usize;
    Ok(o)
}

/// Check the embroidery options in `p` without exporting (dialogs keep themselves open on an error).
pub fn check(p: &Value) -> std::result::Result<(), String> {
    parse(p, "document.export").map(|_| ()).map_err(|e| e.to_string())
}

/// The artboards an export or a preview covers.
fn boards(doc: &Document, pick: &ArtboardPick, all: bool, c: &str) -> Result<Vec<(usize, Rect)>> {
    let n = doc.artboards.len();
    let picked =
        if all { pick.resolve(n).map_err(|e| bad(c, e))?.unwrap_or_else(|| (0..n).collect()) } else { vec![pick.one(n).map_err(|e| bad(c, e))?] };
    picked.into_iter().map(|b| doc.artboards.get(b).map(|a| (b, a.rect)).ok_or_else(|| bad(c, format!("no artboard {}", b + 1)))).collect()
}

/// Encode `doc` as embroidery files in format `f`: a design of the chosen artboard (default the
/// first), or with `use_artboards` one per chosen artboard that has art (default all). Each design's
/// stitches, colors, size and time come first among the warnings, since they decide whether it can
/// be sewn.
pub(super) fn encode(doc: &Document, f: &Format, p: &Value, use_artboards: Option<bool>) -> Result<Encoded> {
    const C: &str = "document.export";
    let (_, machine) = FILES.into_iter().find(|(id, _)| *id == f.id).ok_or_else(|| bad(C, "not an embroidery format"))?;
    let mut opts = parse(p, C)?;
    if let Some(path) = p.get("path").and_then(Value::as_str) {
        opts.name = super::file_stem(path);
    }
    let pick: ArtboardPick = super::encode::options(f, p)?;
    let all = use_artboards == Some(true);
    let picked = boards(doc, &pick, all, C)?;
    let several = picked.len() > 1;
    let mut enc = Encoded::default();
    let mut regions = vec![];
    let mut refused = None;
    for (b, region) in picked {
        opts.region = region;
        let sewn = match stitch(doc, &opts) {
            Ok(sewn) => sewn,
            Err(e) if several => {
                enc.warnings.push(format!("artboard {}: {e}", b + 1));
                refused.get_or_insert(e);
                continue;
            }
            Err(e) => return Err(bad(C, e)),
        };
        enc.files.push((Some(b), sewn.file(machine).map_err(|e| bad(C, e))?));
        regions.push(region);
        let summary = sewn.summary();
        enc.warnings.push(if several { format!("artboard {}: {summary}", b + 1) } else { summary });
        for w in sewn.warnings {
            if !enc.warnings.contains(&w) {
                enc.warnings.push(w);
            }
        }
    }
    if enc.files.is_empty() {
        return Err(bad(C, refused.unwrap_or_else(|| "the document has no artboard".into())));
    }
    enc.warnings.extend(crate::cmd::fonts::export_overflow_warning(doc, &doc.layers, Some(&regions)));
    Ok(enc)
}

/// The areas an export with `p`'s artboard choice sews, a design each: the bounds of the visible art
/// with `useArtboards: false`, every chosen artboard with `true`, else one artboard.
fn preview_regions(doc: &Document, p: &Value, c: &str) -> Result<Vec<Rect>> {
    let all = match p.get("useArtboards") {
        None | Some(Value::Null) => false,
        Some(Value::Bool(true)) => true,
        Some(Value::Bool(false)) => {
            let art = vansoncraft_render::encode::art_bounds(doc);
            return Ok(vec![art.ok_or_else(|| bad(c, "nothing to sew: the document has no visible art"))?]);
        }
        Some(v) => return Err(bad(c, format!("useArtboards must be true or false, not {v}"))),
    };
    let pick = ArtboardPick::deserialize(p).map_err(|e| bad(c, e.to_string()))?;
    Ok(boards(doc, &pick, all, c)?.into_iter().map(|(_, r)| r).collect())
}

/// `document.stitchPreview`: draws the stitches an embroidery export would sew as thread-wide lines
/// where they lie on the art, on a locked, non-printing layer, which a later preview redraws.
pub(super) fn preview(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "document.stitchPreview";
    let mut opts = parse(p, C)?;
    let sewn = {
        let doc = &s.doc()?.doc;
        let doc = &*doc.without_edit_modes();
        // The first design an export writes: artboards without art give none.
        let (mut sewn, mut refused) = (None, None);
        for region in preview_regions(doc, p, C)? {
            opts.region = region;
            match stitch(doc, &opts) {
                Ok(s) => {
                    sewn = Some(s);
                    break;
                }
                Err(e) => refused = refused.or(Some(e)),
            }
        }
        sewn.ok_or_else(|| bad(C, refused.unwrap_or_else(|| "the document has no artboard".into())))?
    };
    let layer = s.edit("Stitch Preview", |d, _| draw(d, &sewn))?;
    Ok(json!({
        "layer": layer.0,
        "stitches": sewn.stitches,
        "threads": sewn.threads.iter().map(|[r, g, b]| format!("#{r:02x}{g:02x}{b:02x}")).collect::<Vec<_>>(),
        "trims": sewn.trims,
        "width": (sewn.width_mm * 10.0).round() / 10.0,
        "height": (sewn.height_mm * 10.0).round() / 10.0,
        "seconds": sewn.seconds.round(),
        "threadMeters": (sewn.thread_m * 10.0).round() / 10.0,
        "warnings": sewn.warnings,
    }))
}

/// Draws `sewn` on the preview layer, one open path per thread in sewing order.
fn draw(d: &mut Document, sewn: &Embroidery) -> Result<NodeId> {
    let width = THREAD_MM / sewn.mm_per_point();
    let mut paths = vec![];
    for t in sewn.lines() {
        let mut bp = BezPath::new();
        for line in &t.lines {
            for (i, p) in line.iter().enumerate() {
                if i == 0 {
                    bp.move_to(*p);
                } else {
                    bp.line_to(*p);
                }
            }
        }
        if bp.elements().is_empty() {
            continue;
        }
        let [r, g, b] = t.rgb;
        let mut n = Node::path(d.alloc_id(), PathData::from_bezpath(&bp), Appearance::basic(Paint::None, Paint::solid(Color::rgb8(r, g, b)), width));
        n.name = Some(format!("#{r:02x}{g:02x}{b:02x}"));
        paths.push(n);
    }
    let drawn = d.layers.iter().find(|l| l.name.as_deref() == Some(PREVIEW_LAYER)).map(|l| l.id);
    let layer = drawn.unwrap_or_else(|| d.add_layer(Some(PREVIEW_LAYER)));
    let n = d.node_mut(layer).ok_or(crate::EngineError::NoNode(layer))?;
    n.locked = true;
    n.visible = true;
    if let NodeKind::Layer { printable, children, .. } = &mut n.kind {
        *printable = false;
        children.clear();
    }
    for (i, n) in paths.into_iter().enumerate() {
        d.insert(Some(layer), i, n)?;
    }
    Ok(layer)
}
