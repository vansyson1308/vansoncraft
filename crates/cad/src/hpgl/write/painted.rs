//! The document walk's other output: what the art paints, for [`crate::embroidery`]. Every visible
//! fill and stroke of every object, bottom first, as the area or the line it covers, with the
//! clipping masks around it; what a plot leaves out of the document is left out here too.

use std::sync::Arc;

use vansoncraft_color::Paint;
use vansoncraft_doc::{AppearanceItem, Document, Node, NodeKind, StrokeAlign, StrokeLayer};
use vansoncraft_effects::stroke;
use vansoncraft_geom::path::PathData;
use vansoncraft_geom::{BezPath, FillRule, Point, Rect};

use super::{MAX_POINTS, TOO_MANY_POINTS, Walk, corners, plotted};

const ONE_COLOR: &str = "gradients, gradient meshes and patterns are sewn in one color";
pub(super) const SHEER: &str = "see-through art is sewn in solid thread";

/// Closed rings and the rule they fill by.
pub(crate) type Filled = (Vec<Vec<Point>>, FillRule);

/// What a fill or stroke covers, in document space.
#[derive(Clone, Debug)]
pub(crate) enum Mark {
    Area(Filled),
    Line { points: Vec<Point>, closed: bool, width: f64 },
}

/// One fill or stroke.
#[derive(Clone, Debug)]
pub(crate) struct Painted {
    pub rgb: [u8; 3],
    pub mark: Mark,
    /// The clipping masks around it, outermost first; the first is the region.
    pub clips: Vec<Arc<Filled>>,
}

/// What the walk collects when it paints.
#[derive(Default)]
pub(super) struct Canvas {
    pub marks: Vec<Painted>,
    pub clips: Vec<Arc<Filled>>,
    brushes: Option<Vec<vansoncraft_brush::Brush>>,
}

/// What the visible art of `doc` paints over `region`, its curves flattened within `tolerance`
/// points, and what was left out (in the plot's words). Live geometry effects are applied first.
pub(crate) fn painted(doc: &Document, region: Rect, tolerance: f64) -> (Vec<Painted>, Vec<String>) {
    let shown = plotted(&doc.layers, false).map(|layers| {
        let mut d = doc.clone();
        d.layers = layers;
        d
    });
    let doc = shown.as_ref().unwrap_or(doc);
    let baked = vansoncraft_effects::bake_document(doc);
    let doc = baked.as_ref().unwrap_or(doc);
    let mut walk = Walk::new(doc, region, tolerance);
    walk.canvas = Some(Canvas { clips: vec![Arc::new((vec![corners(region)], FillRule::NonZero))], ..Canvas::default() });
    for l in &doc.layers {
        walk.node(l, false);
    }
    (walk.canvas.map(|c| c.marks).unwrap_or_default(), walk.warnings)
}

impl Walk<'_> {
    /// Each fill and stroke of `n` along `bp`, in paint order.
    pub(super) fn paint(&mut self, n: &Node, bp: &BezPath) {
        if bp.elements().is_empty() {
            return;
        }
        let rule = match &n.kind {
            NodeKind::Path { rule, .. } | NodeKind::Compound { rule, .. } => *rule,
            _ => FillRule::NonZero,
        };
        for item in &n.appearance.items {
            match item {
                AppearanceItem::Fill(f) if f.visible && !f.paint.is_none() && f.opacity > 0.0 => {
                    self.note(&f.paint, f.opacity);
                    let rgb = self.flat(&f.paint);
                    self.area(rgb, bp, rule);
                }
                AppearanceItem::Stroke(s) if s.visible && !s.paint.is_none() && s.width > 0.0 && s.opacity > 0.0 => {
                    self.stroked(s, bp, rule);
                }
                _ => {}
            }
        }
    }

    /// A gradient mesh: its outline, in one color.
    pub(super) fn mesh(&mut self, rgb: [u8; 3], outline: &BezPath) {
        self.warn(ONE_COLOR);
        self.area(rgb, outline, FillRule::NonZero);
    }

    /// The area `bp` fills, in `rgb`.
    fn area(&mut self, rgb: [u8; 3], bp: &BezPath, rule: FillRule) {
        let mut rings = self.lines(bp, true);
        for r in &mut rings {
            r.pop();
        }
        rings.retain(|r| r.len() >= 3);
        if !rings.is_empty() {
            self.mark(rgb, Mark::Area((rings, rule)));
        }
    }

    /// A stroke: the line it follows where a needle can follow it, else the area it covers.
    fn stroked(&mut self, s: &StrokeLayer, bp: &BezPath, rule: FillRule) {
        if s.brush.is_some()
            && let Some(art) = self.brush_art(s, bp)
        {
            // Brush art never draws a brushed stroke, so this goes no deeper.
            art.iter().for_each(|a| self.node(a, false));
            return;
        }
        self.note(&s.paint, s.opacity);
        let rgb = self.flat(&s.paint);
        if s.align != StrokeAlign::Center || s.profile.is_some() || s.start_arrow.is_some() || s.end_arrow.is_some() {
            let region = stroke::outline_region(&PathData::from_bezpath(bp), rule, s);
            self.area(rgb, &region.to_bezpath(), FillRule::NonZero);
            return;
        }
        let dashed = s.dash.as_ref().filter(|d| d.is_dashed()).and_then(|d| stroke::dash(bp, d));
        for mut points in self.lines(dashed.as_ref().map_or(bp, |d| &d.path), false) {
            let closed = points.len() > 3 && points.first() == points.last();
            if closed {
                points.pop();
            }
            self.mark(rgb, Mark::Line { points, closed, width: s.width });
        }
    }

    /// What one thread can't show of a paint.
    fn note(&mut self, paint: &Paint, opacity: f32) {
        if !matches!(paint, Paint::Solid { .. }) {
            self.warn(ONE_COLOR);
        }
        if opacity < 1.0 {
            self.warn(SHEER);
        }
    }

    fn brush_art(&mut self, s: &StrokeLayer, bp: &BezPath) -> Option<Vec<Node>> {
        let doc = self.doc;
        let brushes = self.canvas.as_mut()?.brushes.get_or_insert_with(|| vansoncraft_brush::library(doc));
        let brush = s.brush.as_deref().and_then(|name| brushes.iter().find(|b| b.name == name))?;
        Some(vansoncraft_brush::stroke_pieces(doc, brush, bp, s))
    }

    /// `bp` flattened within the point budget.
    fn lines(&mut self, bp: &BezPath, close: bool) -> Vec<Vec<Point>> {
        let left = MAX_POINTS.saturating_sub(self.points);
        let (lines, whole) = self.flatten_within(bp, close, left.max(4));
        if !whole {
            self.warn(TOO_MANY_POINTS);
        }
        self.points += lines.iter().map(Vec::len).sum::<usize>();
        lines
    }

    fn mark(&mut self, rgb: [u8; 3], mark: Mark) {
        if let Some(c) = &mut self.canvas {
            c.marks.push(Painted { rgb, mark, clips: c.clips.clone() });
        }
    }
}
