//! Looking at a drawing one question at a time: its lines of action, its silhouettes, its
//! construction, its plain shapes. Each is a small document of its own, drawn from the scene, that
//! never enters the artist's.

use std::sync::Arc;

use vansoncraft_color::{Color, Paint};
use vansoncraft_doc::appearance::{Appearance, AppearanceItem, FillLayer, LineCap, LineJoin, StrokeLayer, WidthProfile};
use vansoncraft_doc::{Document, Node, NodeKind};
use vansoncraft_geom::{PathData, Point, shapes};

use crate::compile::Drawn;
use crate::curve;
use crate::paint::{Fill, Piece, Plane, Role, Unit};
use crate::scene::Scene;

/// The questions, in the order a picture is built.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Gesture,
    Silhouette,
    Construction,
    Shapes,
    Whole,
}

pub const STAGES: &[(&str, Stage, &str)] = &[
    ("gesture", Stage::Gesture, "lines of action: does the movement alone say what is happening?"),
    ("silhouette", Stage::Silhouette, "subjects in one dark tone: is it still clear who and what?"),
    ("construction", Stage::Construction, "axes, ellipses, joints and solids: does it stand and connect?"),
    ("shapes", Stage::Shapes, "main shapes in flat colour, before shade and detail"),
    ("color", Stage::Whole, "the finished picture"),
];

struct Page<'a> {
    doc: Document,
    kids: Vec<Arc<Node>>,
    scene: &'a Scene,
}

impl Page<'_> {
    fn add(&mut self, path: PathData, items: Vec<AppearanceItem>, opacity: f64) {
        let mut n = Node::path(self.doc.alloc_id(), path, Appearance { items, ..Appearance::default() });
        n.opacity = opacity as f32;
        self.kids.push(Arc::new(n));
    }
    fn fill(&mut self, path: PathData, c: Color, opacity: f64) {
        self.add(path, vec![AppearanceItem::Fill(FillLayer::new(Paint::solid(c)))], opacity);
    }
    fn line(&mut self, path: PathData, c: Color, w: f64, swell: &[(f64, f64)], opacity: f64) {
        let mut s = StrokeLayer::new(Paint::solid(c), w);
        s.cap = LineCap::Round;
        s.join = LineJoin::Round;
        if !swell.is_empty() {
            s.profile = Some(WidthProfile { points: swell.iter().map(|(t, w)| (*t, *w, *w)).collect() });
        }
        self.add(path, vec![AppearanceItem::Stroke(s)], opacity);
    }
    fn piece(&mut self, p: &Piece) {
        let mut n = Node::path(self.doc.alloc_id(), p.path.clone(), crate::node::appearance(p));
        n.opacity = p.opacity as f32;
        n.blend = p.blend;
        self.kids.push(Arc::new(n));
    }
    fn sheet(&mut self, c: Color) {
        let (x, y) = self.scene.at;
        let r = vansoncraft_geom::Rect::new(x, y, x + self.scene.width, y + self.scene.height);
        self.fill(shapes::rectangle(r), c, 1.0);
    }
    fn done(mut self) -> Document {
        let (x, y) = self.scene.at;
        if let Some(a) = self.doc.artboards.first_mut() {
            a.rect = vansoncraft_geom::Rect::new(x, y, x + self.scene.width, y + self.scene.height);
        }
        let id = self.doc.alloc_id();
        let g = Node::new(id, NodeKind::Group { children: self.kids, clip: false });
        let layer = self.doc.default_layer();
        // A document of our own, just made: there is a layer to draw on.
        let _ = self.doc.insert(layer, 0, g);
        self.doc
    }
}

/// The colour a stage gives a unit when it stands for a mass rather than for itself.
fn stands_for(u: &Unit) -> Color {
    let g = |v: u8| Color::rgb8(v, v, v);
    match u.plane {
        Plane::Far => g(0xee),
        Plane::Backdrop => g(0xe2),
        Plane::Ground => g(0xcc),
        Plane::Shadows | Plane::Air => g(0xb8),
        Plane::Subject => g(0x2a),
    }
}

fn mass(u: &Unit) -> impl Iterator<Item = &Piece> {
    u.pieces.iter().filter(|p| p.role == Role::Mass && p.fill != Fill::None)
}

fn silhouettes(page: &mut Page, d: &Drawn, opacity: f64) {
    for u in &d.units {
        // Air and cast shadows are effects of the subjects, not things of their own.
        if matches!(u.plane, Plane::Air | Plane::Shadows) || u.key.starts_with("reflection") {
            continue;
        }
        for p in mass(u) {
            let mut o = opacity;
            // A soft mass stays soft; a gradient's clear end has no edge of its own.
            if u.plane != Plane::Subject {
                o *= p.opacity;
            }
            page.fill(p.path.clone(), stands_for(u), o);
        }
        // What is only a line, such as a stem, is part of its silhouette too.
        for p in u.pieces.iter().filter(|p| p.fill == Fill::None && u.plane == Plane::Subject && p.role == Role::Mass) {
            if let Some(m) = &p.mark {
                let swell: Vec<(f64, f64)> = m.swell.iter().map(|(t, w, _)| (*t, *w)).collect();
                page.line(p.path.clone(), stands_for(u), m.width, &swell, opacity);
            }
        }
    }
}

