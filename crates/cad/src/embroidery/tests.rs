//! Embroidery export of documents: which art is sewn, where, in what size and color.

use vansoncraft_color::{Color, Paint};
use vansoncraft_doc::{Appearance, CharStyle, Dash, Document, Node, NodeKind, TextObject};
use vansoncraft_geom::{BezPath, PathData, Point, shapes};

use super::*;

const RED: [u8; 3] = [200, 30, 40];
const BLUE: [u8; 3] = [30, 60, 200];

fn color([r, g, b]: [u8; 3]) -> Color {
    Color::rgb8(r, g, b)
}

/// A 300 × 200 pt document whose first layer holds what `nodes` makes.
fn doc_with(nodes: impl FnOnce(&mut Document) -> Vec<Node>) -> Document {
    let mut d = Document::new(300.0, 200.0);
    let nodes = nodes(&mut d);
    let layer = d.layers[0].id;
    for n in nodes {
        d.insert(Some(layer), usize::MAX, n).unwrap();
    }
    d
}

fn filled(d: &mut Document, p: PathData, c: [u8; 3]) -> Node {
    Node::path(d.alloc_id(), p, Appearance::basic(Paint::solid(color(c)), Paint::None, 1.0))
}

fn stroked(d: &mut Document, p: PathData, c: [u8; 3], width: f64) -> Node {
    Node::path(d.alloc_id(), p, Appearance::basic(Paint::None, Paint::solid(color(c)), width))
}

fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> PathData {
    shapes::rectangle(Rect::new(x0, y0, x1, y1))
}

fn line(a: (f64, f64), b: (f64, f64)) -> PathData {
    let mut bp = BezPath::new();
    bp.move_to(a);
    bp.line_to(b);
    PathData::from_bezpath(&bp)
}

fn opts(d: &Document) -> EmbroideryOptions {
    EmbroideryOptions { region: d.artboards[0].rect, ..EmbroideryOptions::default() }
}

fn sewn(d: &Document) -> Embroidery {
    stitch(d, &opts(d)).unwrap()
}

/// The needle points sewn in `rgb`, in document space.
fn points(e: &Embroidery, rgb: [u8; 3]) -> Vec<Point> {
    e.lines().into_iter().filter(|t| t.rgb == rgb).flat_map(|t| t.lines).flatten().collect()
}

fn bounds_of(pts: &[Point]) -> Rect {
    let first = pts[0];
    pts.iter().fold(Rect::from_points(first, first), |b, p| b.union_pt(*p))
}

fn near(a: Rect, b: Rect, tol: f64) -> bool {
    (a.x0 - b.x0).abs() < tol && (a.y0 - b.y0).abs() < tol && (a.x1 - b.x1).abs() < tol && (a.y1 - b.y1).abs() < tol
}

#[test]
fn art_is_sewn_where_it_lies_at_its_size() {
    let d = doc_with(|d| vec![filled(d, rect(20.0, 30.0, 164.0, 102.0), RED)]);
    let e = sewn(&d);
    // Two inches by one, and the pull compensation.
    assert!((e.width_mm - 50.8).abs() < 1.0 && (e.height_mm - 25.4).abs() < 1.0, "{} x {}", e.width_mm, e.height_mm);
    assert!(near(bounds_of(&points(&e, RED)), Rect::new(20.0, 30.0, 164.0, 102.0), 2.0));
    assert_eq!(e.threads, [RED]);
    assert!(e.summary().contains("1 thread color, 0 color changes"), "{}", e.summary());
    assert!(e.warnings.is_empty(), "{:?}", e.warnings);
}

