//! The `art.*` commands that change the document.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Map, Value, json};
use vansoncraft_art::critic::Review;
use vansoncraft_art::scene::Scene;
use vansoncraft_art::sync::{self, Report};
use vansoncraft_art::{paint, select, stage, things};
use vansoncraft_color::{Color, Paint};
use vansoncraft_doc::appearance::{AppearanceItem, WidthProfile};
use vansoncraft_doc::{Appearance, Artboard, Document, Node, NodeId};
use vansoncraft_geom::Rect;

use super::images::{self, Image, REPLY};
use super::{about, bad, kept, name_of, next, no, on, paths, words};
use crate::cmd::study::{construction_layer, num, targets, whole};
use crate::cmd::{str_param, text_param};
use crate::{Result, Session};

/// The params of `art.draw` that are not part of the scene.
const NOT_SCENE: [&str; 3] = ["name", "artboard", "look"];

/// The scene that `art.draw`'s params describe.
pub(super) fn scene_in(p: &Value, c: &'static str) -> Result<Scene> {
    let m = p.as_object().ok_or_else(|| bad(c, "say what is in the picture: {\"things\": [\"table\", {\"kind\": \"vase\", \"on\": \"table\"}]}"))?;
    let mut m: Map<String, Value> = m.iter().filter(|(k, _)| !NOT_SCENE.contains(&k.as_str())).map(|(k, v)| (k.clone(), v.clone())).collect();
    // The whole scene as one param, as `art.status {scene: true}` gives it.
    if let (Some(Value::Object(s)), true) = (m.get("scene").cloned(), m.len() == 1) {
        m = s;
    }
    if m.get("things").and_then(Value::as_array).is_none_or(Vec::is_empty) {
        return Err(bad(
            c,
            "`things` lists what is in the picture, such as [\"table\", {\"kind\": \"vase\", \"on\": \"table\"}, {\"kind\": \"bouquet\", \"in\": \"vase\"}]; art.capabilities lists what can be drawn",
        ));
    }
    let mut scene = Scene::new(&Value::Object(m)).map_err(no(c))?;
    scene.choose();
    Ok(scene)
}

/// Where a new scene goes: the artboard it takes over, or a rectangle for a new one.
enum Spot {
    On(usize),
    New(Rect),
}

fn spot(d: &Document, p: &Value, scene: &Scene, c: &str) -> Result<Spot> {
    if p.get("artboard").is_some_and(|v| !v.is_null()) {
        let i = whole(p, "artboard", 0, 0, u64::from(u32::MAX), c)? as usize;
        return if i < d.artboards.len() {
            Ok(Spot::On(i))
        } else {
            Err(bad(c, format!("no artboard {i} (0-based; the document has {})", d.artboards.len())))
        };
    }
    if let Some(i) = d.artboards.iter().position(|a| !d.artboard_has_art(a.rect.abs())) {
        return Ok(Spot::On(i));
    }
    let x = d.artboards.iter().map(|a| a.rect.abs().x1).fold(0.0, f64::max) + if d.artboards.is_empty() { 0.0 } else { 40.0 };
    let y = d.artboards.last().map_or(0.0, |a| a.rect.abs().y0);
    let r = Rect::new(x, y, x + scene.width, y + scene.height);
    if ![r.x0, r.y0, r.x1, r.y1].iter().all(|v| v.is_finite() && v.abs() <= crate::MAX_COORD) {
        return Err(bad(c, "there is no room for another artboard: name one with `artboard`"));
    }
    Ok(Spot::New(r))
}

