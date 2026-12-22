//! `howto` (batch B of the 0.26.0 plan): every recipe runs as written, step by step, on a fresh
//! document, and its result is checked against what its title says, so a recipe that stops working
//! fails here before an agent follows it.

use serde_json::{Value, json};

use super::{call, server, text_of};
use crate::howto::{FOLDER, RECIPES};

#[test]
fn every_recipe_runs_as_written() {
    let dir = super::tmp("howto");
    std::fs::create_dir_all(&dir).unwrap();
    let folder = dir.to_string_lossy().replace('\\', "/");
    assert!(RECIPES.len() >= 10, "{} recipes", RECIPES.len());
    for (r, recipe) in RECIPES.iter().enumerate() {
        let mut s = server();
        let v: Value = serde_json::from_str(&text_of(&call(&mut s, 1, "howto", json!({"topic": recipe.topic})))).unwrap();
        let steps = v["steps"].as_array().unwrap_or_else(|| panic!("{}: {v}", recipe.topic));
        assert!(!steps.is_empty(), "{}", recipe.topic);
        for (i, step) in steps.iter().enumerate() {
            let tool = step["tool"].as_str().unwrap();
            assert!(step["why"].as_str().is_some_and(|w| !w.is_empty()), "{} step {i} says why", recipe.topic);
            let args: Value = serde_json::from_str(&step["arguments"].to_string().replace(FOLDER, &folder)).unwrap();
            let reply = call(&mut s, 100 * r as u64 + i as u64 + 2, tool, args);
            assert_ne!(reply["isError"], true, "{} step {i} ({tool}): {reply}", recipe.topic);
        }
        does_what_it_says(&mut s, recipe.topic);
    }
    assert!(dir.join("art.png").is_file(), "the export recipe wrote its file");
}

#[test]
fn howto_lists_its_topics_and_names_them_for_an_unknown_one() {
    let mut s = server();
    let v: Value = serde_json::from_str(&text_of(&call(&mut s, 1, "howto", json!({})))).unwrap();
    let topics: Vec<&str> = v["topics"].as_array().unwrap().iter().map(|t| t["topic"].as_str().unwrap()).collect();
    assert_eq!(topics.len(), RECIPES.len());
    assert!(topics.contains(&"soft-glow") && topics.contains(&"clip-art"), "{topics:?}");
    let r = call(&mut s, 2, "howto", json!({"topic": "teleport"}));
    assert_eq!(r["isError"], true, "{r}");
    assert!(text_of(&r).contains("soft-glow"), "names the topics: {r}");
    let r = call(&mut s, 3, "howto", json!({"topic": 3}));
    assert!(r["isError"] == true && text_of(&r).contains("`topic` must be"), "{r}");
    // Each topic is unique, and every recipe's steps are JSON with a tool and arguments.
    let mut seen = std::collections::HashSet::new();
    for recipe in RECIPES {
        assert!(seen.insert(recipe.topic), "{} twice", recipe.topic);
        let steps: Value = serde_json::from_str(recipe.steps).unwrap();
        assert!(steps.as_array().unwrap().iter().all(|s| s["tool"].is_string() && s["arguments"].is_object()), "{}", recipe.topic);
    }
}

/// Every object of the active document, depth first, as `doc_inspect` lists them.
fn objects(s: &mut crate::Server) -> Vec<Value> {
    fn walk(n: &Value, out: &mut Vec<Value>) {
        if n["kind"] != "Layer" {
            out.push(n.clone());
        }
        for c in n["children"].as_array().into_iter().flatten() {
            walk(c, out);
        }
    }
    let v: Value = serde_json::from_str(&text_of(&call(s, 900, "doc_inspect", json!({})))).unwrap();
    let mut out = vec![];
    for l in v["layers"].as_array().unwrap() {
        walk(l, &mut out);
    }
    out
}

fn of_kind(all: &[Value], kind: &str) -> Vec<Value> {
    all.iter().filter(|n| n["kind"] == kind).cloned().collect()
}

