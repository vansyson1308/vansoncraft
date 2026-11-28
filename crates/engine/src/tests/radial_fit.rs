//! VC-08: a radial gradient given `fit: "ellipse"` fits the ellipse of the object's bounds, so a
//! last stop of opacity 0 fades out at every edge of an ellipse, and keeps fitting it through
//! transforms. Without `fit`, the engine keeps its circle (half the larger side).

use serde_json::{Value, json};
use vansoncraft_geom::Rect;
use vansoncraft_render::Renderer;
use vansoncraft_testkit::raster::Image;

use crate::*;

const W: f64 = 400.0;
const H: f64 = 600.0;

fn session_with_ellipse() -> (Session, NodeId) {
    let mut s = Session::new();
    s.execute("file.new", &json!({"width": W, "height": H})).unwrap();
    let r = s.execute("shape.ellipse", &json!({"x": 100, "y": 100, "width": 140, "height": 330})).unwrap();
    s.execute("paint.setStroke", &json!({"none": true})).unwrap();
    (s, NodeId(r["id"].as_u64().unwrap()))
}

/// Red, opaque at the centre, transparent at the end: the glow the trial drew.
fn fading(fit: Option<&str>) -> Value {
    let mut g = json!({"kind": "radial", "stops": [{"offset": 0, "color": "#ff0000"}, {"offset": 1, "color": "#ff0000", "opacity": 0}]});
    if let Some(f) = fit {
        g["fit"] = json!(f);
    }
    g
}

fn render(s: &Session) -> Image {
    let doc = &s.doc().unwrap().doc;
    Image::from_rendered(&Renderer::new().render_region(doc, Rect::new(0.0, 0.0, W, H), 1.0, false))
}

/// The most opaque pixel of `id`'s gradient within 2 px inside its edge, the shape found by
/// painting it solid once (then undone).
fn rim_alpha(s: &mut Session, id: NodeId) -> u8 {
    let art = render(s);
    s.execute("paint.setFill", &json!({"ids": [id.0], "color": "#000000"})).unwrap();
    let mask = render(s);
    s.execute("edit.undo", &json!({})).unwrap();
    let inside = |x: i64, y: i64| x >= 0 && y >= 0 && x < W as i64 && y < H as i64 && mask.pixel(x as u32, y as u32)[3] > 200;
    let mut most = 0;
    for y in 0..H as i64 {
        for x in 0..W as i64 {
            let near_edge = inside(x, y) && (-2..=2).any(|dy| (-2..=2).any(|dx| !inside(x + dx, y + dy)));
            if near_edge {
                most = most.max(art.pixel(x as u32, y as u32)[3]);
            }
        }
    }
    assert!(mask.count(|p| p[3] > 200) > 10_000, "the ellipse was drawn");
    most
}

#[test]
fn a_radial_gradient_fitted_to_the_ellipse_fades_out_at_every_edge() {
    let (mut s, id) = session_with_ellipse();
    s.execute("paint.setFill", &json!({"ids": [id.0], "gradient": fading(Some("ellipse"))})).unwrap();
    let rim = rim_alpha(&mut s, id);
    assert!(rim <= 24, "the last stop reaches the edge all round: rim alpha {rim}");
    // The centre is still the first stop's.
    assert!(render(&s).pixel(170, 265)[3] > 240);
}

#[test]
fn without_fit_the_engine_keeps_its_circle() {
    // The app's own calls, actions and journals recorded before `fit` existed draw as before:
    // a circle with the larger side's radius leaves the narrow sides well inside the ramp.
    let (mut s, id) = session_with_ellipse();
    s.execute("paint.setFill", &json!({"ids": [id.0], "gradient": fading(None)})).unwrap();
    assert!(rim_alpha(&mut s, id) > 100);
    s.execute("paint.setFill", &json!({"ids": [id.0], "gradient": fading(Some("circle"))})).unwrap();
    assert!(rim_alpha(&mut s, id) > 100);
}