#[test]
fn a_width_scales_the_design() {
    let d = doc_with(|d| vec![filled(d, rect(20.0, 30.0, 164.0, 102.0), RED)]);
    let e = stitch(&d, &EmbroideryOptions { width: Some(120.0), ..opts(&d) }).unwrap();
    assert!((e.width_mm - 120.0).abs() < 1.0 && (e.height_mm - 60.0).abs() < 1.0, "{} x {}", e.width_mm, e.height_mm);
    // The preview lies on the art all the same.
    assert!(near(bounds_of(&points(&e, RED)), Rect::new(20.0, 30.0, 164.0, 102.0), 2.0));
    for w in [0.0, 4.9, 1000.1, f64::NAN] {
        assert!(stitch(&d, &EmbroideryOptions { width: Some(w), ..opts(&d) }).is_err(), "{w}");
    }
}

#[test]
fn fills_and_strokes_are_sewn_in_their_own_colors() {
    let d = doc_with(|d| {
        let ap = Appearance::basic(Paint::solid(color(RED)), Paint::solid(color(BLUE)), 6.0);
        vec![Node::path(d.alloc_id(), rect(20.0, 20.0, 160.0, 120.0), ap)]
    });
    let e = sewn(&d);
    assert_eq!(e.threads, [RED, BLUE]);
    assert!(near(bounds_of(&points(&e, BLUE)), Rect::new(17.0, 17.0, 163.0, 123.0), 2.5), "{:?}", bounds_of(&points(&e, BLUE)));
}

#[test]
fn what_is_not_art_is_not_sewn() {
    let mut d = doc_with(|d| {
        let mut hidden = filled(d, rect(200.0, 20.0, 280.0, 60.0), BLUE);
        hidden.visible = false;
        let mut faded = filled(d, rect(200.0, 80.0, 280.0, 120.0), BLUE);
        faded.opacity = 0.0;
        vec![filled(d, rect(20.0, 20.0, 160.0, 120.0), RED), hidden, faded]
    });
    let notes = d.add_layer(Some("Notes"));
    let n = filled(&mut d, rect(200.0, 130.0, 280.0, 180.0), BLUE);
    d.insert(Some(notes), 0, n).unwrap();
    if let NodeKind::Layer { printable, .. } = &mut d.node_mut(notes).unwrap().kind {
        *printable = false;
    }
    assert_eq!(sewn(&d).threads, [RED]);
}

#[test]
fn art_past_the_artboard_is_cut() {
    let d = doc_with(|d| vec![filled(d, rect(-100.0, 50.0, 100.0, 150.0), RED)]);
    let b = bounds_of(&points(&sewn(&d), RED));
    assert!(b.x0 > -2.0 && b.x1 < 102.0, "{b:?}");
}

#[test]
fn a_clipping_path_cuts_the_art_it_clips() {
    let d = doc_with(|d| {
        let mask = Node::path(d.alloc_id(), rect(50.0, 50.0, 120.0, 120.0), Appearance::default());
        let art = filled(d, rect(0.0, 0.0, 300.0, 200.0), RED);
        let mut g = Node::group(d.alloc_id(), vec![Arc::new(mask), Arc::new(art)]);
        if let NodeKind::Group { clip, .. } = &mut g.kind {
            *clip = true;
        }
        vec![g]
    });
    assert!(near(bounds_of(&points(&sewn(&d), RED)), Rect::new(50.0, 50.0, 120.0, 120.0), 2.0));
}

#[test]
fn a_clipping_paths_own_fill_is_under_the_art_it_clips() {
    let d = doc_with(|d| {
        let mask = filled(d, rect(50.0, 50.0, 200.0, 150.0), BLUE);
        let art = filled(d, rect(0.0, 0.0, 125.0, 200.0), RED);
        let mut g = Node::group(d.alloc_id(), vec![Arc::new(mask), Arc::new(art)]);
        if let NodeKind::Group { clip, .. } = &mut g.kind {
            *clip = true;
        }
        vec![g]
    });
    let e = sewn(&d);
    assert_eq!(e.threads, [BLUE, RED]);
    let blue = points(&e, BLUE);
    let hidden = blue.iter().filter(|p| p.x < 118.0).count();
    assert!(hidden * 20 < blue.len(), "{hidden} of {} blue stitches are under the red art", blue.len());
}