fn centre(n: &Value) -> (f64, f64) {
    let b = &n["bounds"];
    (b["x"].as_f64().unwrap() + b["width"].as_f64().unwrap() / 2.0, b["y"].as_f64().unwrap() + b["height"].as_f64().unwrap() / 2.0)
}

/// The active document as its file holds it.
fn doc_json(s: &mut crate::Server) -> String {
    text_of(&call(s, 901, "run_command", json!({"command": "document.json", "params": {}})))
}

/// What each recipe's title says it makes, checked on the document it left.
fn does_what_it_says(s: &mut crate::Server, topic: &str) {
    let all = objects(s);
    match topic {
        "soft-glow" => {
            let glow = &of_kind(&all, "Ellipse")[0]["fillPaint"]["gradient"];
            assert_eq!(glow["kind"], "radial", "{glow}");
            // Fitted to the 300 x 180 ellipse: an aspect other than a circle's.
            assert!(glow["aspect"].as_f64().is_some_and(|a| (a - 60.0).abs() < 0.5), "fits the ellipse: {glow}");
        }
        "drop-shadow" => assert!(doc_json(s).contains("stylize.dropShadow"), "the card has the effect"),
        "outer-glow" => {
            let doc = doc_json(s);
            assert!(doc.contains("stylize.outerGlow") && doc.contains("normal"), "a glow that shows on white");
        }
        "center-on-artboard" => {
            let (x, y) = centre(&of_kind(&all, "Type")[0]);
            assert!((x - 306.0).abs() < 0.5 && (y - 396.0).abs() < 0.5, "centred on the 612 x 792 artboard: {x}, {y}");
        }
        "unite-shapes" => assert_eq!((all.len(), all[0]["kind"].clone()), (1, json!("Path")), "one path: {all:?}"),
        "clip-art" => {
            let group = &of_kind(&all, "Clip Group")[0];
            let clip = &group["children"].as_array().unwrap().last().unwrap()["id"];
            let clip = all.iter().find(|n| &n["id"] == clip).unwrap();
            assert_eq!(clip["fill"], "None", "the circle clips, unpainted: {group}");
            assert_eq!(group["children"].as_array().unwrap().len(), 2, "the two shapes only: {group}");
        }
        "radial-repeat" => assert_eq!(of_kind(&all, "Radial Repeat").len(), 1, "{all:?}"),
        "atomic-batch" => assert!(all.is_empty(), "one undo took the whole batch back: {all:?}"),
        "draw-a-scene" => {
            let doc = doc_json(s);
            assert!(doc.contains("Flower 1") && !doc.contains("\"Image\""), "flowers drawn as vectors, no bitmap");
        }
        "check-before-export" => {}
        "move-and-copy" => {
            let hexagons = of_kind(&all, "Polygon");
            assert_eq!(hexagons.len(), 2, "the original and the copy: {all:?}");
            let (a, b) = (centre(&hexagons[0]), centre(&hexagons[1]));
            assert!(((a.0 - b.0).abs() - 120.0).abs() < 0.5 && (a.1 - b.1).abs() < 0.5, "moved 120 pt: {a:?} {b:?}");
        }
        other => panic!("no check for the recipe `{other}`: add one"),
    }
}

/// `howto` needs no backend: under `--launch` it doesn't start the app or ask its window.
#[test]
fn howto_never_prepares_the_backend() {
    struct Unreachable;
    impl crate::Backend for Unreachable {
        fn call(&mut self, method: &str, _: Value) -> Result<Value, String> {
            Err(format!("called {method}"))
        }
        fn has_ui(&self) -> bool {
            false
        }
        fn describe(&self) -> String {
            "unreachable".into()
        }
        fn prepare(&mut self) -> Result<(), String> {
            Err("prepared".into())
        }
    }
    let r = crate::tools::call_tool(&mut Unreachable, "howto", &json!({"topic": "soft-glow"}));
    assert!(!r.is_error, "{:?}", r.content);
}