/// Give the scene its place. Its size is the artboard's unless it was said; an empty artboard
/// takes the size that was said.
fn settle(d: &mut Document, scene: &mut Scene, at: Spot, said: bool) -> usize {
    match at {
        Spot::On(i) => {
            let empty = d.artboards.get(i).is_some_and(|a| !d.artboard_has_art(a.rect.abs()));
            if let Some(a) = d.artboards.get_mut(i) {
                let r = a.rect.abs();
                scene.at = (r.x0, r.y0);
                let fits = (50.0..=8000.0).contains(&r.width()) && (50.0..=8000.0).contains(&r.height());
                if said || !fits {
                    if empty && !a.locked {
                        a.rect = Rect::new(r.x0, r.y0, r.x0 + scene.width, r.y0 + scene.height);
                    }
                } else {
                    (scene.width, scene.height) = (r.width(), r.height());
                }
            }
            i
        }
        Spot::New(rect) => {
            scene.at = (rect.x0, rect.y0);
            let id = d.next_artboard_id();
            d.artboards.push(Artboard {
                id,
                name: scene.title.clone(),
                rect,
                locked: false,
                show_center_mark: false,
                show_cross_hairs: false,
                show_video_safe_areas: false,
                video_ruler_pixel_aspect_ratio: 1.0,
                color: None,
                guide_label: None,
            });
            d.artboards.len() - 1
        }
    }
}

/// `art.draw`.
pub(super) fn draw(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "art.draw";
    let name = name_of(p, C)?;
    let mut scene = scene_in(p, C)?;
    let look = on(p, "look", true, C)?;
    let said = p.get("size").or_else(|| p.get("scene").and_then(|s| s.get("size"))).is_some_and(|v| !v.is_null());
    let unprotect = p.get("protect").or_else(|| p.get("scene").and_then(|s| s.get("protect"))).is_some();
    // Everything that can be wrong with the scene is, before a document is made for it.
    images::drawn(&scene, None).map_err(no(C))?;
    if s.active().is_none() {
        s.execute("file.new", &json!({"width": scene.width, "height": scene.height, "name": scene.title, "colorMode": "rgb"}))?;
    }
    let old = sync::read(&s.doc()?.doc, &name);
    let place = if old.is_some() { None } else { Some(spot(&s.doc()?.doc, p, &scene, C)?) };
    let was = old.as_ref().and_then(|k| Scene::new(&k.scene).ok());
    let (report, artboard, scene) = s.edit("Draw Scene", |d, sel| {
        let artboard = match (place, &was) {
            (Some(at), _) => Some(settle(d, &mut scene, at, said)),
            (None, Some(o)) => {
                scene.at = o.at;
                // What was protected stays so until something else is said about it.
                if !unprotect {
                    scene
                        .protect
                        .extend(o.protect.iter().filter(|k| scene.named(k.split('.').next().unwrap_or(k)).is_some()).cloned().collect::<Vec<_>>());
                }
                if !said {
                    (scene.width, scene.height) = (o.width, o.height);
                }
                d.artboards.iter().position(|a| (a.rect.abs().x0, a.rect.abs().y0) == o.at)
            }
            (None, None) => None,
        };
        let r = sync::put(d, &name, &scene, false).map_err(no(C))?;
        if let Some(o) = &was {
            let e = [("why".to_string(), Value::from("drawn again"))].into_iter().collect();
            sync::record(d, &name, e, &o.to_json());
        }
        sel.clear();
        Ok((r, artboard, scene))
    })?;
    let doc = s.doc()?.doc.clone();
    let (k, _) = kept(&doc, &name, C)?;
    let mut out = json!({
        "name": name,
        "layer": k.root().0,
        "artboard": artboard,
        "size": [scene.width, scene.height],
        "things": parts(&scene, &k),
        "pieces": report.pieces,
        "checks": checks(&report),
        "next": after_drawing(&name, &scene),
    });
    if was.is_some() {
        add_changes(&mut out, &report, None);
        out["note"] = json!("the scene of this name was brought in line; a second picture needs another `name`");
    }
    if look {
        out["pngBase64"] = json!(images::shot(&doc, images::page(&scene), REPLY)?.base64()?);
    }
    Ok(out)
}

/// The things of a scene, each with the parts it is drawn in.
pub(super) fn parts(scene: &Scene, k: &sync::Kept) -> Value {
    let mut of: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for (key, _) in k.objects() {
        let (id, part) = key.split_once('.').unwrap_or((key, ""));
        of.entry(id).or_default().push(part);
    }
    scene
        .things
        .iter()
        .map(|t| {
            let p: Vec<&&str> = of.get(t.id.as_str()).into_iter().flatten().filter(|p| !p.is_empty()).collect();
            if p.is_empty() { json!({"id": t.id, "kind": t.kind.id}) } else { json!({"id": t.id, "kind": t.kind.id, "parts": p}) }
        })
        .collect()
}