#[test]
fn the_fitted_gradient_follows_scaling_rotation_and_artboard_scaling() {
    let (mut s, id) = session_with_ellipse();
    s.execute("paint.setFill", &json!({"ids": [id.0], "gradient": fading(Some("ellipse"))})).unwrap();
    s.execute("object.scale", &json!({"ids": [id.0], "sx": 50, "sy": 100})).unwrap();
    // The band 2 px inside the edge reaches 2 / 35 of the way in along the short side once it is
    // 35 pt (and 2 / 26 once the artboard scales it too): the ramp's last 6–8 %, at most about
    // 20 of 255 plus the edge's antialiasing. The circle left it near 150.
    let rim = rim_alpha(&mut s, id);
    assert!(rim <= 40, "scaled 50% across: rim alpha {rim}");
    s.execute("object.rotate", &json!({"ids": [id.0], "angle": 30})).unwrap();
    let rim = rim_alpha(&mut s, id);
    assert!(rim <= 40, "then turned 30°: rim alpha {rim}");
    s.execute("artboard.setProps", &json!({"index": 0, "width": W * 0.75, "height": H * 0.75, "scaleArt": true})).unwrap();
    let rim = rim_alpha(&mut s, id);
    assert!(rim <= 40, "then scaled with its artboard: rim alpha {rim}");
}

#[test]
fn an_aspect_without_a_vector_keeps_the_radius_on_the_ellipse() {
    // Before VC-08 an aspect alone kept the larger side's radius: an ellipse of 165 × 389 pt.
    let (mut s, id) = session_with_ellipse();
    let mut g = fading(Some("ellipse"));
    g["aspect"] = json!(330.0 / 140.0 * 100.0);
    s.execute("paint.setFill", &json!({"ids": [id.0], "gradient": g})).unwrap();
    let rim = rim_alpha(&mut s, id);
    assert!(rim <= 24, "rim alpha {rim}");
}

#[test]
fn edit_gradient_fits_the_ellipse_when_it_makes_the_gradient_radial() {
    let (mut s, id) = session_with_ellipse();
    s.execute("select.set", &json!({"ids": [id.0]})).unwrap();
    s.execute("paint.setFill", &json!({"gradient": {"kind": "linear", "stops": fading(None)["stops"]}})).unwrap();
    s.execute("paint.editGradient", &json!({"kind": "radial", "fit": "ellipse"})).unwrap();
    let rim = rim_alpha(&mut s, id);
    assert!(rim <= 24, "rim alpha {rim}");
    // An edit of the stops alone leaves the placement as it was.
    let before = s.doc().unwrap().doc.node(id).unwrap().appearance.fill_paint();
    s.execute(
        "paint.editGradient",
        &json!({"stops": [{"offset": 0, "color": "#0000ff"}, {"offset": 1, "color": "#0000ff", "opacity": 0}], "fit": "ellipse"}),
    )
    .unwrap();
    let after = s.doc().unwrap().doc.node(id).unwrap().appearance.fill_paint();
    let geom = |p: &vansoncraft_color::Paint| match p {
        vansoncraft_color::Paint::Gradient(g) => g.geom,
        _ => None,
    };
    assert_eq!(geom(&before), geom(&after));
}

#[test]
fn an_unplaced_radial_is_not_placed_by_an_edit_of_its_stops() {
    // An object of an old file: a radial gradient fitted afresh each time it is drawn.
    let (mut s, id) = session_with_ellipse();
    s.execute("paint.setFill", &json!({"ids": [id.0], "gradient": fading(None)})).unwrap();
    s.execute("select.set", &json!({"ids": [id.0]})).unwrap();
    s.execute("paint.editGradient", &json!({"stops": fading(None)["stops"], "fit": "ellipse"})).unwrap();
    match s.doc().unwrap().doc.node(id).unwrap().appearance.fill_paint() {
        vansoncraft_color::Paint::Gradient(g) => assert!(g.geom.is_none(), "{g:?}"),
        p => panic!("{p:?}"),
    }
}

#[test]
fn fit_is_for_radial_gradients_and_names_its_values() {
    let (mut s, id) = session_with_ellipse();
    let e = s.execute("paint.setFill", &json!({"ids": [id.0], "gradient": {"kind": "linear", "fit": "ellipse"}})).unwrap_err().to_string();
    assert!(e.contains("`fit` applies to radial gradients"), "{e}");
    let e = s.execute("paint.setFill", &json!({"ids": [id.0], "gradient": {"kind": "radial", "fit": "oval"}})).unwrap_err().to_string();
    assert!(e.contains("`fit` must be \"ellipse\" or \"circle\""), "{e}");
}
