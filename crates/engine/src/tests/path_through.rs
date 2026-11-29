//! `path.create {through}` (PLAN.md, batch C): a smooth path through given points, a centripetal
//! Catmull-Rom spline drawn as cubic Béziers, one anchor at each point.

use serde_json::{Value, json};
use vansoncraft_doc::NodeKind;
use vansoncraft_geom::{AnchorKind, Point, SubPath};

use crate::*;

fn session() -> Session {
    let mut s = Session::new();
    s.execute("file.new", &json!({"width": 800, "height": 600})).unwrap();
    s
}

/// The one subpath of path `id`.
fn subpath(s: &Session, id: &Value) -> SubPath {
    match &s.doc().unwrap().doc.node(NodeId(id.as_u64().unwrap())).unwrap().kind {
        NodeKind::Path { path, .. } => {
            assert_eq!(path.subpaths.len(), 1);
            path.subpaths[0].clone()
        }
        k => panic!("not a path: {k:?}"),
    }
}

/// The path `path.create` draws through `points` with the other `params`.
fn through(s: &mut Session, points: &[(f64, f64)], params: Value) -> SubPath {
    let mut p = params;
    p["through"] = json!(points.iter().map(|(x, y)| [x, y]).collect::<Vec<_>>());
    let id = s.execute("path.create", &p).unwrap()["id"].clone();
    subpath(s, &id)
}

/// The error `path.create` gives for `params`, which changes nothing.
fn refusal(params: Value) -> String {
    let mut s = session();
    let before = s.doc().unwrap().doc.clone();
    let e = s.execute("path.create", &params).unwrap_err();
    assert!(s.doc().unwrap().doc == before, "{params}: the document changed");
    match e {
        EngineError::BadParams { cmd, msg } => {
            assert_eq!(cmd, "path.create");
            msg
        }
        e => panic!("{params}: {e:?}"),
    }
}

fn close(a: Point, b: Point) -> bool {
    a.distance(b) < 1e-9
}

const WAVE: [(f64, f64); 6] = [(50.0, 300.0), (120.0, 180.0), (200.0, 320.0), (260.0, 240.0), (400.0, 260.0), (430.0, 100.0)];

#[test]
fn the_path_passes_through_every_point_each_an_anchor() {
    let mut s = session();
    let sp = through(&mut s, &WAVE, json!({}));
    assert!(!sp.closed);
    let anchors: Vec<Point> = sp.anchors.iter().map(|a| a.p).collect();
    let points: Vec<Point> = WAVE.iter().map(|&(x, y)| Point::new(x, y)).collect();
    assert_eq!(anchors, points, "the anchors are the points, in order");
    // Each segment is a curve: its handles leave the anchors.
    assert!(sp.anchors.iter().skip(1).all(|a| a.has_in()));
    assert!(sp.anchors.iter().take(WAVE.len() - 1).all(|a| a.has_out()));
}

#[test]
fn the_curve_is_smooth_at_each_interior_anchor() {
    let mut s = session();
    let sp = through(&mut s, &WAVE, json!({}));
    for (i, a) in sp.anchors.iter().enumerate().skip(1).take(WAVE.len() - 2) {
        let (back, ahead) = (a.h_in - a.p, a.h_out - a.p);
        let sine = back.cross(ahead) / (back.hypot() * ahead.hypot());
        assert!(sine.abs() < 1e-9, "anchor {i}: the handles turn by {sine}");
        assert!(back.dot(ahead) < 0.0, "anchor {i}: the handles point the same way");
        assert_eq!(a.kind, AnchorKind::Smooth, "anchor {i}");
    }
    // The open ends have no handle on their outside.
    let (first, last) = (sp.anchors[0], sp.anchors[WAVE.len() - 1]);
    assert!(close(first.h_in, first.p) && first.has_out());
    assert!(close(last.h_out, last.p) && last.has_in());
}

#[test]
fn a_closed_path_is_smooth_all_round() {
    let mut s = session();
    let ring = [(400.0, 100.0), (550.0, 300.0), (400.0, 500.0), (250.0, 300.0)];
    let sp = through(&mut s, &ring, json!({"closed": true}));
    assert!(sp.closed);
    assert_eq!(sp.anchors.len(), 4);
    for (i, a) in sp.anchors.iter().enumerate() {
        assert_eq!(a.kind, AnchorKind::Smooth, "anchor {i}");
        assert!(a.has_in() && a.has_out(), "anchor {i}");
    }
    // A diamond of equal sides: the handles at the top run level, a sixth of the way to the
    // neighbours' span on each side (the Catmull-Rom curve at tension 0.5).
    let top = sp.anchors[0];
    assert!(close(top.h_out, Point::new(400.0 + 300.0 / 6.0, 100.0)), "{:?}", top.h_out);
    assert!(close(top.h_in, Point::new(400.0 - 300.0 / 6.0, 100.0)), "{:?}", top.h_in);
    // The same points open: the ends have no handle outside, and the first anchor is a corner.
    let open = through(&mut s, &ring, json!({}));
    assert!(!open.closed);
    assert_eq!(open.anchors[0].kind, AnchorKind::Corner);
}

#[test]
fn a_closed_paths_last_point_repeating_its_first_counts_once() {
    let mut s = session();
    let sp = through(&mut s, &[(0.0, 0.0), (100.0, 0.0), (100.0, 100.0), (0.0, 0.0)], json!({"closed": true}));
    assert_eq!(sp.anchors.len(), 3);
    // Repeated points next to each other count once too.
    let sp = through(&mut s, &[(0.0, 0.0), (0.0, 0.0), (100.0, 50.0), (100.0, 50.0), (200.0, 0.0)], json!({}));
    assert_eq!(sp.anchors.iter().map(|a| a.p).collect::<Vec<_>>(), [Point::new(0.0, 0.0), Point::new(100.0, 50.0), Point::new(200.0, 0.0)]);
}

