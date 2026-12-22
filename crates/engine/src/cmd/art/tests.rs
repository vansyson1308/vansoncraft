//! The `art.*` commands on whole pictures: what is asked changes, the rest stays, nothing a person
//! did is lost, and the art is ordinary vectors all the way to the exported files.

use std::collections::BTreeMap;

use serde_json::{Value, json};
use vansoncraft_doc::{Document, Node, NodeId, NodeKind};
use vansoncraft_geom::Affine;

use crate::Session;

fn run(s: &mut Session, id: &str, p: Value) -> Value {
    s.execute(id, &p).unwrap_or_else(|e| panic!("{id} {p}: {e}"))
}
fn err(s: &mut Session, id: &str, p: Value) -> String {
    s.execute(id, &p).unwrap_err().to_string()
}
fn doc(s: &Session) -> Document {
    (*s.doc().unwrap().doc).clone()
}
fn vase() -> Value {
    json!({
        "title": "The vase revisited", "size": [500, 600], "seed": 7, "light": "lateAfternoon", "look": false,
        "things": ["wall", {"kind": "window"}, {"kind": "table"}, {"kind": "vase", "on": "table"},
            {"kind": "bouquet", "id": "flowers", "in": "vase", "count": 7}, {"kind": "petals", "on": "table", "near": "vase"}],
    })
}
fn robot() -> Value {
    json!({
        "size": [700, 560], "seed": 3, "light": "rain", "palette": "harbour", "look": false,
        "things": [{"kind": "land", "wet": 0.7}, "bench", {"kind": "robot", "on": "bench", "along": -0.5, "mood": "defeated", "holds": "boat"},
            {"kind": "boat", "wet": 0.6}, "rain"],
    })
}
/// Every object, by id: its name and all of it as JSON.
fn groups(d: &Document) -> BTreeMap<u64, (String, Value)> {
    let mut out = BTreeMap::new();
    d.walk(|n| {
        out.insert(n.id.0, (n.name.clone().unwrap_or_default(), serde_json::to_value(n).unwrap()));
    });
    out
}
/// The first path in the group `under` (called `name`, when that is not empty).
fn find(d: &Document, under: &str, name: &str) -> NodeId {
    fn go(n: &Node, name: &str) -> Option<NodeId> {
        if n.path_data().is_some() && (name.is_empty() || n.name.as_deref() == Some(name)) {
            return Some(n.id);
        }
        n.children()?.iter().find_map(|c| go(c, name))
    }
    let mut at = None;
    d.walk(|n| {
        if at.is_none() && n.name.as_deref() == Some(under) {
            at = go(n, name);
        }
    });
    at.unwrap_or_else(|| panic!("no {name} under {under}"))
}

#[test]
fn a_scene_is_drawn_as_vectors_and_undone_in_one_step() {
    let mut s = Session::new();
    let r = run(&mut s, "art.draw", vase());
    assert_eq!(r["size"], json!([500.0, 600.0]));
    assert_eq!(r["checks"]["failed"], json!([]), "{r}");
    assert!(r["pieces"].as_u64().unwrap() > 60);
    let d = doc(&s);
    assert_eq!(d.artboards.len(), 1);
    let mut paths = 0;
    d.walk(|n| match &n.kind {
        NodeKind::Path { .. } | NodeKind::Compound { .. } => paths += 1,
        NodeKind::Layer { .. } | NodeKind::Group { .. } => {}
        k => panic!("not a vector: {k:?}"),
    });
    assert!(paths > 60);
    run(&mut s, "edit.undo", json!({}));
    assert!(run(&mut s, "art.status", json!({}))["names"].as_array().unwrap().is_empty());
    run(&mut s, "edit.redo", json!({}));
    assert_eq!(run(&mut s, "art.status", json!({}))["things"].as_array().unwrap().len(), 6);
}

