//! The `art.*` queries that say what can be drawn, what is wrong and what to try.

use serde_json::{Map, Value, json};
use vansoncraft_art::scene::Scene;
use vansoncraft_art::select::PICKS;
use vansoncraft_art::spec::{self, KINDS, Kind};
use vansoncraft_art::{lessons, select, sync, things, tone};

use super::draw::{parts, preview, scene_in};
use super::images::{self, WORDS};
use super::{about, bad, kept, name_of, next, no, on, paths};
use crate::cmd::study::whole;
use crate::cmd::{str_param, text_param};
use crate::{Result, Session};

fn example(k: &Kind) -> Value {
    match k.id {
        "vase" => json!({"things": ["wall", "table", {"kind": "vase", "on": "table", "form": "bottle"}], "light": "lateAfternoon"}),
        "bouquet" => {
            json!({"things": ["table", {"kind": "vase", "on": "table"}, {"kind": "bouquet", "id": "flowers", "in": "vase", "count": 7, "members": {"2": {"age": 0.8}}}]})
        }
        "petals" => json!({"things": ["table", {"kind": "vase", "on": "table"}, {"kind": "petals", "on": "table", "near": "vase"}]}),
        "figure" => json!({"things": ["bench", {"kind": "robot", "on": "bench", "along": -0.5, "mood": "waiting"}], "light": "rain"}),
        "boat" => json!({"things": ["bench", {"kind": "robot", "on": "bench", "holds": "boat"}, "boat"]}),
        "umbrella" => {
            json!({"things": ["land", {"kind": "man", "id": "father", "holds": "umbrella"}, {"kind": "child", "id": "child", "near": "father"}, {"kind": "umbrella", "over": "child"}, "rain"], "light": "rain"})
        }
        "bag" => json!({"things": [{"kind": "child", "id": "child", "holds": "bag", "pose": "walk"}, {"kind": "bag", "size": 80}]}),
        "mark" => json!({"things": [{"kind": "mark", "idea": "orbit"}], "style": "minimal"}),
        "solid" => json!({"things": [{"kind": "solid", "id": "piano", "shape": "box", "width": 150, "height": 110, "depth": 60, "stands": "piano"}]}),
        "cat" => json!({"things": ["land", {"kind": "cat", "pose": "crouch", "looksAt": "boat"}, {"kind": "boat", "near": "cat", "gap": 60}]}),
        id => json!({"things": [id]}),
    }
}

