//! `effect.preset` (PLAN.md, batch C): tuned sets of live Stylize effects (glow, soft shadow, rim
//! light) added to objects' appearance in one undo step.

use serde_json::{Value, json};
use vansoncraft_doc::Effect;

use crate::*;

fn session() -> Session {
    let mut s = Session::new();
    s.execute("file.new", &json!({"width": 800, "height": 600})).unwrap();
    s
}

/// A selected rectangle: its id.
fn rect(s: &mut Session, x: f64) -> NodeId {
    NodeId(s.execute("shape.rectangle", &json!({"x": x, "y": 100, "width": 120, "height": 80})).unwrap()["id"].as_u64().unwrap())
}

/// The object-level effects of `id`.
fn effects(s: &Session, id: NodeId) -> Vec<Effect> {
    s.doc().unwrap().doc.node(id).unwrap().appearance.effects.clone()
}

/// `params[key]` as a number.
fn num(e: &Effect, key: &str) -> f64 {
    e.params[key].as_f64().unwrap_or_else(|| panic!("{key} in {}", e.params))
}

fn refusal(s: &mut Session, params: Value) -> String {
    let before = s.doc().unwrap().doc.clone();
    let e = s.execute("effect.preset", &params).unwrap_err();
    assert!(s.doc().unwrap().doc == before, "{params}: the document changed");
    match e {
        EngineError::BadParams { cmd, msg } if cmd == "effect.preset" => msg,
        e => panic!("{params}: {e:?}"),
    }
}

/// Glow: a tight bright Outer Glow under a wide halo, both in Normal mode, so they show over white.
#[test]
fn glow_is_two_outer_glows() {
    let mut s = session();
    let r = rect(&mut s, 100.0);
    let reply = s.execute("effect.preset", &json!({"preset": "glow"})).unwrap();
    let fx = effects(&s, r);
    assert_eq!(fx.iter().map(|e| e.id.as_str()).collect::<Vec<_>>(), ["stylize.outerGlow", "stylize.outerGlow"]);
    assert_eq!([num(&fx[0], "opacity"), num(&fx[0], "blur")], [90.0, 4.0]);
    assert_eq!([num(&fx[1], "opacity"), num(&fx[1], "blur")], [60.0, 16.0]);
    for e in &fx {
        assert_eq!((e.params["mode"].as_str(), e.params["color"].as_str()), (Some("normal"), Some("#ffd966")));
        assert!(e.visible);
    }
    assert_eq!(reply["ids"], json!([r.0]));
    assert_eq!(reply["preset"], "glow");
    assert_eq!(reply["effects"][1]["params"], fx[1].params, "the reply shows the effects as stored");
}

/// Soft shadow: a Drop Shadow straight down with a large blur and a low opacity; `strength`
/// scales its blur, offset and opacity, and `ids` name the objects with nothing selected.
#[test]
fn soft_shadow_is_a_wide_faint_drop_shadow() {
    let mut s = session();
    let r = rect(&mut s, 100.0);
    s.execute("select.none", &json!({})).unwrap();
    s.execute("effect.preset", &json!({"preset": "softShadow", "ids": [r.0]})).unwrap();
    let fx = effects(&s, r);
    assert_eq!(fx.len(), 1);
    assert_eq!(fx[0].id, "stylize.dropShadow");
    assert_eq!([num(&fx[0], "opacity"), num(&fx[0], "x"), num(&fx[0], "y"), num(&fx[0], "blur")], [30.0, 0.0, 6.0, 18.0]);
    assert_eq!((fx[0].params["mode"].as_str(), fx[0].params["color"].as_str()), (Some("multiply"), Some("#000000")));
    let r2 = rect(&mut s, 300.0);
    s.execute("effect.preset", &json!({"preset": "soft-shadow", "strength": 2, "color": "#203040"})).unwrap();
    let fx = effects(&s, r2);
    assert_eq!([num(&fx[0], "opacity"), num(&fx[0], "y"), num(&fx[0], "blur")], [60.0, 12.0, 36.0]);
    assert_eq!(fx[0].params["color"], "#203040");
    assert!(s.doc().unwrap().selection.objects == vec![r2]);
}

