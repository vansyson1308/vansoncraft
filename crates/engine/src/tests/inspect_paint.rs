//! VC-09: `document.inspect` reports each object's paints as `fillPaint` / `strokePaint`, the
//! `paint.setFill` / `paint.setStroke` params that give the object the same paint again: an agent
//! reads a paint and passes it back as it is (`fill` stays the label it reads).

use serde_json::{Value, json};
use vansoncraft_color::Paint;

use crate::*;

fn session(mode: &str) -> Session {
    let mut s = Session::new();
    s.execute("file.new", &json!({"width": 800, "height": 600, "colorMode": mode})).unwrap();
    s
}

fn rect(s: &mut Session, x: f64) -> NodeId {
    let r = s.execute("shape.rectangle", &json!({"x": x, "y": 20, "width": 60, "height": 40})).unwrap();
    NodeId(r["id"].as_u64().unwrap())
}

fn paints(s: &Session, id: NodeId) -> (Paint, Paint) {
    let n = s.doc().unwrap().doc.node(id).unwrap();
    (n.appearance.fill_paint(), n.appearance.stroke_paint())
}

fn inspected(s: &mut Session, id: NodeId) -> Value {
    s.execute("document.inspect", &json!({"ids": [id.0]})).unwrap()["nodes"][0].clone()
}

/// `params` with `ids` naming `id`.
fn on(id: NodeId, params: &Value) -> Value {
    let mut p = params.clone();
    p["ids"] = json!([id.0]);
    p
}

/// Paint `id` with `fill` and `stroke` (paint.setFill / paint.setStroke params), then check that
/// the paints inspect reports, sent back after the object was painted otherwise, give it the same
/// paints again.
fn round_trip(s: &mut Session, id: NodeId, fill: Value, stroke: Value) {
    s.execute("paint.setFill", &on(id, &fill)).unwrap_or_else(|e| panic!("{fill}: {e}"));
    s.execute("paint.setStroke", &on(id, &stroke)).unwrap_or_else(|e| panic!("{stroke}: {e}"));
    let before = paints(s, id);
    let n = inspected(s, id);
    let (fill_paint, stroke_paint) = (n["fillPaint"].clone(), n["strokePaint"].clone());
    assert!(n["fill"].is_string(), "the label stays: {n}");
    s.execute("paint.setFill", &on(id, &json!({"color": "#000000"}))).unwrap();
    s.execute("paint.setStroke", &on(id, &json!({"none": true}))).unwrap();
    s.execute("paint.setFill", &on(id, &fill_paint)).unwrap_or_else(|e| panic!("{fill_paint}: {e}"));
    s.execute("paint.setStroke", &on(id, &stroke_paint)).unwrap_or_else(|e| panic!("{stroke_paint}: {e}"));
    assert_eq!(paints(s, id), before, "{fill} → {fill_paint}; {stroke} → {stroke_paint}");
}

#[test]
fn inspected_paints_give_the_same_paints_back() {
    let mut s = session("rgb");
    s.execute("swatch.new", &json!({"name": "Ink", "color": "#c82828", "global": true})).unwrap();
    let mut x = 10.0;
    let mut next = |s: &mut Session| {
        x += 70.0;
        rect(s, x)
    };
    let cases = [
        (json!({"color": "#12ab34"}), json!({"color": {"c": 0.1, "m": 0.2, "y": 0.3, "k": 0.4}})),
        (json!({"color": {"gray": 0.35}}), json!({"none": true})),
        (json!({"swatch": "Ink", "tint": 40}), json!({"swatch": "Ink"})),
        (
            json!({"gradient": {"kind": "linear", "start": [100, 20], "end": [160, 60], "stops": [
                {"offset": 0, "color": "#ff0000", "opacity": 0.8, "midpoint": 0.3},
                {"offset": 0.6, "color": "#00ff00"},
                {"offset": 1, "color": "#0000ff", "opacity": 0.2}]}}),
            json!({"gradient": {"kind": "radial", "stops": [{"offset": 0, "swatch": "Ink", "tint": 50}, {"offset": 1, "color": "#ffffff"}]}}),
        ),
        // A radial gradient the engine fits its own way (a circle), and one fitted to the ellipse.
        (json!({"gradient": {"kind": "radial"}}), json!({"gradient": {"kind": "radial", "fit": "ellipse"}})),
        (json!({"gradient": {"kind": "conic", "angle": 30, "aspect": 50}}), json!({"gradient": {"kind": "diamond", "dither": false}})),
    ];
    for (fill, stroke) in cases {
        let id = next(&mut s);
        round_trip(&mut s, id, fill, stroke);
    }
    // A freeform gradient, with its points.
    let id = next(&mut s);
    s.execute("select.set", &json!({"ids": [id.0]})).unwrap();
    // The fill proxy in front (the last stroke set brought the stroke forward), then a freeform.
    s.execute("paint.setFill", &on(id, &json!({"color": "#ffffff"}))).unwrap();
    s.execute("paint.editGradient", &json!({"kind": "freeform"})).unwrap();
    let freeform = inspected(&mut s, id)["fillPaint"].clone();
    assert!(freeform["gradient"]["freeform"]["points"].as_array().is_some_and(|p| !p.is_empty()), "{freeform}");
    round_trip(&mut s, id, freeform, json!({"color": "#000000"}));
}

/// The model is kept: an RGB colour in a CMYK document (`keepModel`) stays RGB, and a CMYK one CMYK.
#[test]
fn inspected_colours_keep_their_model_in_a_cmyk_document() {
    let mut s = session("cmyk");
    let id = rect(&mut s, 10.0);
    round_trip(&mut s, id, json!({"color": [0.2, 0.4, 0.6], "keepModel": true}), json!({"color": {"c": 0.0, "m": 1.0, "y": 1.0, "k": 0.0}}));
    assert!(matches!(paints(&s, id).0, Paint::Solid { color: vansoncraft_color::Color::Rgb { .. }, .. }));
}

/// A pattern comes back as its swatch.
#[test]
fn an_inspected_pattern_names_its_swatch() {
    let mut s = session("rgb");
    let art = rect(&mut s, 10.0);
    s.execute("select.set", &json!({"ids": [art.0]})).unwrap();
    let pattern = s.execute("object.pattern.make", &json!({"edit": false})).unwrap()["name"].as_str().unwrap().to_string();
    let id = rect(&mut s, 200.0);
    round_trip(&mut s, id, json!({"swatch": pattern}), json!({"none": true}));
    assert_eq!(inspected(&mut s, id)["fillPaint"], json!({"swatch": pattern}));
}