/// The document that shows one stage of a drawing.
pub fn document(scene: &Scene, d: &Drawn, stage: Stage) -> Document {
    let mut page = Page { doc: Document::new(scene.width, scene.height), kids: vec![], scene };
    let paper = Color::rgb8(0xfa, 0xf8, 0xf3);
    let pen = (scene.width * scene.height).sqrt() / 320.0;
    match stage {
        Stage::Whole => {
            for p in d.units.iter().flat_map(|u| &u.pieces) {
                page.piece(p);
            }
        }
        Stage::Shapes => {
            for u in d.units.iter().filter(|u| !matches!(u.plane, Plane::Air | Plane::Shadows)) {
                for p in mass(u) {
                    page.piece(p);
                }
            }
        }
        Stage::Silhouette => {
            page.sheet(paper);
            silhouettes(&mut page, d, 1.0);
        }
        Stage::Construction => {
            page.sheet(paper);
            silhouettes(&mut page, d, 0.10);
            for (_, g) in &d.guides {
                page.line(g.clone(), Color::rgb8(0x2f, 0x6d, 0xb3), pen * 0.6, &[], 0.9);
            }
            strokes(&mut page, &d.gesture, Color::rgb8(0xc4, 0x3d, 0x2f), pen * 0.9);
        }
        Stage::Gesture => {
            page.sheet(paper);
            strokes(&mut page, &d.gesture, Color::rgb8(0x2b, 0x2a, 0x2e), pen * 2.2);
        }
    }
    page.done()
}

fn strokes(page: &mut Page, lines: &[(String, Vec<Point>)], c: Color, w: f64) {
    for (_, l) in lines.iter().filter(|(_, l)| l.len() > 1) {
        page.line(curve::open(l), c, w, &[(0.0, 0.5), (0.35, 1.0), (1.0, 0.35)], 1.0);
    }
}

/// Every piece of a thing in one flat colour that stands for the thing, nothing blended: which thing
/// each pixel shows can be read back off the render. Returns the document and the colours' things.
pub fn who_is_where(scene: &Scene, d: &Drawn) -> (Document, Vec<(String, [u8; 3])>) {
    let mut page = Page { doc: Document::new(scene.width, scene.height), kids: vec![], scene };
    page.sheet(Color::BLACK);
    let mut keys: Vec<(String, [u8; 3])> = vec![];
    for u in d.units.iter().filter(|u| !matches!(u.plane, Plane::Air | Plane::Shadows)) {
        let k = u.thing().to_string();
        let rgb = keys.iter().find(|(n, _)| *n == k).map(|(_, c)| *c).unwrap_or_else(|| {
            // Far enough apart that an antialiased edge between two can't be read as a third.
            let i = keys.len() + 1;
            let c = [(i % 6 * 50) as u8, (i / 6 % 6 * 50) as u8, 40 + (i / 36 % 5 * 50) as u8];
            keys.push((k.clone(), c));
            c
        });
        let [r, g, b] = rgb;
        for p in mass(u) {
            page.fill(p.path.clone(), Color::rgb8(r, g, b), 1.0);
        }
    }
    (page.done(), keys)
}

/// The construction as one drawing per unit, to lay over the art: guides, then lines of action.
pub fn construction(d: &Drawn) -> Vec<(String, PathData)> {
    let mut out = d.guides.clone();
    out.extend(d.gesture.iter().filter(|(_, l)| l.len() > 1).map(|(k, l)| (k.clone(), curve::open(l))));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compile::compile;
    use serde_json::json;

    #[test]
    fn every_stage_of_a_seated_robot_shows_something() {
        let s =
            Scene::new(&json!({"at": [500, 0], "light": "rain", "things": ["bench", {"kind": "robot", "on": "bench", "mood": "waiting"}, "rain"]}))
                .unwrap();
        let d = compile(&s, None).unwrap();
        for (name, stage, _) in STAGES {
            let doc = document(&s, &d, *stage);
            let n = doc.layers.iter().flat_map(|l| l.children().unwrap()).flat_map(|g| g.children().unwrap()).count();
            assert!(n > 3, "{name}: {n}");
            assert_eq!(doc.artboards[0].rect.x0, 500.0);
        }
        let (_, who) = who_is_where(&s, &d);
        assert!(who.iter().any(|(k, _)| k == "robot") && who.iter().any(|(k, _)| k == "bench"));
        let mut colours: Vec<_> = who.iter().map(|(_, c)| c).collect();
        colours.sort();
        colours.dedup();
        assert_eq!(colours.len(), who.len());
        assert!(!construction(&d).is_empty());
    }
}
