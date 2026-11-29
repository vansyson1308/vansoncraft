//! `guide.layout`: construction guides laid out on an artboard in one call: the rule of thirds,
//! the golden section, concentric circles, or a centred frame of a given ratio.
//!
//! Straight guides are ruler guides of the artboard (they run across it only, and move, are copied
//! and are deleted with it, as `guide.add {artboard}` makes them). Ruler guides are only
//! horizontal or vertical lines, so circles and frames are guide paths: paths made into guides, as
//! View › Guides › Make Guides makes them, which the canvas draws in the guide colour and exports
//! and print leave out.

use serde_json::{Value, json};
use vansoncraft_color::Paint;
use vansoncraft_doc::{Appearance, Guide, Node, NodeId, NodeKind};
use vansoncraft_geom::{PathData, Rect, Size, shapes};

use super::super::{CommandSpec, Result, Session, bad, cmd, guide_indexes, has_doc, number_or, text_param};
use crate::DocState;

/// 1/φ, the golden section of a unit length, where φ = (1 + √5)/2 is the golden ratio.
pub(crate) const INV_PHI: f64 = 0.618_033_988_749_894_9;

/// Most circles one `guide.layout {kind: "circles"}` draws.
pub(crate) const MAX_CIRCLES: u64 = 100;

/// The circles `guide.layout {kind: "circles"}` draws when `count` is left out.
const DEFAULT_CIRCLES: u64 = 3;

/// The ratios (width over height) `guide.layout {kind: "ratio"}` takes.
const RATIOS: std::ops::RangeInclusive<f64> = 0.01..=100.0;

pub fn specs() -> Vec<CommandSpec> {
    vec![cmd!(
        "guide.layout",
        "Guide Layout",
        [],
        None,
        "{kind: \"thirds\"|\"golden\"|\"circles\"|\"ratio\", artboard?: index (default: the active artboard), margin?: pt (default 0; the layout fills the artboard inset by this much on every side, and four more ruler guides mark the inset edges; less than half the artboard's shorter side), ratio?: \"w:h\" | number (with kind ratio only, and needed there: width over height, as \"16:9\" or 1.7778, from 0.01 to 100), count?: 1–100 (with kind circles only; default 3)} construction guides on an artboard, in one undo step: thirds puts ruler guides at 1/3 and 2/3 of its width and of its height; golden at 1 − 1/φ and 1/φ of each (φ = (1 + √5)/2: 0.382 and 0.618, from the left and from the top); circles draws `count` concentric circles at its centre as guide paths, their radii in equal steps up to half its shorter side; ratio draws the largest rectangle of that ratio centred in it as a guide path; the ruler guides are the artboard's own (they run across it only and move with it), on the current layer, as the guide paths are; the selection stays as it is → {kind, artboard (its index), area: {x, y, width, height} (the area laid out: the artboard less the margin), ids: [id…] (every guide made: the ruler guides, then the guide paths), guides: [index…] (the ruler guides' guide.list indexes), guidePaths: [id…] (the guide paths' ids)}",
        has_doc,
        layout
    )]
}

/// What `guide.layout` lays out.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Thirds,
    Golden,
    Circles,
    Ratio,
}

const KINDS: [(&str, Kind); 4] = [("thirds", Kind::Thirds), ("golden", Kind::Golden), ("circles", Kind::Circles), ("ratio", Kind::Ratio)];

const C: &str = "guide.layout";

/// The index of the active artboard of `st` ([`DocState::active_artboard`], else the one the
/// document opened on, else the first); None when the document has no artboard.
pub(crate) fn active_artboard(st: &DocState) -> Option<usize> {
    let d = &st.doc;
    let named = st.active_artboard.filter(|id| d.artboards.iter().any(|a| a.id == *id)).or(d.opened_artboard);
    named.and_then(|id| d.artboards.iter().position(|a| a.id == id)).or_else(|| (!d.artboards.is_empty()).then_some(0))
}

/// `ratio` in `p`: a number, or `"w:h"` (`"w/h"` too) of two positive numbers, within [`RATIOS`].
fn ratio_param(p: &Value) -> Result<f64> {
    let err = |v: &Value| bad(C, format!("`ratio` must be width over height, as \"16:9\" or 1.7778, from 0.01 to 100, not {v}"));
    let v = p.get("ratio").filter(|v| !v.is_null()).ok_or_else(|| bad(C, "kind \"ratio\" needs `ratio`, as \"16:9\" or 1.7778"))?;
    let q = match v {
        Value::Number(n) => n.as_f64(),
        Value::String(t) => match t.split_once([':', '/']) {
            Some((w, h)) => w.trim().parse::<f64>().ok().zip(h.trim().parse::<f64>().ok()).filter(|(w, h)| *w > 0.0 && *h > 0.0).map(|(w, h)| w / h),
            None => t.trim().parse::<f64>().ok(),
        },
        _ => None,
    };
    q.filter(|q| q.is_finite() && RATIOS.contains(q)).ok_or_else(|| err(v))
}

/// `count` in `p`: a whole number from 1 to [`MAX_CIRCLES`].
fn count_param(p: &Value) -> Result<u64> {
    match p.get("count") {
        None | Some(Value::Null) => Ok(DEFAULT_CIRCLES),
        Some(v) => v
            .as_u64()
            .filter(|n| (1..=MAX_CIRCLES).contains(n))
            .ok_or_else(|| bad(C, format!("`count` must be a whole number from 1 to {MAX_CIRCLES}, not {v}"))),
    }
}

/// The ruler guides of a layout, as (vertical, position).
type Lines = Vec<(bool, f64)>;