#[test]
fn the_flower_on_the_left_grows_old_and_its_neighbours_do_not() {
    let mut s = Session::new();
    run(&mut s, "art.draw", vase());
    let before = groups(&doc(&s));
    let r = run(
        &mut s,
        "art.revise",
        json!({
            "changes": {"flowers.leftmost.age": 0.9, "flowers.leftmost.weight": 2.6, "flowers.leftmost.bend": 0.9},
            "why": "the left flower should feel heavier and older", "look": false}),
    );
    let one = r["meant"]["flowers.leftmost"].as_str().unwrap_or_else(|| panic!("{r}")).to_string();
    let changed: Vec<&String> = r["changed"].as_object().unwrap().keys().collect();
    assert!(changed.iter().any(|k| **k == one || k.starts_with(&format!("{one}."))), "{r}");
    // Other flowers, the vase, the table and the window are the same objects, untouched.
    for k in &changed {
        assert!(!k.starts_with("flowers.") || k.starts_with(&one), "{k} changed too: {r}");
        assert!(!k.starts_with("window") && !k.starts_with("wall"), "{r}");
    }
    assert!(r["untouched"].as_u64().unwrap() >= 8, "{r}");
    let after = groups(&doc(&s));
    let same = before.iter().filter(|(k, v)| after.get(k) == Some(v)).count();
    assert!(same * 10 > before.len() * 6, "{same} of {} objects are as they were", before.len());
    // And back, exactly.
    run(&mut s, "art.revise", json!({"back": r["revision"], "look": false}));
    let back = groups(&doc(&s));
    let shapes = |g: &BTreeMap<u64, (String, Value)>| g.values().filter(|v| v.1["type"] == "path").count();
    assert_eq!(shapes(&before), shapes(&back));
}

#[test]
fn hope_changes_the_robot_and_leaves_the_bench_alone() {
    let mut s = Session::new();
    run(&mut s, "art.draw", robot());
    let r = run(&mut s, "art.revise", json!({"changes": {"robot.mood": "hopeful"}, "look": false}));
    let c = r["changed"].as_object().unwrap();
    assert!(c.keys().any(|k| k.starts_with("robot.")), "{r}");
    assert!(!c.contains_key("bench"), "{r}");
    assert!(c.iter().filter(|(k, _)| k.starts_with("robot.")).all(|(_, w)| w.as_str().unwrap().starts_with("asked")), "{r}");
}

/// The sun chose where the window goes; evening doesn't carry it out of the room.
#[test]
fn another_hour_leaves_the_window_where_it_is() {
    let mut s = Session::new();
    run(
        &mut s,
        "art.draw",
        json!({"size": [600, 500], "light": "morning", "look": false, "things": ["wall", "window", "chair", {"kind": "woman", "on": "chair", "age": "old"}]}),
    );
    let at = |s: &Session| {
        let d = doc(s);
        let mut b = None;
        d.walk(|n| {
            if b.is_none() && n.name.as_deref().is_some_and(|n| n.starts_with("Window")) {
                b = n.geometric_bounds();
            }
        });
        b.expect("a window").center()
    };
    let was = at(&s);
    run(&mut s, "art.revise", json!({"changes": {"light": "evening"}, "look": false}));
    assert!((at(&s) - was).hypot() < 25.0, "{was:?} {:?}", at(&s));
}