/// `art.capabilities`.
pub(super) fn capabilities(_: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "art.capabilities";
    if let Some(w) = text_param(p, "kind", C)? {
        let Some(k) = spec::kind(w) else {
            let near = spec::nearest(w, KINDS.iter().map(|k| k.id));
            return Ok(json!({
                "kind": w, "known": false,
                "says": format!("the engine has no construction knowledge of `{w}`{}", near.map_or_else(String::new, |n| format!("; did you mean `{n}`?"))),
                "instead": [
                    "use {\"kind\": \"solid\", \"shape\": \"box|cylinder|ball|cone\", \"stands\": \"…\"}: its mass, perspective, light and shadow will be right, and it can be finished by hand",
                    "draw it with the lower-level tools (draw_path, svg_insert, study.construct) on top of the scene",
                ],
                "knows": KINDS.iter().map(|k| k.id).collect::<Vec<_>>(),
            }));
        };
        let mut o = json!({
            "kind": k.id, "known": true, "is": k.doc, "alsoCalled": k.also, "settings": spec::describe(k.params),
            "placing": "on, near, side, gap, along, x, y, z, turn, emphasis (art.capabilities {\"part\": \"placing\"})", "example": example(k),
        });
        if !k.members.is_empty() {
            o["members"] = spec::describe(k.members);
            o["membersAre"] = json!(format!("one of them is \"{}.2.age\", or by where it is: \"{}.leftmost.age\"", k.id, k.id));
        }
        return Ok(o);
    }
    let named = |it: &mut dyn Iterator<Item = (&'static str, &'static str)>| it.map(|(a, b)| (a.to_string(), Value::from(b))).collect::<Map<_, _>>();
    match text_param(p, "part", C)? {
        None => Ok(json!({
            "kinds": KINDS.iter().map(|k| (k.id.to_string(), Value::from(k.doc))).collect::<Map<_, _>>(),
            "parts": ["style", "light", "camera", "palette", "brief", "placing", "stages", "picks", "scene"],
            "example": {"things": ["wall", {"kind": "window"}, "table", {"kind": "vase", "on": "table"}, {"kind": "bouquet", "id": "flowers", "in": "vase", "count": 8}], "light": "lateAfternoon"},
            "units": "sizes in cm, angles in degrees, shares from 0 to 1; the page is in points",
            "limits": [
                "figures are simplified: no hands in detail, no close-up faces, no likeness of a real person",
                "a kind that isn't listed is refused by name: use `solid` as a stand-in or draw it with the lower-level tools",
                "it can measure balance, contact, contrast and overlap; it cannot tell whether a picture moves anyone",
            ],
            "next": [next("art.capabilities", json!({"kind": "vase"}), "the settings of one kind"), next("art.draw", json!({"things": ["table", {"kind": "vase", "on": "table"}]}), "draw something small first")],
        })),
        Some("style") => Ok(json!({"part": "style", "settings": spec::describe(spec::STYLE)})),
        Some("light") => Ok(json!({"part": "light", "settings": spec::describe(spec::LIGHT), "times": named(&mut tone::light_names())})),
        Some("camera") => Ok(json!({"part": "camera", "settings": spec::describe(spec::CAMERA)})),
        Some("palette") => Ok(
            json!({"part": "palette", "names": named(&mut tone::palette_names()), "roles": named(&mut tone::ROLES.iter().copied()), "example": {"palette": {"name": "clay", "roles": {"accent": "#b8432f"}}}}),
        ),
        Some("brief") => Ok(json!({"part": "brief", "settings": spec::describe(spec::BRIEF)})),
        Some("placing") => Ok(json!({"part": "placing", "settings": spec::describe(spec::PLACING)})),
        Some("stages") => Ok(json!({"part": "stages", "stages": named(&mut WORDS.iter().copied())})),
        Some("picks") => {
            Ok(json!({"part": "picks", "picks": named(&mut PICKS.iter().map(|q| (q.0, q.2))), "example": {"flowers.leftmost.age": 0.8}}))
        }
        Some("scene") => Ok(json!({"part": "scene", "keys": {
            "things": "what is in the picture", "brief": "why it is made", "style": "how it is drawn", "light": "the hour", "palette": "local colours by role",
            "camera": "where we stand", "size": "[width, height] in points", "seed": "a whole number: another natural variation", "title": "text", "protect": "ids left as they are"}})),
        Some(o) => Err(bad(C, format!("`part` must be style, light, camera, palette, brief, placing, stages, picks or scene, not `{o}`"))),
    }
}

/// One version: what it is after and the changes that make it.
type Version = (String, Map<String, Value>);

fn version(idea: &str, changes: Value) -> Version {
    (idea.to_string(), changes.as_object().cloned().unwrap_or_default())
}

fn compositions() -> Vec<Version> {
    vec![
        version("as it is", json!({})),
        version("small in a large quiet space, off to the left", json!({"camera.placeX": 0.3, "camera.placeY": 0.62, "camera.fill": 0.34})),
        version("close: the subject fills the picture", json!({"camera.placeX": 0.5, "camera.placeY": 0.5, "camera.fill": 0.82})),
        version(
            "low and to the right, looking down a little",
            json!({"camera.view": "high", "camera.placeX": 0.66, "camera.placeY": 0.6, "camera.fill": 0.5}),
        ),
    ]
}

