//! Every setting of every kind, at its limits: whatever a scene is allowed to say, the drawing is
//! whole, finite and of bounded size, and nothing panics.
// Integration tests: unwrapping and panicking on failure is fine here, unlike in shipped code (AGENTS.md › Robustness).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use vansoncraft_art::compile::compile;
use vansoncraft_art::scene::Scene;
use vansoncraft_art::spec::{CAMERA, Holds, KINDS, LIGHT, PLACING, Param, STYLE};

/// What to try for a setting: both ends of a range, every word, both switches, and awkward pairs.
fn tries(p: &Param) -> Vec<Value> {
    match p.holds {
        Holds::Num(min, max, _) => vec![json!(min), json!(max)],
        Holds::Word(w) => w.iter().map(|w| json!(w)).collect(),
        Holds::Words(w) => vec![json!(w), json!([])],
        Holds::Switch(_) => vec![json!(true), json!(false)],
        Holds::Color => vec![json!("#000000")],
        Holds::Text => vec![json!("")],
        Holds::Thing => vec![json!("other")],
        Holds::Pairs => vec![json!([]), json!([[0, 0]]), json!([[0, 0], [0, 0], [0, 0]]), json!([[1, 1], [0, 0]])],
    }
}

/// The scene with one thing in it, and what that kind needs beside it.
fn around(kind: &str, setting: Option<(&str, &Value)>) -> Value {
    let mut t = json!({"kind": kind, "id": "it"});
    if let Some((k, v)) = setting {
        t[k] = v.clone();
    }
    let mut things = vec![json!({"kind": "solid", "id": "other"}), t];
    match kind {
        "bouquet" => things.insert(0, json!({"kind": "vase"})),
        "window" | "door" => things.insert(0, json!({"kind": "wall"})),
        _ => {}
    }
    json!({"things": things, "size": [300, 300]})
}

/// What is wrong with the drawing of `v`, if anything. A refusal with a message is right too.
fn wrong(v: &Value, drawn: &AtomicUsize) -> Option<String> {
    let began = Instant::now();
    let Ok(mut scene) = Scene::new(v) else { return None };
    scene.choose();
    let Ok(d) = compile(&scene, None) else { return None };
    drawn.fetch_add(1, Relaxed);
    let pieces: usize = d.units.iter().map(|u| u.pieces.len()).sum();
    if pieces > 20_000 {
        return Some(format!("{pieces} pieces: {v}"));
    }
    for (u, p) in d.units.iter().flat_map(|u| u.pieces.iter().map(move |p| (u, p))) {
        if p.path.bounds().is_some_and(|b| ![b.x0, b.y0, b.x1, b.y1].iter().all(|n| n.is_finite())) || !p.opacity.is_finite() {
            return Some(format!("{}/{} is not finite: {v}", u.key, p.key));
        }
    }
    // Generous: a debug build on a busy machine.
    (began.elapsed() > Duration::from_secs(60)).then(|| format!("took {:?}: {v}", began.elapsed()))
}

fn all(scenes: &[Value]) {
    let drawn = &AtomicUsize::new(0);
    let threads = std::thread::available_parallelism().map_or(2, |n| n.get()).min(8);
    let bad: Vec<String> = std::thread::scope(|s| {
        let runs: Vec<_> = (0..threads)
            .map(|k| s.spawn(move || scenes.iter().skip(k).step_by(threads).filter_map(|v| wrong(v, drawn)).collect::<Vec<_>>()))
            .collect();
        runs.into_iter().flat_map(|r| r.join().unwrap()).collect()
    });
    assert!(bad.is_empty(), "{} of {}:\n{}", bad.len(), scenes.len(), bad.join("\n"));
    // Refusing everything would pass otherwise. The few refusals are of a thing beside itself and the like.
    let (drawn, said) = (drawn.load(Relaxed), scenes.len());
    eprintln!("{drawn} of {said} drew");
    assert!(drawn * 100 >= said * 80, "only {drawn} of {said} drew");
}

#[test]
fn every_setting_of_every_kind_draws_at_its_limits() {
    let mut scenes = vec![];
    for k in KINDS {
        scenes.push(around(k.id, None));
        for p in k.params {
            scenes.extend(tries(p).iter().map(|v| around(k.id, Some((p.name, v)))));
        }
    }
    all(&scenes);
}

#[test]
fn everything_at_once_at_either_end_draws() {
    let mut scenes = vec![];
    for k in KINDS {
        for last in [false, true] {
            let mut v = around(k.id, None);
            let it = v["things"].as_array_mut().unwrap().last_mut().unwrap();
            for p in k.params {
                let t = tries(p);
                it[p.name] = if last { t.last() } else { t.first() }.cloned().unwrap_or_default();
            }
            scenes.push(v);
        }
    }
    all(&scenes);
}

#[test]
fn light_camera_style_and_place_draw_at_their_limits() {
    let mut scenes = vec![];
    for (part, params) in [("light", LIGHT), ("camera", CAMERA), ("style", STYLE)] {
        for p in params {
            for v in tries(p) {
                let mut s = json!({"things": ["window", "table", {"kind": "vase", "on": "table"}, "cat"], "size": [300, 300]});
                s[part] = json!({p.name: v});
                scenes.push(s);
            }
        }
    }
    for kind in ["vase", "child", "tree", "window"] {
        for p in PLACING {
            scenes.extend(tries(p).iter().map(|v| around(kind, Some((p.name, v)))));
        }
    }
    all(&scenes);
}