/// What does not stand, touch or fit, as the construction itself found it.
pub(super) fn checks(r: &Report) -> Value {
    let bad: Vec<Value> = r.notes.iter().filter(|n| !n.ok).map(|n| json!({"of": n.unit, "what": n.what, "says": n.says})).collect();
    let fine = r.notes.len() - bad.len();
    json!({"passed": fine, "failed": bad})
}

fn after_drawing(name: &str, scene: &Scene) -> Value {
    let mut v = vec![
        next("art.critique", about(name, json!({})), "measured problems, each with changes to try"),
        next("art.look", about(name, json!({"stage": "sheet"})), "the picture at every stage, from gesture to colour"),
    ];
    if let Some(t) = things::subject(scene) {
        let ch = match t.kind.id {
            "figure" => json!({format!("{}.mood", t.id): "hopeful"}),
            "vase" => json!({"light": "morning"}),
            _ => json!({"camera.fill": 0.5}),
        };
        v.push(next("art.revise", about(name, json!({"changes": ch, "why": "…"})), "change one thing and keep the rest"));
    }
    v.into()
}

/// Why a part was redrawn: its thing was changed, or something it depends on was.
struct Causes {
    /// Things whose own settings changed, with the settings.
    own: BTreeMap<String, Vec<String>>,
    /// Parts of the whole picture that changed: light, style, camera…
    whole: BTreeSet<String>,
    /// What rests on, is held by or stands in what.
    tied: BTreeMap<String, String>,
}

impl Causes {
    fn new(old: &Scene, new: &Scene, changes: &Map<String, Value>) -> Self {
        let mut own: BTreeMap<String, Vec<String>> = BTreeMap::new();
        let mut whole = BTreeSet::new();
        for path in changes.keys() {
            let bare = path.strip_prefix("things.").unwrap_or(path);
            let first = bare.split('.').next().unwrap_or(bare);
            match new.named(first).or_else(|| old.named(first)) {
                Some(t) => own.entry(t.id.clone()).or_default().push(path.clone()),
                None => {
                    whole.insert(first.to_string());
                }
            }
        }
        let mut tied = BTreeMap::new();
        for t in &new.things {
            for key in ["on", "in", "near", "holds", "looksAt", "over"] {
                let Some(o) = t.said(key) else { continue };
                if own.contains_key(o) {
                    tied.insert(t.id.clone(), format!("it is {} `{o}`, which changed", relation(key)));
                }
                if own.contains_key(&t.id) {
                    tied.entry(o.to_string()).or_insert_with(|| format!("`{}`, which changed, is {} it", t.id, relation(key)));
                }
            }
        }
        Self { own, whole, tied }
    }
    fn of(&self, unit: &str) -> String {
        let (thing, member) = unit.split_once('.').unwrap_or((unit, ""));
        // "flowers.1.age" was asked of the first flower, not of the second.
        let member_of = |s: &str| s.split('.').next().filter(|m| m.parse::<u32>().is_ok()).map(str::to_string);
        let mine = |p: &&String| {
            let rest = p.strip_prefix("things.").unwrap_or(p).split_once('.').map_or("", |(_, r)| r);
            member_of(rest).is_none_or(|m| member_of(member).is_none_or(|u| u == m))
        };
        let asked: Vec<&str> = self.own.get(thing).into_iter().flatten().filter(mine).map(String::as_str).collect();
        if !asked.is_empty() {
            return format!("asked: {}", asked.join(", "));
        }
        if let Some(w) = self.whole.iter().find(|w| !matches!(w.as_str(), "brief" | "title" | "protect")) {
            return format!("follows: the {w} changed");
        }
        match self.tied.get(thing) {
            Some(t) => format!("follows: {t}"),
            None => format!("follows: light, shadow or overlap from {}", self.own.keys().cloned().collect::<Vec<_>>().join(", ")),
        }
    }
}

fn relation(key: &str) -> &'static str {
    match key {
        "on" => "on",
        "in" => "in",
        "near" => "beside",
        "holds" => "holding",
        "over" => "over",
        _ => "looking at",
    }
}

