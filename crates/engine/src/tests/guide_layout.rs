//! `guide.layout` (PLAN.md, batch C): construction guides on an artboard in one undo step: the
//! thirds, the golden section, concentric circles and a centred frame of a ratio.

use serde_json::{Value, json};
use vansoncraft_doc::NodeKind;
use vansoncraft_geom::Rect;

use crate::*;

/// An 800 × 600 pt document: artboard 0 is (0, 0)–(800, 600).
fn session() -> Session {
    let mut s = Session::new();
    s.execute("file.new", &json!({"width": 800, "height": 600})).unwrap();
    s
}

/// The ruler guides `guide.list` lists, as (vertical, pos, artboard), sorted.
fn rulers(s: &mut Session) -> Vec<(bool, f64, Option<u64>)> {
    let list = s.execute("guide.list", &json!({})).unwrap();
    let mut v: Vec<(bool, f64, Option<u64>)> =
        list.as_array().unwrap().iter().map(|g| (g["vertical"].as_bool().unwrap(), g["pos"].as_f64().unwrap(), g["artboard"].as_u64())).collect();
    v.sort_by(|a, b| (a.0, a.1).partial_cmp(&(b.0, b.1)).unwrap());
    v
}

/// The positions of the vertical (`true`) or horizontal ruler guides.
fn positions(s: &mut Session, vertical: bool) -> Vec<f64> {
    rulers(s).into_iter().filter(|g| g.0 == vertical).map(|g| g.1).collect()
}

fn near(got: &[f64], want: &[f64]) {
    assert_eq!(got.len(), want.len(), "{got:?} vs {want:?}");
    for (g, w) in got.iter().zip(want) {
        assert!((g - w).abs() < 1e-9, "{got:?} vs {want:?}");
    }
}

/// The bounds of each guide path the reply names, checking that each is one.
fn guide_paths(s: &Session, reply: &Value) -> Vec<Rect> {
    let d = &s.doc().unwrap().doc;
    reply["guidePaths"]
        .as_array()
        .unwrap()
        .iter()
        .map(|id| {
            let n = d.node(NodeId(id.as_u64().unwrap())).unwrap();
            assert!(matches!(n.kind, NodeKind::Path { guide: true, .. }), "{id} is not a guide path");
            n.geometric_bounds().unwrap()
        })
        .collect()
}

fn rect_near(got: Rect, want: Rect) {
    let d = [got.x0 - want.x0, got.y0 - want.y0, got.x1 - want.x1, got.y1 - want.y1];
    assert!(d.iter().all(|v| v.abs() < 1e-6), "{got:?} vs {want:?}");
}

fn refusal(s: &mut Session, params: Value) -> String {
    let before = s.doc().unwrap().doc.clone();
    let e = s.execute("guide.layout", &params).unwrap_err();
    assert!(s.doc().unwrap().doc == before, "{params}: the document changed");
    match e {
        EngineError::BadParams { cmd, msg } if cmd == "guide.layout" => msg,
        e => panic!("{params}: {e:?}"),
    }
}

#[test]
fn thirds_put_guides_at_a_third_and_two_thirds_both_ways() {
    let mut s = session();
    let r = s.execute("guide.layout", &json!({"kind": "thirds"})).unwrap();
    near(&positions(&mut s, true), &[800.0 / 3.0, 1600.0 / 3.0]);
    near(&positions(&mut s, false), &[200.0, 400.0]);
    // Each is artboard 0's own guide.
    assert!(rulers(&mut s).iter().all(|g| g.2 == Some(0)), "{:?}", rulers(&mut s));
    assert_eq!(r["kind"], "thirds");
    assert_eq!(r["artboard"], 0);
    assert_eq!(r["area"], json!({"x": 0.0, "y": 0.0, "width": 800.0, "height": 600.0}));
    assert_eq!(r["guides"], json!([0, 1, 2, 3]));
    assert_eq!(r["ids"].as_array().unwrap().len(), 4);
    assert_eq!(r["guidePaths"], json!([]));
    // The ids are the ruler guides' nodes.
    let d = &s.doc().unwrap().doc;
    assert!(r["ids"].as_array().unwrap().iter().all(|id| d.node(NodeId(id.as_u64().unwrap())).is_some_and(|n| n.is_ruler_guide())));
}

/// The golden section at 1 − 1/φ and 1/φ of the area inside the margin, whose edges get guides too.
#[test]
fn golden_guides_divide_the_area_inside_the_margin() {
    let mut s = session();
    let r = s.execute("guide.layout", &json!({"kind": "golden", "margin": 50})).unwrap();
    let phi = (1.0 + 5f64.sqrt()) / 2.0;
    let (a, b) = (1.0 - 1.0 / phi, 1.0 / phi);
    near(&positions(&mut s, true), &[50.0, 50.0 + 700.0 * a, 50.0 + 700.0 * b, 750.0]);
    near(&positions(&mut s, false), &[50.0, 50.0 + 500.0 * a, 50.0 + 500.0 * b, 550.0]);
    assert!((50.0 + 700.0 * a - 317.376_208).abs() < 1e-5, "0.382 of the width");
    assert_eq!(r["area"], json!({"x": 50.0, "y": 50.0, "width": 700.0, "height": 500.0}));
    assert_eq!(r["ids"].as_array().unwrap().len(), 8);
}

