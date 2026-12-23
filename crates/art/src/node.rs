//! Units and pieces as document objects: ordinary paths with ordinary fills and strokes, in named
//! groups.

use vansoncraft_color::{Color, Gradient, GradientGeom, GradientKind, GradientPaint, GradientStop, Paint};
use vansoncraft_doc::appearance::{Appearance, AppearanceItem, FillLayer, LineCap, LineJoin, StrokeLayer, WidthProfile};

use crate::paint::{Fill, Piece};

fn stops(v: &[(f64, Color, f64)]) -> Vec<GradientStop> {
    v.iter()
        .map(|(t, c, o)| {
            let mut s = GradientStop::new(*t as f32, *c);
            s.opacity = *o as f32;
            s
        })
        .collect()
}

fn paint(f: &Fill) -> Paint {
    let gradient = |kind, s: &[(f64, Color, f64)], geom| {
        let mut p = GradientPaint::new(Gradient::new(kind, stops(s)));
        p.geom = Some(geom);
        Paint::Gradient(Box::new(p))
    };
    match f {
        Fill::None => Paint::None,
        Fill::Flat(c) => Paint::solid(*c),
        Fill::Linear { from, to, stops } => gradient(GradientKind::Linear, stops, GradientGeom { start: *from, end: *to, aspect: 1.0, focal: None }),
        Fill::Radial { center, radius, flat, stops } => {
            let end = vansoncraft_geom::Point::new(center.x + radius, center.y);
            gradient(GradientKind::Radial, stops, GradientGeom { start: *center, end, aspect: *flat, focal: None })
        }
    }
}

/// How a piece is painted, as the document says it.
pub fn appearance(p: &Piece) -> Appearance {
    let mut items = vec![];
    if p.fill != Fill::None {
        items.push(AppearanceItem::Fill(FillLayer::new(paint(&p.fill))));
    }
    if let Some(m) = &p.mark {
        let mut s = StrokeLayer::new(Paint::solid(m.color), (m.width * 100.0).round() / 100.0);
        s.cap = LineCap::Round;
        s.join = LineJoin::Round;
        if !m.swell.is_empty() {
            s.profile = Some(WidthProfile { points: m.swell.iter().map(|(t, l, r)| (tidy(*t), tidy(*l), tidy(*r))).collect() });
        }
        items.push(AppearanceItem::Stroke(s));
    }
    Appearance { items, ..Appearance::default() }
}

fn tidy(v: f64) -> f64 {
    (v * 1000.0).round() / 1000.0
}