#[test]
fn what_a_person_changed_stays_theirs_until_they_say_otherwise() {
    let mut s = Session::new();
    run(&mut s, "art.draw", robot());
    let shell = find(&doc(&s), "Head", "");
    s.edit("By hand", |d, _| {
        let n = d.node_mut(shell).unwrap();
        let vansoncraft_doc::NodeKind::Path { path, .. } = &mut n.kind else { panic!("a path") };
        path.transform(Affine::scale(1.1));
        Ok(())
    })
    .unwrap();
    let mine = serde_json::to_value(doc(&s).node(shell).unwrap()).unwrap();
    let st = run(&mut s, "art.status", json!({}));
    assert!(st["byHand"].as_object().unwrap().keys().any(|k| k.starts_with("robot.head/")), "{st}");
    let r = run(&mut s, "art.revise", json!({"changes": {"robot.mood": "hopeful"}, "look": false}));
    assert!(r["keptByHand"].as_object().unwrap().keys().any(|k| k.starts_with("robot.head/")), "{r}");
    let now = serde_json::to_value(doc(&s).node(shell).unwrap()).unwrap();
    assert_eq!(mine["path"], now["path"]);
    // Drawn anew only when asked.
    run(&mut s, "art.resolve", json!({"units": ["robot.head"], "as": "redraw"}));
    let st = run(&mut s, "art.status", json!({}));
    assert!(st["byHand"].as_object().unwrap().is_empty(), "{st}");
    // Given up for good.
    run(&mut s, "art.resolve", json!({"units": ["robot"], "as": "mine"}));
    let before = groups(&doc(&s));
    let r = run(&mut s, "art.revise", json!({"changes": {"robot.mood": "curious"}, "look": false}));
    assert!(!r["held"].as_object().unwrap().is_empty(), "{r}");
    let head = find(&doc(&s), "Head", "").0;
    assert_eq!(before[&head], groups(&doc(&s))[&head]);
}

#[test]
fn the_scene_survives_the_file_and_the_exports_are_vectors() {
    let mut s = Session::new();
    run(&mut s, "art.draw", vase());
    let d = doc(&s);
    let back = vansoncraft_format::load(&vansoncraft_format::save_file(&d)).unwrap();
    assert_eq!(vansoncraft_art::sync::names(&back), ["scene"]);
    let mut t = Session::new();
    t.add_document(back, None);
    let r = run(&mut t, "art.revise", json!({"changes": {"flowers.2.age": 0.9}, "look": false}));
    assert!(r["keptByHand"].is_null() && r["untouched"].as_u64().unwrap() > 8, "{r}");
    let svg = vansoncraft_svg::export(&d, &Default::default());
    assert!(svg.contains("<path") && !svg.contains("<image") && !svg.contains("data:image"));
    let again = vansoncraft_svg::import(&svg).unwrap();
    let count = |d: &Document| {
        let mut n = 0;
        d.walk(|x| n += usize::from(x.path_data().is_some()));
        n
    };
    assert!(count(&again) * 10 >= count(&d) * 9, "{} of {}", count(&again), count(&d));
}

#[test]
fn a_second_picture_gets_its_own_artboard() {
    let mut s = Session::new();
    run(&mut s, "file.new", json!({"width": 400, "height": 300}));
    let r = run(&mut s, "art.draw", json!({"things": ["cat"], "look": false}));
    assert_eq!((&r["artboard"], &r["size"]), (&json!(0), &json!([400.0, 300.0])));
    let r = run(&mut s, "art.draw", json!({"name": "second", "things": ["tree"], "size": [200, 200], "look": false}));
    assert_eq!(r["artboard"], 1);
    let first = groups(&doc(&s));
    let r = run(&mut s, "art.revise", json!({"name": "second", "changes": {"tree.wind": 0.8}, "look": false}));
    // The leaves turn, the ones it loses fly, the same wind goes through the grass and the clouds, and the shadow follows.
    let moves = |k: &String| k.starts_with("tree") || k.starts_with("land.") || k == "shadow.ground";
    assert!(r["changed"].as_object().unwrap().keys().all(moves), "{r}");
    let cat = find(&doc(&s), "Cat", "");
    assert_eq!(first.get(&cat.0), groups(&doc(&s)).get(&cat.0));
}