/// Concentric circles at the centre, the radii in equal steps up to half the shorter side.
#[test]
fn circles_are_concentric_guide_paths_at_the_centre() {
    let mut s = session();
    let r = s.execute("guide.layout", &json!({"kind": "circles", "count": 4})).unwrap();
    let circles = guide_paths(&s, &r);
    assert_eq!(circles.len(), 4);
    for (k, c) in circles.iter().enumerate() {
        let radius = 300.0 * (k as f64 + 1.0) / 4.0;
        rect_near(*c, Rect::new(400.0 - radius, 300.0 - radius, 400.0 + radius, 300.0 + radius));
    }
    assert!(rulers(&mut s).is_empty(), "no ruler guides without a margin");
    assert_eq!(r["ids"], r["guidePaths"]);
    // Three by default; the selection stays as it was.
    let mut s = session();
    let rect = s.execute("shape.rectangle", &json!({"x": 10, "y": 10, "width": 20, "height": 20})).unwrap()["id"].clone();
    let r = s.execute("guide.layout", &json!({"kind": "circles"})).unwrap();
    rect_near(guide_paths(&s, &r)[0], Rect::new(300.0, 200.0, 500.0, 400.0));
    assert_eq!(guide_paths(&s, &r).len(), 3);
    assert_eq!(s.doc().unwrap().selection.objects, vec![NodeId(rect.as_u64().unwrap())]);
}

/// The largest rectangle of the ratio, centred: as wide as the artboard for 16:9 on 4:3, as tall
/// for a square.
#[test]
fn ratio_draws_the_largest_centred_frame_of_that_ratio() {
    let frame = |ratio: Value| {
        let mut s = session();
        let r = s.execute("guide.layout", &json!({"kind": "ratio", "ratio": ratio})).unwrap();
        let paths = guide_paths(&s, &r);
        assert_eq!(paths.len(), 1);
        paths[0]
    };
    rect_near(frame(json!("16:9")), Rect::new(0.0, 75.0, 800.0, 525.0));
    rect_near(frame(json!(1)), Rect::new(100.0, 0.0, 700.0, 600.0));
    rect_near(frame(json!("1/2")), Rect::new(250.0, 0.0, 550.0, 600.0));
    rect_near(frame(json!(1.6)), Rect::new(0.0, 50.0, 800.0, 550.0));
}

/// Without `artboard`, the active artboard; with it, that one.
#[test]
fn the_layout_goes_on_the_active_artboard_or_the_one_named() {
    let mut s = session();
    s.execute("artboard.new", &json!({"x": 1000, "y": 0, "width": 300, "height": 300})).unwrap();
    let second = s.doc().unwrap().doc.artboards[1].id;
    s.active_mut().unwrap().active_artboard = Some(second);
    let r = s.execute("guide.layout", &json!({"kind": "thirds"})).unwrap();
    assert_eq!(r["artboard"], 1);
    near(&positions(&mut s, true), &[1100.0, 1200.0]);
    assert!(rulers(&mut s).iter().all(|g| g.2 == Some(1)));
    let r = s.execute("guide.layout", &json!({"kind": "circles", "count": 1, "artboard": 0})).unwrap();
    rect_near(guide_paths(&s, &r)[0], Rect::new(100.0, 0.0, 700.0, 600.0));
}

#[test]
fn one_undo_step_makes_the_whole_layout() {
    let mut s = session();
    let before = s.doc().unwrap().doc.clone();
    let steps = s.doc().unwrap().history.undo.len();
    s.execute("guide.layout", &json!({"kind": "circles", "margin": 20})).unwrap();
    assert_eq!(s.doc().unwrap().history.undo.len(), steps + 1);
    assert_eq!(rulers(&mut s).len(), 4);
    s.execute("edit.undo", &json!({})).unwrap();
    assert!(rulers(&mut s).is_empty());
    assert!(s.doc().unwrap().doc.layers == before.layers, "the guide paths are gone too");
}

#[test]
fn bad_layouts_are_refused() {
    let mut s = session();
    let has = |m: String, want: &str| assert!(m.contains(want), "{m:?} does not say {want:?}");
    has(refusal(&mut s, json!({})), "missing `kind`");
    has(refusal(&mut s, json!({"kind": "spiral"})), "the kinds are thirds, golden, circles and ratio");
    has(refusal(&mut s, json!({"kind": "ratio"})), "needs `ratio`");
    for bad in [json!("16:0"), json!("abc"), json!(0), json!(1000), json!(true), json!("-1:2")] {
        has(refusal(&mut s, json!({"kind": "ratio", "ratio": bad})), "`ratio` must be width over height");
    }
    has(refusal(&mut s, json!({"kind": "thirds", "ratio": "16:9"})), "`ratio` goes with kind \"ratio\"");
    has(refusal(&mut s, json!({"kind": "golden", "count": 3})), "`count` goes with kind \"circles\"");
    for bad in [json!(0), json!(101), json!(2.5), json!("3")] {
        has(refusal(&mut s, json!({"kind": "circles", "count": bad})), "`count` must be a whole number from 1 to 100");
    }
    has(refusal(&mut s, json!({"kind": "thirds", "margin": 300})), "less than half the artboard's shorter side (300 pt)");
    has(refusal(&mut s, json!({"kind": "thirds", "margin": -1})), "`margin` must be at least 0");
    has(refusal(&mut s, json!({"kind": "thirds", "artboard": 3})), "no artboard 3");
    has(refusal(&mut s, json!({"kind": "thirds", "rotio": 1})), "unknown parameter `rotio`");
}
