//! The drawing helpers for agents (PLAN.md, batch C) through `run_command`, headless: a smooth path
//! through points, a guide layout, an artboard preset and an effect preset.

use serde_json::{Value, json};
use vansoncraft_doc::NodeKind;

use crate::{Backend, Headless, call_tool};

/// `run_command` of `command` with `params`: its reply.
fn run(h: &mut Headless, command: &str, params: Value) -> Value {
    let r = call_tool(h, "run_command", &json!({"command": command, "params": params}));
    assert!(!r.is_error, "{command} {r:?}");
    serde_json::from_str(r.content[0]["text"].as_str().unwrap()).unwrap()
}

fn headless() -> Headless {
    let mut h = Headless::new();
    h.call("engine.execute", json!({"command": "file.new", "params": {"width": 800, "height": 600}})).unwrap();
    h
}

#[test]
fn a_path_through_points_has_an_anchor_at_each() {
    let mut h = headless();
    let points = [[100.0, 400.0], [250.0, 200.0], [400.0, 380.0], [600.0, 150.0]];
    let r = run(&mut h, "path.create", json!({"through": points, "tension": 0.5}));
    let id = vansoncraft_doc::NodeId(r["id"].as_u64().unwrap());
    let d = &h.session.doc().unwrap().doc;
    let NodeKind::Path { path, .. } = &d.node(id).unwrap().kind else { panic!("not a path") };
    let anchors: Vec<[f64; 2]> = path.subpaths[0].anchors.iter().map(|a| [a.p.x, a.p.y]).collect();
    assert_eq!(anchors, points);
    assert!(path.subpaths[0].anchors[1].has_in() && path.subpaths[0].anchors[1].has_out());
    // A bad point is the command's error, not a crash.
    let bad = call_tool(&mut h, "run_command", &json!({"command": "path.create", "params": {"through": [[0, 0], ["x", 1]]}}));
    assert!(bad.is_error, "{bad:?}");
}

#[test]
fn a_guide_layout_lays_out_thirds() {
    let mut h = headless();
    let r = run(&mut h, "guide.layout", json!({"kind": "thirds"}));
    assert_eq!(r["guides"].as_array().unwrap().len(), 4, "{r}");
    let list = run(&mut h, "guide.list", json!({}));
    let mut pos: Vec<f64> = list.as_array().unwrap().iter().filter(|g| g["vertical"] == false).map(|g| g["pos"].as_f64().unwrap()).collect();
    pos.sort_by(f64::total_cmp);
    assert_eq!(pos, [200.0, 400.0]);
}

#[test]
fn an_artboard_preset_makes_a_business_card_with_its_bleed() {
    let mut h = headless();
    let list = run(&mut h, "artboard.presets", json!({}));
    assert_eq!(list["presets"].as_array().unwrap().len(), 9);
    let r = run(&mut h, "artboard.preset", json!({"preset": "business-card"}));
    let mm = 72.0 / 25.4;
    let board = &h.session.doc().unwrap().doc.artboards[r["index"].as_u64().unwrap() as usize];
    assert!((board.rect.width() - 90.0 * mm).abs() < 1e-9 && (board.rect.height() - 54.0 * mm).abs() < 1e-9, "{:?}", board.rect);
    assert_eq!(r["bleedSet"], true);
    assert_eq!(h.session.doc().unwrap().doc.setup.bleed, [3.0 * mm; 4]);
}

#[test]
fn an_effect_preset_adds_a_soft_shadow_and_undo_takes_it_off() {
    let mut h = headless();
    let id = run(&mut h, "shape.rectangle", json!({"x": 100, "y": 100, "width": 200, "height": 100}))["id"].clone();
    let r = run(&mut h, "effect.preset", json!({"preset": "softShadow", "ids": [id]}));
    assert_eq!(r["effects"][0]["id"], "stylize.dropShadow", "{r}");
    let node = |h: &Headless| h.session.doc().unwrap().doc.node(vansoncraft_doc::NodeId(id.as_u64().unwrap())).unwrap().appearance.effects.clone();
    assert_eq!(node(&h).len(), 1);
    assert_eq!(node(&h)[0].params["blur"], 18.0);
    run(&mut h, "edit.undo", json!({}));
    assert!(node(&h).is_empty());
    // An unknown preset is refused with the presets it takes.
    let bad = call_tool(&mut h, "run_command", &json!({"command": "effect.preset", "params": {"preset": "neon"}}));
    assert!(bad.is_error && format!("{:?}", bad.content).contains("glow, softShadow, rimLight"), "{bad:?}");
}