/// Different readings of the same moment by the body alone.
fn gestures(scene: &Scene) -> Vec<Version> {
    let mut v = vec![version("as it is", json!({}))];
    let Some(t) = scene.first("figure") else {
        if let Some(b) = scene.first("bouquet") {
            let k = |s: &str| format!("{}.{s}", b.id);
            v.push(version("gathered, reaching up", json!({k("spread"): 0.35, k("lean"): 0.0, k("age"): 0.2})));
            v.push(version("thrown wide, some of them tired", json!({k("spread"): 1.1, k("lean"): -0.3, k("age"): 0.6})));
            v.push(version("all leaning one way, to the light", json!({k("spread"): 0.6, k("lean"): -0.8, k("variety"): 0.8})));
        }
        return v;
    };
    let k = |s: &str| format!("{}.{s}", t.id);
    if scene.first("bench").is_some() {
        v.push(version("folded in on itself, no longer looking", json!({k("mood"): "defeated", k("headTurn"): -18})));
        v.push(version("turned to the empty place, one hand near it", json!({k("mood"): "waiting", k("headTurn"): 34, k("rightHand"): "bench"})));
        v.push(version("upright, looking far off", json!({k("mood"): "hopeful", k("headTurn"): 24})));
    } else {
        v.push(version("weight let down, looking at the ground", json!({k("mood"): "tired"})));
        v.push(version("holding back, one arm across the body", json!({k("mood"): "hesitant"})));
        v.push(version("open and looking up", json!({k("mood"): "hopeful"})));
    }
    v
}

fn versions(vary: &str, scene: &Scene, c: &str) -> Result<(Vec<Version>, &'static str)> {
    let words = |part: &str, of: &[(&str, &str)]| of.iter().map(|(w, idea)| version(idea, json!({part: w}))).collect::<Vec<_>>();
    Ok(match vary {
        "composition" => (compositions(), "values"),
        "gesture" => (gestures(scene), "silhouette"),
        "light" => (
            words(
                "light.time",
                &[("lateAfternoon", "low warm sun"), ("overcast", "soft and even"), ("morning", "cool and clear"), ("dusk", "the day going")],
            ),
            "color",
        ),
        "palette" => (tone::palette_names().map(|(n, d)| version(d, json!({"palette.name": n}))).collect(), "color"),
        "style" => (
            words(
                "style.family",
                &[("narrative", "painted shapes in light"), ("ink", "expressive line and hatching"), ("minimal", "few exact shapes")],
            ),
            "color",
        ),
        "view" => (
            vec![
                version("level with it", json!({"camera.view": "eye", "camera.azimuth": 0})),
                version("from above: small and alone", json!({"camera.view": "high", "camera.azimuth": -14})),
                version("from below: larger than us", json!({"camera.view": "low", "camera.azimuth": 10})),
                version("round to one side", json!({"camera.view": "eye", "camera.azimuth": 32})),
            ],
            "color",
        ),
        "variation" => ((0..4).map(|i| version("another natural variation", json!({"seed": scene.seed + i}))).collect(), "color"),
        o => return Err(bad(c, format!("`vary` must be composition, gesture, light, palette, style, view or variation, not `{o}`"))),
    })
}