fn add_changes(out: &mut Value, r: &Report, why: Option<&Causes>) {
    let changed: Map<String, Value> = r.changed.iter().map(|u| (u.clone(), why.map_or(Value::Null, |w| w.of(u).into()))).collect();
    out["changed"] = if why.is_some() { changed.into() } else { json!(r.changed) };
    out["untouched"] = json!(r.untouched);
    for (k, v) in [("added", &r.added), ("removed", &r.removed)] {
        if !v.is_empty() {
            out[k] = json!(v);
        }
    }
    if !r.kept.is_empty() {
        out["keptByHand"] = r.kept.iter().map(|(k, w)| (k.clone(), Value::from(*w))).collect::<Map<_, _>>().into();
    }
    if !r.held.is_empty() {
        out["held"] = json!(r.held);
    }
}

/// The scene a revision leads to: changes made, or an earlier scene brought back.
struct Goal {
    scene: Scene,
    changes: Map<String, Value>,
    meant: BTreeMap<String, String>,
    /// The revision gone back to before.
    back: Option<u64>,
}

fn goal(p: &Value, k: &sync::Kept, scene: &Scene, c: &'static str) -> Result<Goal> {
    let protect = words(p, "protect", c)?;
    if p.get("back").is_some_and(|v| !v.is_null()) {
        if p.get("changes").is_some_and(|v| !v.is_null()) {
            return Err(bad(c, "give `changes` or `back`, not both"));
        }
        let n = whole(p, "back", 1, 1, u64::MAX, c)?;
        let have: Vec<u64> = k.log.iter().filter_map(|l| l.get("n").and_then(Value::as_u64)).collect();
        let e = k.log.iter().find(|l| l.get("n").and_then(Value::as_u64) == Some(n)).and_then(|l| l.get("before"));
        let e = e.ok_or_else(|| bad(c, format!("no revision {n} is kept: this scene has {have:?}")))?;
        let to = Scene::new(e).map_err(no(c))?;
        let changes = difference(scene, &to);
        return Ok(Goal { scene: to, changes, meant: BTreeMap::new(), back: Some(n) });
    }
    let given = match p.get("changes") {
        None | Some(Value::Null) if !protect.is_empty() => Map::new(),
        v => paths(v, "changes", c)?,
    };
    if given.is_empty() && protect.is_empty() {
        return Err(bad(c, "`changes` is empty: say what should differ, such as {\"robot.mood\": \"hopeful\"}"));
    }
    let (changes, meant) = select::resolve(scene, k.view, &given).map_err(no(c))?;
    let mut to = scene.with(&changes).map_err(no(c))?;
    for id in protect {
        let of = id.split('.').next().unwrap_or(&id);
        let Some(t) = to.named(of) else { return Err(bad(c, format!("`protect`: nothing is called `{of}`"))) };
        let key = id.split_once('.').map_or_else(|| t.id.clone(), |(_, part)| format!("{}.{part}", t.id));
        to.protect.insert(key);
    }
    Ok(Goal { scene: to, changes, meant, back: None })
}

/// The things and parts that two scenes differ in, as paths.
fn difference(a: &Scene, b: &Scene) -> Map<String, Value> {
    let (a, b) = (a.to_json(), b.to_json());
    let mut out = Map::new();
    let keys: BTreeSet<&String> = [&a, &b].into_iter().filter_map(Value::as_object).flat_map(Map::keys).filter(|k| *k != "things").collect();
    for k in keys {
        if a.get(k) != b.get(k) {
            out.insert(k.clone(), b.get(k).cloned().unwrap_or(Value::Null));
        }
    }
    let of = |v: &Value| -> BTreeMap<String, Value> {
        let all = v.get("things").and_then(Value::as_array).cloned().unwrap_or_default();
        all.into_iter().filter_map(|t| Some((t.get("id")?.as_str()?.to_string(), t))).collect()
    };
    let (x, y) = (of(&a), of(&b));
    for id in x.keys().chain(y.keys()).collect::<BTreeSet<_>>() {
        if x.get(id) != y.get(id) {
            out.insert(id.clone(), y.get(id).cloned().unwrap_or(Value::Null));
        }
    }
    out
}