/// Evenly spaced points give the Catmull-Rom curve at tension 0.5 (each handle a sixth of the span
/// between the neighbours); tension 0 draws straight lines, and 1 doubles the handles.
#[test]
fn tension_scales_the_handles() {
    let pts = [(0.0, 0.0), (100.0, 0.0), (100.0, 100.0), (0.0, 100.0)];
    let mut s = session();
    let classic = through(&mut s, &pts, json!({}));
    let a = classic.anchors[1];
    assert!(close(a.h_out, Point::new(100.0 + 100.0 / 6.0, 100.0 / 6.0)), "{:?}", a.h_out);
    assert!(close(a.h_in, Point::new(100.0 - 100.0 / 6.0, -100.0 / 6.0)), "{:?}", a.h_in);
    let same = through(&mut s, &pts, json!({"tension": 0.5}));
    assert_eq!(same.anchors, classic.anchors);
    let round = through(&mut s, &pts, json!({"tension": 1}));
    assert!(close(round.anchors[1].h_out, Point::new(100.0 + 100.0 / 3.0, 100.0 / 3.0)), "{:?}", round.anchors[1].h_out);
    let straight = through(&mut s, &pts, json!({"tension": 0}));
    for a in &straight.anchors {
        assert!(close(a.h_in, a.p) && close(a.h_out, a.p), "{a:?}");
        assert_eq!(a.kind, AnchorKind::Corner);
    }
}

/// Centripetal: the handles on each side of an anchor are as long as the square root of the
/// distance to that neighbour, so a short step next to a long one makes no loop.
#[test]
fn the_handles_follow_the_square_root_of_the_spacing() {
    let mut s = session();
    let sp = through(&mut s, &[(0.0, 0.0), (100.0, 0.0), (101.0, 0.0), (101.0, 100.0)], json!({}));
    let a = sp.anchors[1];
    let (back, ahead) = ((a.h_in - a.p).hypot(), (a.h_out - a.p).hypot());
    assert!((back / ahead - 10.0).abs() < 1e-9, "{back} / {ahead}");
}

#[test]
fn one_undo_step_draws_the_path() {
    let mut s = session();
    let steps = s.doc().unwrap().history.undo.len();
    let id = s.execute("path.create", &json!({"through": [[10, 10], [60, 80], [120, 20]]})).unwrap()["id"].clone();
    assert_eq!(s.doc().unwrap().history.undo.len(), steps + 1);
    s.execute("edit.undo", &json!({})).unwrap();
    assert!(s.doc().unwrap().doc.node(NodeId(id.as_u64().unwrap())).is_none());
}

#[test]
fn bad_points_are_refused() {
    let two = |m: &str, want: &str| assert!(m.contains(want), "{m:?} does not say {want:?}");
    two(&refusal(json!({"through": [[0, 0]]})), "at least 2 different points");
    two(&refusal(json!({"through": [[0, 0], [0, 0]]})), "at least 2 different points");
    two(&refusal(json!({"through": [[0, 0], [10, 0]], "closed": true})), "at least 3 different points for a closed path");
    two(&refusal(json!({"through": []})), "at least 2");
    two(&refusal(json!({"through": "0,0 10,10"})), "`through` must be a list of points");
    two(&refusal(json!({"through": [[0, 0], [10]]})), "`through[1]` must be [x, y]");
    two(&refusal(json!({"through": [[0, 0], [10, 1, 2]]})), "`through[1]` must be [x, y]");
    two(&refusal(json!({"through": [[0, 0], ["10", 1]]})), "`through[1]` must be [x, y]");
    two(&refusal(json!({"through": [[0, 0], {"x": 1, "y": 2}]})), "`through[1]` must be [x, y]");
    two(&refusal(json!({"through": [[0, 0], [1e7, 0]]})), "outside the canvas");
    let many: Vec<[f64; 2]> = (0..10_001).map(|i| [f64::from(i % 700), f64::from(i / 700)]).collect();
    two(&refusal(json!({ "through": many })), "at most 10000 points");
    two(&refusal(json!({"through": [[0, 0], [10, 10]], "tension": 1.5})), "`tension` must be a number from 0 to 1");
    two(&refusal(json!({"through": [[0, 0], [10, 10]], "tension": "0.5"})), "`tension` must be a number from 0 to 1");
    two(&refusal(json!({"anchors": [{"x": 0, "y": 0}, {"x": 10, "y": 0}], "tension": 0.5})), "`tension` goes with `through`");
    two(&refusal(json!({"through": [[0, 0], [10, 10]], "anchors": [{"x": 0, "y": 0}]})), "give `through` or `anchors`, not both");
    two(&refusal(json!({"through": [[0, 0], [10, 10]], "d": "M0 0 L10 10"})), "give `through` or `d`, not both");
    two(&refusal(json!({"through": [[0, 0], [10, 10]], "tensoin": 0.5})), "did you mean `tension`?");
    // At the limit, it draws.
    let mut s = session();
    let most: Vec<[f64; 2]> = (0..10_000).map(|i| [f64::from(i % 700), f64::from(i / 700) * 3.0 + f64::from(i % 2)]).collect();
    let id = s.execute("path.create", &json!({ "through": most })).unwrap()["id"].clone();
    assert_eq!(subpath(&s, &id).anchors.len(), 10_000);
}