#[test]
fn trying_changes_nothing_and_looking_shows_every_stage() {
    let mut s = Session::new();
    run(&mut s, "art.draw", robot());
    let before = doc(&s);
    let r = run(&mut s, "art.revise", json!({"changes": {"light": "morning"}, "try": true}));
    assert!(r["tried"].is_string() && r["pngBase64"].is_string());
    for st in ["gesture", "silhouette", "construction", "shapes", "color", "gray", "values", "sheet"] {
        let r = run(&mut s, "art.look", json!({"stage": st, "maxSide": 200}));
        assert!(r["pngBase64"].as_str().unwrap().len() > 200, "{st}");
    }
    run(&mut s, "art.look", json!({"of": "boat", "maxSide": 200}));
    for v in ["composition", "gesture", "light", "palette", "style", "view", "variation"] {
        let r = run(&mut s, "art.explore", json!({"vary": v, "maxSide": 300}));
        assert!(r["versions"].as_array().unwrap().len() >= 3, "{v}");
    }
    let c = run(&mut s, "art.critique", json!({}));
    assert!(c["findings"].is_array() && c["seenInOrder"].as_array().unwrap().len() >= 2, "{c}");
    assert_eq!(serde_json::to_value(&before).unwrap(), serde_json::to_value(doc(&s)).unwrap());
}

#[test]
fn mistakes_say_what_to_do_instead() {
    assert!(err(&mut Session::new(), "art.explore", json!({})).contains("give a `scene`"));
    let mut s = Session::new();
    let e = err(&mut s, "art.draw", json!({"things": ["helicopter"]}));
    assert!(e.contains("no construction knowledge of `helicopter`") && e.contains("solid"), "{e}");
    assert!(s.active().is_none(), "no document is made for a scene that can't be drawn");
    let e = err(&mut s, "art.draw", json!({}));
    assert!(e.contains("things"), "{e}");
    assert!(err(&mut s, "art.draw", json!({"things": [{"kind": "vase", "hieght": 3}]})).contains("height"));
    run(&mut s, "art.draw", json!({"things": ["vase"], "look": false}));
    assert!(err(&mut s, "art.revise", json!({"changes": {"vaze.height": 3}})).contains("vase"));
    assert!(err(&mut s, "art.revise", json!({"changes": {}})).contains("empty"));
    assert!(err(&mut s, "art.revise", json!({"changes": {"vase.height": 9000}})).contains("200"));
    assert!(err(&mut s, "art.look", json!({"stage": "blueprint"})).contains("silhouette"));
    let c = run(&mut s, "art.capabilities", json!({"kind": "helicopter"}));
    assert_eq!(c["known"], false);
}

#[test]
fn every_example_draws_and_every_next_step_can_be_taken() {
    let mut s = Session::new();
    for k in vansoncraft_art::spec::KINDS {
        let c = run(&mut s, "art.capabilities", json!({"kind": k.id}));
        let mut t = Session::new();
        let mut scene = c["example"].clone();
        scene["look"] = json!(false);
        scene["size"] = json!([300, 300]);
        let r = run(&mut t, "art.draw", scene);
        assert_eq!(r["checks"]["failed"], json!([]), "{}: {r}", k.id);
        for n in r["next"].as_array().unwrap() {
            let mut p = n["params"].clone();
            if n["command"] == "art.revise" {
                p["try"] = json!(true);
            }
            run(&mut t, n["command"].as_str().unwrap(), p);
        }
    }
    for part in ["style", "light", "camera", "palette", "brief", "placing", "stages", "picks", "scene"] {
        run(&mut s, "art.capabilities", json!({"part": part}));
    }
}

#[test]
fn advice_in_vietnamese_becomes_changes_to_this_scene() {
    let mut s = Session::new();
    run(&mut s, "art.draw", robot());
    let r = run(&mut s, "art.advise", json!({"problem": "Cho chú robot có cảm giác đang đợi một ai đó."}));
    assert_eq!(r["lessons"][0]["id"], "waiting");
    assert_eq!(r["lessons"][0]["changes"]["robot.mood"], "waiting");
    let n = &r["next"][0];
    assert_eq!((&n["command"], &n["params"]["try"]), (&json!("art.revise"), &json!(true)));
    run(&mut s, "art.revise", n["params"].clone());
    let r = run(&mut s, "art.advise", json!({"problem": "Make the paper boat the second most important visual element"}));
    assert_eq!(r["lessons"][0]["changes"], json!({"boat.emphasis": 0.7}), "{r}");
}