fn problems(r: &Review) -> BTreeMap<String, u8> {
    r.findings.iter().map(|f| (format!("{}: {}", f.of, f.says), f.weight)).collect()
}

/// `art.revise`.
pub(super) fn revise(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "art.revise";
    let name = name_of(p, C)?;
    let (look, trial) = (on(p, "look", true, C)?, on(p, "try", false, C)?);
    let before = s.doc()?.doc.clone();
    let (k, scene) = kept(&before, &name, C)?;
    let g = goal(p, &k, &scene, C)?;
    if g.scene.to_json() == scene.to_json() {
        return Err(bad(C, "nothing would change: the scene already says this. art.status {\"scene\": true} shows its settings"));
    }
    let mut entry = Map::new();
    for key in ["why", "evidence", "expect"] {
        if let Some(t) = text_param(p, key, C)? {
            entry.insert(key.into(), t.chars().take(500).collect::<String>().into());
        }
    }
    entry.insert("changed".into(), Value::Object(g.changes.clone()));
    if let Some(n) = g.back {
        entry.insert("backTo".into(), n.into());
    }
    let was = images::drawn(&scene, k.view).map_err(no(C))?;
    let old = problems(&images::review(&before, &scene, &was)?);
    let work = |d: &mut Document| -> Result<Report> {
        let r = sync::put(d, &name, &g.scene, false).map_err(no(C))?;
        sync::record(d, &name, entry, &scene.to_json());
        Ok(r)
    };
    let (report, doc) = if trial {
        let mut d = (*before).clone();
        let r = work(&mut d)?;
        (r, std::sync::Arc::new(d))
    } else {
        let r = s.edit("Revise Scene", |d, _| work(d))?;
        (r, s.doc()?.doc.clone())
    };
    let (now_kept, now) = kept(&doc, &name, C)?;
    let d = images::drawn(&now, now_kept.view).map_err(no(C))?;
    let new = problems(&images::review(&doc, &now, &d)?);
    let mut out = json!({"checks": checks(&report)});
    if trial {
        out["tried"] = json!("nothing was changed: run it again without `try` to keep it");
    } else {
        out["revision"] = json!(now_kept.log.last().and_then(|l| l.get("n")));
    }
    if !g.meant.is_empty() {
        out["meant"] = json!(g.meant);
    }
    add_changes(&mut out, &report, Some(&Causes::new(&scene, &now, &g.changes)));
    out["solved"] = json!(old.keys().filter(|k| !new.contains_key(*k)).collect::<Vec<_>>());
    out["appeared"] = json!(new.keys().filter(|k| !old.contains_key(*k)).collect::<Vec<_>>());
    out["left"] = json!(new.len());
    out["next"] = after_revising(&name, &old, &new, &now_kept, trial);
    if look {
        let one = REPLY / 1.3;
        let a = images::shot(&before, images::page(&scene), one)?;
        let b = images::shot(&doc, images::page(&now), one)?;
        let cols = if now.width > now.height * 1.4 { 1 } else { 2 };
        out["picture"] = json!(if cols == 1 { "above: before, below: after" } else { "left: before, right: after" });
        out["pngBase64"] = json!(images::sheet(&[a, b], cols, false).base64()?);
    }
    Ok(out)
}

/// What to do after a revision, stopping included: more passes don't make a picture better by
/// themselves.
fn after_revising(name: &str, old: &BTreeMap<String, u8>, new: &BTreeMap<String, u8>, k: &sync::Kept, trial: bool) -> Value {
    let n = k.log.last().and_then(|l| l.get("n")).and_then(Value::as_u64).unwrap_or(1);
    let bad = |m: &BTreeMap<String, u8>| m.values().filter(|w| **w >= 2).map(|w| u32::from(*w)).sum::<u32>();
    let back = next("art.revise", about(name, json!({"back": n})), "undo this revision");
    let mut v = vec![];
    if bad(new) > bad(old) && !trial {
        v.push(json!({"advice": "this revision made measured problems worse: look at the picture, and go back unless you see that it was worth it"}));
        v.push(back);
    } else if bad(new) == 0 {
        let left = if new.is_empty() {
            "nothing measured is wrong any more"
        } else {
            "nothing measured is seriously wrong; art.critique names what is left"
        };
        v.push(json!({"advice": format!("{left}: stop unless someone looking at it asks for something")}));
    } else if n >= 8 {
        v.push(json!({"advice": "eight revisions: show it to the person it is for before going on"}));
    } else {
        v.push(next("art.critique", about(name, json!({})), "what is left, with changes to try"));
        if !trial {
            v.push(back);
        }
    }
    v.into()
}