/// The ruler guides and guide paths of layout `kind` on `area`, inset from the artboard by
/// `margin`.
fn construction(kind: Kind, area: Rect, margin: f64, p: &Value) -> Result<(Lines, Vec<PathData>)> {
    let mut lines = vec![];
    if margin > 0.0 {
        lines.extend([(true, area.x0), (true, area.x1), (false, area.y0), (false, area.y1)]);
    }
    let fractions: &[f64] = match kind {
        Kind::Thirds => &[1.0 / 3.0, 2.0 / 3.0],
        Kind::Golden => &[1.0 - INV_PHI, INV_PHI],
        Kind::Circles | Kind::Ratio => &[],
    };
    lines.extend(fractions.iter().map(|f| (true, area.x0 + f * area.width())));
    lines.extend(fractions.iter().map(|f| (false, area.y0 + f * area.height())));
    let centre = area.center();
    let paths = match kind {
        Kind::Thirds | Kind::Golden => vec![],
        Kind::Circles => {
            let count = count_param(p)?;
            let largest = area.width().min(area.height()) / 2.0;
            (1..=count)
                .map(|k| {
                    let r = largest * k as f64 / count as f64;
                    shapes::ellipse(Rect::from_center_size(centre, Size::new(2.0 * r, 2.0 * r)))
                })
                .collect()
        }
        Kind::Ratio => {
            let q = ratio_param(p)?;
            let (w, h) = if area.width() / area.height() > q { (area.height() * q, area.height()) } else { (area.width(), area.width() / q) };
            vec![shapes::rectangle(Rect::from_center_size(centre, Size::new(w, h)))]
        }
    };
    Ok((lines, paths))
}

fn layout(s: &mut Session, p: &Value) -> Result<Value> {
    let name = text_param(p, "kind", C)?.ok_or_else(|| bad(C, "missing `kind`: thirds, golden, circles or ratio"))?;
    let kind = KINDS
        .iter()
        .find(|(n, _)| n.eq_ignore_ascii_case(name.trim()))
        .map(|(_, k)| *k)
        .ok_or_else(|| bad(C, format!("unknown kind `{name}`; the kinds are thirds, golden, circles and ratio")))?;
    // Read only by their own kind: given to another, they would be left out unseen.
    if kind != Kind::Ratio && p.get("ratio").is_some_and(|v| !v.is_null()) {
        return Err(bad(C, "`ratio` goes with kind \"ratio\""));
    }
    if kind != Kind::Circles && p.get("count").is_some_and(|v| !v.is_null()) {
        return Err(bad(C, "`count` goes with kind \"circles\""));
    }
    let st = s.doc()?;
    let d = &st.doc;
    let (index, noted) = match p.get("artboard").filter(|v| !v.is_null()) {
        Some(v) => {
            let i = v.as_u64().and_then(|i| usize::try_from(i).ok()).filter(|i| *i < d.artboards.len());
            (i.ok_or_else(|| bad(C, format!("no artboard {v}: the document has {} (0-based indexes)", d.artboards.len())))?, false)
        }
        None => (active_artboard(st).ok_or_else(|| bad(C, "the document has no artboard"))?, true),
    };
    let board = d.artboards.get(index).ok_or_else(|| bad(C, "the document has no artboard"))?;
    let rect = board.rect.abs();
    let margin = number_or(p, "margin", 0.0, C)?;
    let shorter = rect.width().min(rect.height());
    if !(margin >= 0.0 && margin * 2.0 < shorter) {
        return Err(bad(
            C,
            format!("`margin` must be at least 0 and less than half the artboard's shorter side ({} pt), not {margin}", shorter / 2.0),
        ));
    }
    let area = rect.inflate(-margin, -margin);
    let (lines, paths) = construction(kind, area, margin, p)?;
    // On the layer new art goes to (refused when it is locked or hidden), as guide.add puts a guide.
    let layer = st.target_parent()?.and_then(|t| if d.node(t).is_some_and(Node::is_layer) { Some(t) } else { d.layer_containing(t) });
    let board_id = board.id;
    // A replay lays the guides out on the artboard this run did.
    if noted {
        s.note_journal("artboard", json!(index));
    }
    let (rulers, made) = s.edit("Guide Layout", |d, _| {
        let layer = match layer.filter(|l| d.node(*l).is_some_and(Node::is_layer)) {
            Some(l) => l,
            None => d.default_layer().unwrap_or_else(|| d.add_layer(None)),
        };
        let rulers: Vec<NodeId> = lines
            .iter()
            .map(|&(vertical, pos)| d.add_ruler_guide(&Guide { artboard: Some(board_id), layer: Some(layer), ..Guide::new(vertical, pos) }))
            .collect();
        let mut made = Vec::with_capacity(paths.len());
        for path in paths {
            let id = d.alloc_id();
            let mut n = Node::path(id, path, Appearance::basic(Paint::None, Paint::None, 0.0));
            if let NodeKind::Path { guide, .. } = &mut n.kind {
                *guide = true;
            }
            d.insert(Some(layer), usize::MAX, n)?;
            made.push(id);
        }
        Ok((rulers, made))
    })?;
    let indexes = guide_indexes(&s.doc()?.doc, &rulers);
    let ids: Vec<u64> = rulers.iter().chain(&made).map(|id| id.0).collect();
    let name = KINDS.iter().find(|(_, k)| *k == kind).map_or("", |(n, _)| *n);
    Ok(json!({
        "kind": name,
        "artboard": index,
        "area": {"x": area.x0, "y": area.y0, "width": area.width(), "height": area.height()},
        "ids": ids,
        "guides": indexes,
        "guidePaths": made.iter().map(|id| id.0).collect::<Vec<_>>(),
    }))
}