#[test]
fn dashes_and_arrowheads_are_sewn_as_they_look() {
    let dashed = doc_with(|d| {
        let mut n = stroked(d, line((20.0, 50.0), (260.0, 50.0)), RED, 6.0);
        if let Some(s) = n.appearance.stroke_mut() {
            s.dash = Some(Dash { pattern: vec![40.0, 40.0], ..Default::default() });
        }
        vec![n]
    });
    let pts = points(&sewn(&dashed), RED);
    assert!(pts.iter().any(|p| (25.0..55.0).contains(&p.x)));
    assert!(!pts.iter().any(|p| (66.0..94.0).contains(&p.x)), "a gap is sewn over");
}

#[test]
fn type_is_sewn_as_its_letters() {
    let d = doc_with(|d| {
        let t = TextObject::point(Point::new(20.0, 120.0), "OK", CharStyle { size: 96.0, ..CharStyle::default() });
        vec![Node::new(d.alloc_id(), NodeKind::Text(Box::new(t)))]
    });
    let e = sewn(&d);
    assert!(e.stitches > 500, "{}", e.stitches);
    assert!(e.warnings.is_empty(), "{:?}", e.warnings);
}

#[test]
fn one_thread_stands_for_a_gradient_or_see_through_art() {
    let d = doc_with(|d| {
        let mut n = filled(d, rect(20.0, 20.0, 160.0, 120.0), RED);
        n.opacity = 0.5;
        vec![n]
    });
    let e = sewn(&d);
    assert_eq!(e.threads, [RED]);
    assert_eq!(e.warnings, ["see-through art is sewn in solid thread"]);
}

#[test]
fn an_empty_document_or_region_is_refused() {
    let d = doc_with(|_| vec![]);
    assert!(stitch(&d, &opts(&d)).unwrap_err().contains("no visible art"));
    assert!(stitch(&d, &EmbroideryOptions { width: Some(50.0), ..opts(&d) }).unwrap_err().contains("no visible art"));
    assert!(stitch(&d, &EmbroideryOptions::default()).unwrap_err().contains("region is empty"));
}

#[test]
fn every_material_has_a_preset() {
    for (id, name) in FABRICS {
        assert_eq!(fabric(id).map(|f| f.name).as_deref(), Some(name));
    }
    assert_eq!(fabrics().len(), FABRICS.len());
    assert!(fabric("paper").is_none());
    let d = doc_with(|d| vec![filled(d, shapes::ellipse(Rect::new(20.0, 20.0, 160.0, 120.0)), RED)]);
    let on = |id: &str| stitch(&d, &EmbroideryOptions { fabric: fabric(id).unwrap(), ..opts(&d) }).unwrap().stitches;
    assert_ne!(on("woven"), on("towel"));
}

#[test]
fn files_are_written_in_every_format() {
    let d = doc_with(|d| vec![filled(d, rect(20.0, 20.0, 160.0, 120.0), RED), stroked(d, line((20.0, 150.0), (200.0, 150.0)), BLUE, 5.0)]);
    let e = stitch(&d, &EmbroideryOptions { name: "badge".into(), ..opts(&d) }).unwrap();
    for f in [Format::Dst, Format::Pes, Format::Jef, Format::Exp, Format::Vp3, Format::Xxx] {
        let bytes = e.file(f).unwrap();
        let back = vansoncraft_stitch::formats::read(f, &bytes).unwrap();
        assert!(back.stitch_count().abs_diff(e.stitches) * 50 < e.stitches, "{f}: {} of {}", back.stitch_count(), e.stitches);
        assert_eq!(back.color_blocks().len(), 2, "{f}");
    }
    assert!(e.file(Format::Dst).unwrap().starts_with(b"LA:badge "));
}