/// The parts that `units` name: a thing's id stands for all of its parts.
fn parts_named(k: &sync::Kept, scene: &Scene, units: &[String], c: &str) -> Result<Vec<String>> {
    let all = k.units();
    let mut out = BTreeSet::new();
    for u in units {
        let key = scene.named(u).map_or(u.as_str(), |t| t.id.as_str());
        let of: Vec<&String> = all.iter().filter(|q| *q == key || q.strip_prefix(key).is_some_and(|r| r.starts_with('.'))).collect();
        if of.is_empty() {
            return Err(bad(c, format!("no part is called `{u}`: art.status lists them")));
        }
        out.extend(of.into_iter().cloned());
    }
    Ok(out.into_iter().collect())
}

/// `art.resolve`.
pub(super) fn resolve(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "art.resolve";
    let name = name_of(p, C)?;
    let doc = s.doc()?.doc.clone();
    let (k, scene) = kept(&doc, &name, C)?;
    let how = str_param(p, "as").ok_or_else(|| bad(C, "`as` must be \"redraw\", \"mine\" or \"forget\""))?;
    if how == "forget" {
        s.edit("Forget Scene", |d, _| {
            sync::forget(d, &name);
            Ok(())
        })?;
        return Ok(
            json!({"parts": k.units().len(), "next": [json!({"advice": "the art stays as ordinary paths and groups; art.revise no longer knows it"})]}),
        );
    }
    let units = words(p, "units", C)?;
    if units.is_empty() {
        return Err(bad(C, "`units` names the parts, such as [\"robot.head\"]"));
    }
    let of = parts_named(&k, &scene, &units, C)?;
    match how {
        "mine" => {
            s.edit("Keep Parts by Hand", |d, _| {
                sync::release(d, &name, &of);
                Ok(())
            })?;
        }
        "redraw" => {
            s.edit("Redraw Parts", |d, _| {
                sync::discard(d, &name, &of);
                sync::put(d, &name, &scene, false).map_err(no(C))?;
                Ok(())
            })?;
        }
        _ => return Err(bad(C, "`as` must be \"redraw\", \"mine\" or \"forget\"")),
    }
    Ok(json!({"parts": of, "next": [next("art.status", about(&name, json!({})), "who owns what now")]}))
}

/// `art.construct`.
pub(super) fn construct(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "art.construct";
    let name = name_of(p, C)?;
    let doc = s.doc()?.doc.clone();
    let (k, scene) = kept(&doc, &name, C)?;
    let d = vansoncraft_art::compile::compile(&scene, k.view).map_err(no(C))?;
    let of = match str_param(p, "of") {
        None => None,
        Some(w) => Some(scene.named(w).ok_or_else(|| bad(C, format!("nothing is called `{w}`")))?.id.clone()),
    };
    let lines: Vec<_> = stage::construction(&d)
        .into_iter()
        .filter(|(u, path)| !path.is_empty() && of.as_deref().is_none_or(|o| u == o || u.strip_prefix(o).is_some_and(|r| r.starts_with('.'))))
        .collect();
    if lines.is_empty() {
        return Err(bad(C, "there is no construction to show for this"));
    }
    let tag = ("artConstruction".to_string(), name.clone());
    let weight = (scene.width * scene.height).sqrt() / 900.0;
    let (layer, n) = s.edit("Construction Guides", |d, _| {
        let layer = construction_layer(d)?;
        let old: Vec<NodeId> = d
            .node(layer)
            .and_then(Node::children)
            .map(|c| c.iter().filter(|n| n.extras().attrs.as_deref().is_some_and(|a| a.data.contains(&tag))).map(|n| n.id).collect())
            .unwrap_or_default();
        for id in old {
            d.remove(id)?;
        }
        for (unit, path) in &lines {
            let id = d.alloc_id();
            let mut n = Node::path(id, path.clone(), Appearance::basic(Paint::None, Paint::solid(Color::rgb8(0x2f, 0x6d, 0xb3)), weight));
            n.name = Some(format!("Construction: {unit}"));
            n.edit_attrs(|a| a.data = vec![tag.clone()]);
            d.insert(Some(layer), usize::MAX, n)?;
        }
        Ok((layer, lines.len()))
    })?;
    Ok(json!({"layer": layer.0, "lines": n}))
}