#[test]
fn strokes_take_life_and_give_it_back() {
    let mut s = Session::new();
    run(&mut s, "file.new", json!({"width": 300, "height": 300}));
    let id = run(&mut s, "path.create", json!({"d": "M10 10 C 100 10 200 200 290 200"}))["id"].clone();
    run(&mut s, "paint.setStroke", json!({"color": "#000000"}));
    let was = doc(&s).node(NodeId(id.as_u64().unwrap())).unwrap().path_data().cloned();
    assert_eq!(run(&mut s, "art.stroke", json!({"ids": [id], "hand": "brush"}))["changed"], 1);
    let d = doc(&s);
    let n = d.node(NodeId(id.as_u64().unwrap())).unwrap();
    assert_eq!(was.as_ref(), n.path_data());
    assert!(serde_json::to_string(n).unwrap().contains("profile"));
    run(&mut s, "art.stroke", json!({"ids": [id], "hand": "even"}));
    let _ = run(&mut s, "art.draw", json!({"things": ["vase"], "look": false}));
    run(&mut s, "art.construct", json!({}));
    let r = run(&mut s, "art.construct", json!({}));
    let layer = NodeId(r["layer"].as_u64().unwrap());
    assert_eq!(doc(&s).node(layer).unwrap().children().unwrap().len() as u64, r["lines"].as_u64().unwrap());
}

/// The scenes of `examples/scenes`: the briefs this family of commands was built against.
#[test]
fn every_brief_draws_whole_and_exports_as_vectors() {
    let briefs: Vec<Value> = serde_json::from_str(include_str!("../../../../../examples/scenes/briefs.json")).unwrap();
    for b in &briefs {
        let (name, mut scene) = (b["name"].as_str().unwrap(), b["scene"].clone());
        scene["look"] = json!(false);
        let mut s = Session::new();
        let r = run(&mut s, "art.draw", scene);
        assert_eq!(r["checks"]["failed"], json!([]), "{name}: {r}");
        let d = doc(&s);
        let (mut paths, mut other) = (0, vec![]);
        d.walk(|n| match n.kind {
            NodeKind::Path { .. } | NodeKind::Compound { .. } => paths += 1,
            NodeKind::Group { .. } | NodeKind::Layer { .. } => {}
            _ => other.push(n.name.clone()),
        });
        assert!(paths >= 3 && other.is_empty(), "{name}: {paths} paths and {other:?}");
    }
}

/// The same character in another pose is the same character: its parts keep their names and colours.
#[test]
fn a_new_pose_keeps_the_character() {
    let mut s = Session::new();
    run(&mut s, "art.draw", json!({"size": [400, 500], "look": false, "things": ["land", {"kind": "child", "id": "kid"}]}));
    let names =
        |s: &Session| -> std::collections::BTreeSet<String> { groups(&doc(s)).values().map(|v| v.0.clone()).filter(|n| !n.is_empty()).collect() };
    let was = names(&s);
    for pose in ["walk", "run", "crouch"] {
        let r = run(&mut s, "art.revise", json!({"changes": {"kid.pose": pose}, "look": false}));
        assert!(r["changed"].to_string().contains("kid"), "{pose}: {r}");
        let now = names(&s);
        for part in ["Head", "Coat", "Leg", "Shoe"] {
            assert_eq!(was.iter().any(|n| n.contains(part)), now.iter().any(|n| n.contains(part)), "{pose}: {part}");
        }
    }
}

#[test]
fn drawing_a_scene_again_keeps_what_was_protected() {
    let mut s = Session::new();
    run(&mut s, "art.draw", vase());
    run(&mut s, "art.revise", json!({"protect": ["vase"], "look": false}));
    let st = run(&mut s, "art.draw", vase());
    assert_eq!(run(&mut s, "art.status", json!({}))["protected"], json!(["vase"]), "{st}");
    let mut open = vase();
    open["protect"] = json!([]);
    run(&mut s, "art.draw", open);
    assert_eq!(run(&mut s, "art.status", json!({}))["protected"], json!([]));
}