/// Rim light: an Inner Glow from the edge in a light colour.
#[test]
fn rim_light_is_a_light_inner_glow_from_the_edge() {
    let mut s = session();
    let r = rect(&mut s, 100.0);
    s.execute("effect.preset", &json!({"preset": "RimLight"})).unwrap();
    let fx = effects(&s, r);
    assert_eq!(fx.len(), 1);
    assert_eq!(fx[0].id, "stylize.innerGlow");
    assert_eq!([num(&fx[0], "opacity"), num(&fx[0], "blur")], [80.0, 3.0]);
    assert_eq!(
        (fx[0].params["mode"].as_str(), fx[0].params["color"].as_str(), fx[0].params["source"].as_str()),
        (Some("screen"), Some("#ffffff"), Some("edge"))
    );
}

/// A strong glow's opacities stop at 100 %; the effects go after those already there, on each
/// object and on a group as one piece.
#[test]
fn strength_caps_opacity_and_effects_follow_the_others() {
    let mut s = session();
    let (a, b) = (rect(&mut s, 100.0), rect(&mut s, 300.0));
    s.execute("effect.apply", &json!({"effect": "stylize.feather", "ids": [a.0]})).unwrap();
    s.execute("select.set", &json!({"ids": [a.0, b.0]})).unwrap();
    let g = NodeId(s.execute("object.group", &json!({})).unwrap()["id"].as_u64().unwrap());
    s.execute("effect.preset", &json!({"preset": "glow", "strength": 2, "ids": [a.0]})).unwrap();
    let fx = effects(&s, a);
    assert_eq!(fx.iter().map(|e| e.id.as_str()).collect::<Vec<_>>(), ["stylize.feather", "stylize.outerGlow", "stylize.outerGlow"]);
    assert_eq!([num(&fx[1], "opacity"), num(&fx[1], "blur"), num(&fx[2], "opacity"), num(&fx[2], "blur")], [100.0, 8.0, 100.0, 32.0]);
    s.execute("select.set", &json!({"ids": [g.0]})).unwrap();
    s.execute("effect.preset", &json!({"preset": "rimLight"})).unwrap();
    assert_eq!(effects(&s, g).len(), 1, "the group takes the rim light as one piece");
    assert!(effects(&s, b).is_empty());
}

#[test]
fn undo_takes_the_whole_preset_off() {
    let mut s = session();
    let r = rect(&mut s, 100.0);
    let steps = s.doc().unwrap().history.undo.len();
    s.execute("effect.preset", &json!({"preset": "glow"})).unwrap();
    assert_eq!(s.doc().unwrap().history.undo.len(), steps + 1);
    assert_eq!(s.doc().unwrap().history.undo.last().unwrap().label, "Glow");
    s.execute("edit.undo", &json!({})).unwrap();
    assert!(effects(&s, r).is_empty());
}

#[test]
fn bad_presets_are_refused() {
    let mut s = session();
    rect(&mut s, 100.0);
    let m = refusal(&mut s, json!({"preset": "neon"}));
    assert!(m.contains("unknown preset `neon`; the presets are glow, softShadow, rimLight"), "{m}");
    assert!(refusal(&mut s, json!({})).contains("missing `preset`: glow, softShadow, rimLight"));
    assert!(refusal(&mut s, json!({"preset": 1})).contains("`preset` must be one of glow, softShadow, rimLight"));
    assert!(refusal(&mut s, json!({"preset": "glow", "color": "glowing"})).contains("`color` must be a #rrggbb color"));
    for bad in [json!(0), json!(6), json!("1")] {
        let m = refusal(&mut s, json!({"preset": "glow", "strength": bad}));
        assert!(m.contains("`strength` must be a number"), "{m}");
    }
    assert!(refusal(&mut s, json!({"preset": "glow", "ids": [999_999]})).contains("no such object id 999999"));
    assert!(refusal(&mut s, json!({"preset": "glow", "opacity": 50})).contains("unknown parameter `opacity`"));
    s.execute("select.none", &json!({})).unwrap();
    assert!(refusal(&mut s, json!({"preset": "glow"})).contains("select objects or give ids"));
}