/// Most strokes one `art.stroke` changes.
const MAX_STROKES: usize = 5000;

/// The stroked paths in `ids`, groups searched.
fn stroked(d: &Document, ids: &[NodeId]) -> Vec<(NodeId, f64)> {
    let mut out = vec![];
    let mut todo: Vec<NodeId> = ids.iter().rev().copied().collect();
    while let Some(id) = todo.pop() {
        let Some(n) = d.node(id) else { continue };
        if let Some(c) = n.children() {
            todo.extend(c.iter().rev().map(|c| c.id));
        }
        if let Some(path) = n.path_data()
            && n.appearance.items.iter().any(|i| matches!(i, AppearanceItem::Stroke(_)))
        {
            out.push((id, vansoncraft_geom::Shape::perimeter(&path.to_bezpath(), 0.5)));
        }
        if out.len() > MAX_STROKES {
            break;
        }
    }
    out
}

/// `art.stroke`.
pub(super) fn stroke(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "art.stroke";
    let ids = targets(s, p, C)?;
    // How strongly the width swings, and how many swings there are to a length.
    let (swing, pace) = match str_param(p, "hand").unwrap_or("pen") {
        "pen" => (1.0, 90.0),
        "brush" => (1.5, 160.0),
        "pencil" => (0.6, 34.0),
        "even" => (0.0, 1.0),
        _ => return Err(bad(C, "`hand` must be \"pen\", \"brush\", \"pencil\" or \"even\"")),
    };
    let life = num(p, "life", 0.6, 0.0, 1.0, C)? * swing;
    let weight = match p.get("weight").filter(|v| !v.is_null()) {
        None => None,
        Some(_) => Some(num(p, "weight", 1.0, 0.01, 1000.0, C)?),
    };
    let seed = whole(p, "seed", 1, 0, u64::MAX, C)?;
    let all = stroked(&s.doc()?.doc, &ids);
    if all.is_empty() {
        return Err(bad(C, "none of these objects has a stroke: give one first with stroke.set"));
    }
    if all.len() > MAX_STROKES {
        return Err(bad(C, format!("more than {MAX_STROKES} strokes: give fewer objects")));
    }
    let n = s.edit("Give Strokes Life", |d, _| {
        for (id, length) in &all {
            let points = paint::pressure(seed, &id.0.to_string(), length / pace, life.min(1.0));
            let points: Vec<_> = points.into_iter().map(|(t, w)| (t, 1.0 + (w - 1.0) * swing.max(1.0), 1.0 + (w - 1.0) * swing.max(1.0))).collect();
            let points: Vec<_> = points.into_iter().map(|(t, l, r): (f64, f64, f64)| (t, l.max(0.05), r.max(0.05))).collect();
            let profile = (!points.is_empty()).then_some(WidthProfile { points });
            let Some(node) = d.node_mut(*id) else { continue };
            for i in &mut node.appearance.items {
                if let AppearanceItem::Stroke(st) = i {
                    st.profile = profile.clone();
                    if let Some(w) = weight {
                        st.width = w;
                    }
                }
            }
        }
        Ok(all.len())
    })?;
    Ok(json!({"changed": n}))
}

/// Used by the tests and by `art.explore`: a picture of a scene that isn't in a document.
pub(super) fn preview(scene: &Scene, stage: &str, side: f64, c: &'static str) -> Result<Image> {
    let mut s = scene.clone();
    s.at = (0.0, 0.0);
    let d = images::drawn(&s, None).map_err(no(c))?;
    images::at_stage(&s, &d, None, stage, Rect::new(0.0, 0.0, s.width, s.height), side)
}