/// `art.explore`.
pub(super) fn explore(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "art.explore";
    let name = name_of(p, C)?;
    let fresh = p.get("scene").filter(|v| !v.is_null());
    let (scene, view) = match fresh {
        Some(v) => (scene_in(v, C)?, None),
        None => {
            let Some(st) = s.active() else {
                return Err(bad(C, "nothing is drawn yet: give a `scene`, as for art.draw ({\"things\": [...]}), or draw one first"));
            };
            let (k, sc) = kept(&st.doc, &name, C)?;
            (sc, k.view)
        }
    };
    let (list, usual) = match p.get("versions").filter(|v| !v.is_null()) {
        None => versions(str_param(p, "vary").unwrap_or("composition"), &scene, C)?,
        Some(v) => {
            let a =
                v.as_array().filter(|a| (1..=8).contains(&a.len())).ok_or_else(|| bad(C, "`versions` must be a list of 1 to 8 sets of changes"))?;
            (a.iter().map(|v| Ok(("yours".to_string(), paths(Some(v), "versions", C)?))).collect::<Result<Vec<_>>>()?, "color")
        }
    };
    let stage = str_param(p, "stage").unwrap_or(usual);
    if !WORDS.iter().any(|w| w.0 == stage) {
        return Err(bad(C, format!("`stage` must be one of {}", WORDS.iter().map(|w| w.0).collect::<Vec<_>>().join(", "))));
    }
    let side = whole(p, "maxSide", 1200, 200, 2400, C)? as f64;
    let cols = images::columns(list.len(), scene.width / scene.height);
    let one = side / cols.max(list.len().div_ceil(cols)) as f64;
    let (mut shots, mut said) = (vec![], vec![]);
    for (i, (idea, changes)) in list.iter().enumerate() {
        let (ch, _) = select::resolve(&scene, view, changes).map_err(no(C))?;
        shots.push(preview(&scene.with(&ch).map_err(no(C))?, stage, one, C)?);
        said.push(json!({"n": i + 1, "idea": idea, "changes": ch}));
    }
    let advice = if fresh.is_some() {
        json!({"advice": "put the changes you chose into the scene and draw it with art.draw"})
    } else {
        next(
            "art.revise",
            about(&name, json!({"changes": said.get(1).and_then(|v| v.get("changes")), "why": "…"})),
            "keep the version you chose: give its `changes`",
        )
    };
    Ok(json!({
        "stage": stage, "order": "left to right, top to bottom; the dots over each count its number", "versions": said, "next": [advice],
        "pngBase64": images::sheet(&shots, cols, true).base64()?,
    }))
}

/// `art.critique`.
pub(super) fn critique(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "art.critique";
    let name = name_of(p, C)?;
    let doc = s.doc()?.doc.clone();
    let (k, scene) = kept(&doc, &name, C)?;
    let d = images::drawn(&scene, k.view).map_err(no(C))?;
    let r = images::review(&doc, &scene, &d)?;
    let mut out = r.to_json();
    out["means"] = json!("measured on the rendered page; a finding is a question to look into, not a verdict, and an empty list is not praise");
    let first = r.findings.iter().find(|f| !f.try_.is_empty());
    out["next"] = match first {
        Some(f) => json!([
            next(
                "art.revise",
                about(&name, json!({"changes": f.try_.iter().cloned().collect::<Map<_, _>>(), "why": f.says, "evidence": f.shows, "try": true})),
                "try the first one without keeping it; keep it only if the picture is better to look at",
            ),
            next("art.advise", about(&name, json!({"problem": f.says, "of": f.of})), "what else would help, and when not to")
        ]),
        None => json!([next(
            "art.look",
            about(&name, json!({"stage": "silhouette"})),
            "nothing measured asks for a change: look at it yourself, or stop here"
        )]),
    };
    if on(p, "image", false, C)? {
        out["pngBase64"] = json!(images::shot(&doc, images::page(&scene), images::REPLY)?.base64()?);
    }
    Ok(out)
}

/// `art.advise`.
pub(super) fn advise(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "art.advise";
    let name = name_of(p, C)?;
    let Some(problem) = text_param(p, "problem", C)?.filter(|t| !t.trim().is_empty()) else {
        let all: Vec<Value> = lessons::LESSONS.iter().map(|l| json!({"id": l.id, "topic": l.topic, "helps": l.helps})).collect();
        return Ok(
            json!({"library": lessons::VERSION, "lessons": all, "next": [next("art.advise", json!({"problem": "gesture"}), "one lesson in full; or say what is wrong in your own words")]}),
        );
    };
    if problem.chars().count() > 1000 {
        return Err(bad(C, "`problem` is longer than 1000 characters: say it in a sentence"));
    }
    let scene = s.active().and_then(|st| sync::read(&st.doc, &name)).and_then(|k| Scene::new(&k.scene).ok());
    let of = str_param(p, "of");
    if let (Some(sc), Some(o)) = (&scene, of)
        && sc.named(o).is_none()
    {
        return Err(bad(C, format!("`of`: nothing in the scene is called `{o}`")));
    }
    let of = of.or_else(|| scene.as_ref().and_then(|sc| mentioned(sc, problem)));
    let found = lessons::find(problem, whole(p, "limit", 3, 1, 8, C)? as usize);
    if found.is_empty() {
        return Ok(json!({
            "lessons": [],
            "says": "no lesson answers that; say what is seen (\"the figure looks stiff\", \"too busy\", \"floating\") or run art.critique",
            "topics": lessons::LESSONS.iter().map(|l| l.id).collect::<Vec<_>>(),
            "next": [next("art.critique", about(&name, json!({})), "measured problems with changes to try")],
        }));
    }
    let first = found.first().map(|l| l.changes(scene.as_ref(), of)).filter(|c| !c.is_empty());
    let after = match first {
        Some(ch) => next(
            "art.revise",
            about(&name, json!({"changes": ch, "why": problem, "try": true})),
            "see it before keeping it; use only the changes that fit",
        ),
        None => {
            next("art.look", about(&name, json!({"stage": found.first().map_or("color", |l| l.look)})), "see the problem at the stage where it shows")
        }
    };
    Ok(json!({"lessons": found.iter().map(|l| l.to_json(scene.as_ref(), of)).collect::<Vec<_>>(), "next": [after]}))
}

/// The thing of the scene that a sentence names: by id, kind, or another word for the kind.
fn mentioned<'a>(scene: &'a Scene, said: &str) -> Option<&'a str> {
    let said = format!(" {} ", said.to_lowercase().replace(|c: char| !c.is_alphanumeric(), " "));
    let has = |w: &str| w.chars().count() > 2 && said.contains(&format!(" {} ", w.to_lowercase()));
    let hits = |t: &vansoncraft_art::scene::Thing| {
        let mut n = if has(&t.id) { t.id.len() } else { 0 };
        for w in t.kind.also.iter().chain([&t.kind.id]).filter(|w| has(w)) {
            n = n.max(w.chars().count());
        }
        n
    };
    scene.things.iter().map(|t| (hits(t), t)).filter(|h| h.0 > 0).max_by_key(|h| h.0).map(|h| h.1.id.as_str())
}

/// `art.status`.
pub(super) fn status(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "art.status";
    let name = name_of(p, C)?;
    let names = s.active().map(|st| sync::names(&st.doc)).unwrap_or_default();
    if names.is_empty() {
        return Ok(json!({"names": [], "says": "nothing has been drawn with art.draw in this document yet", "next": [
            next("art.capabilities", json!({}), "what can be drawn"),
            next("art.draw", json!({"things": ["table", {"kind": "vase", "on": "table"}]}), "draw a scene"),
        ]}));
    }
    let doc = s.doc()?.doc.clone();
    let (k, scene) = kept(&doc, &name, C)?;
    let d = images::drawn(&scene, k.view).map_err(no(C))?;
    let hand: Map<String, Value> = sync::theirs(&doc, &k).into_iter().map(|(u, w)| (u, w.into())).collect();
    let log: Vec<Value> = k
        .log
        .iter()
        .rev()
        .take(10)
        .rev()
        .map(|l| json!({"n": l.get("n"), "why": l.get("why"), "changed": l.get("changed").and_then(Value::as_object).map(|m| m.keys().collect::<Vec<_>>())}))
        .collect();
    let failed: Vec<&str> = d.notes.iter().filter(|n| !n.ok).map(|n| n.says.as_str()).collect();
    let missing: Vec<&str> = [("brief", scene.brief.is_empty()), ("light", scene.light.is_empty()), ("palette", scene.palette.is_empty())]
        .iter()
        .filter(|q| q.1)
        .map(|q| q.0)
        .collect();
    let mut out = json!({
        "names": names, "name": name, "title": scene.title, "brief": scene.brief, "subject": things::subject(&scene).map(|t| t.id.clone()),
        "things": parts(&scene, &k), "protected": scene.protect, "byHand": hand, "revisions": log, "checks": failed, "atDefault": missing,
        "next": [
            next("art.critique", about(&name, json!({})), "measured problems with changes to try"),
            next("art.explore", about(&name, json!({"vary": "composition"})), "other versions side by side"),
        ],
    });
    if on(p, "scene", false, C)? {
        out["scene"] = scene.to_json();
    }
    Ok(out)
}
