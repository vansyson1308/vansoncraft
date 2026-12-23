//! Illustration from intentions: the `art.*` commands put `vansoncraft-art`'s drawing knowledge in
//! a document. A caller says what is in a picture and how it relates; the engine works out
//! construction, balance, contact, perspective, light and marks, and lays them down as ordinary
//! editable vector art. The scene is kept with the document, so one thing can be changed later and
//! everything else, hand-made changes included, stays.
//!
//! - `art.capabilities`: what can be drawn, and every setting with its range.
//! - `art.draw`: a scene → art. `art.revise`: some settings → the parts they change.
//! - `art.explore`: several versions side by side, nothing changed.
//! - `art.look`: the picture at one stage of a drawing, or all of them on one sheet.
//! - `art.critique`: measured problems with changes to try. `art.advise`: what to do about a problem
//!   said in plain words.
//! - `art.status`, `art.resolve`: the scene's state, and who owns which part.
//! - `art.construct`: the construction as guides over the art. `art.stroke`: living line weight.
//!
//! Every edit is one undo step. No command judges beauty: critiques state what was measured.

mod draw;
mod images;
#[cfg(test)]
mod tests;
mod think;

use serde_json::{Map, Value, json};
use vansoncraft_art::scene::Scene;
use vansoncraft_art::sync::{self, Kept};
use vansoncraft_doc::Document;

use super::{CommandSpec, Result, always, bad, cmd, has_doc, text_param};

/// The name a scene goes by when none is given.
const NAME: &str = "scene";

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(
            query "art.capabilities",
            "What Can Be Drawn",
            [],
            None,
            "{kind?: a kind of thing (\"vase\", \"robot\", \"mèo\"), part?: style|light|camera|palette|brief|placing|stages|picks|scene} what the drawing engine knows how to draw: no params → every kind in one line each and a small example; kind → its settings with ranges and defaults; part → the settings of that part of a scene → {kinds, parts, example, limits} | {kind, settings, members?, example}",
            always,
            think::capabilities
        ),
        cmd!(
            "art.draw",
            "Draw a Scene",
            [],
            None,
            "{things: [kind | {kind, id?, …settings}] (a word is enough: [\"table\", {\"kind\": \"vase\", \"on\": \"table\"}]; see art.capabilities), brief?: text | {idea, premise, feeling, focus, leaveOut…}, style?: narrative|ink|minimal | {family, line, hatch, detail, organic}, light?: studio|lateAfternoon|morning|noon|overcast|rain|morningAfterRain|dusk|night | {time, …}, palette?: clay|harbour|meadow|ochre|mono | {name, roles: {role: \"#rrggbb\"}}, camera?: eye|low|high|top | {subject, placeX, placeY, fill, …}, size?: [width, height] (pt; default the artboard's), seed=1 (another seed: another natural variation), title?, protect?: [id…], name=\"scene\" (a second picture in the document needs its own name; the same name brings the picture there in line), artboard?: index (default an empty one, else a new one), look=true (send the picture back)} draw a scene as editable vector art, one undo step; a document is made when none is open → {name, layer, artboard, size, things: [{id, kind, parts}], pieces, checks (what does not stand, touch or fit), unknown?, next, pngBase64?}",
            always,
            draw::draw
        ),
        cmd!(
            "art.revise",
            "Revise a Scene",
            [],
            None,
            "{changes: {setting: value} (\"robot.mood\": \"hopeful\", \"light\": \"morning\", \"flowers.leftmost.age\": 0.8, \"boat.emphasis\": 0.7, \"things.+\": {kind…} adds a thing, \"rain\": null removes one, null on a setting puts its default back), why?: what was wrong, evidence?: what shows it, expect?: what should follow, protect?: [id…] (from now on left exactly as drawn), back?: n (instead of changes: undo revision n and all after it), name=\"scene\", try=false (true: show it, change nothing), look=true (before and after side by side)} change some things and leave the rest: only the parts that differ are redrawn, art someone changed by hand stays theirs, one undo step → {revision, meant? (which one \"leftmost\" was), changed: {part: why}, added, removed, untouched, keptByHand, held, solved, appeared, left (measured problems), next, pngBase64?}",
            has_doc,
            draw::revise
        ),
        cmd!(
            query "art.explore",
            "Explore Versions",
            [],
            None,
            "{vary?: composition|gesture|light|palette|style|view|variation (default composition), versions?: [{setting: value}…] (your own instead, 2–8), scene?: {…} (a scene as for art.draw that isn't drawn yet; default the one in the document), stage?: color|shapes|silhouette|gesture|gray|values (default what the question needs), name=\"scene\", maxSide=1200} several versions on one sheet, numbered by dots, nothing changed: compare before deciding → {versions: [{n, changes, idea}], next, pngBase64}",
            always,
            think::explore
        ),
        cmd!(
            query "art.look",
            "Look at a Stage",
            [],
            None,
            "{stage=\"color\" (gesture|silhouette|construction|shapes|color|gray|values|sheet (all of them)), of?: id (close up on one thing), name=\"scene\", maxSide=900 (64–2400)} the picture as it stands, hand-made changes included, or one stage of its construction → {stage, asks (what to check), width, height, pngBase64}",
            has_doc,
            images::look
        ),
        cmd!(
            query "art.critique",
            "Critique",
            [],
            None,
            "{name=\"scene\", image=false} what can be measured: drawing (balance, contact, reach), acting, composition, light, order of attention, technique; each problem with its evidence and changes to try. It does not judge beauty and says what only a viewer can answer → {findings: [{lens, weight (3 breaks it, 2 weakens it, 1 worth a look), of, problem, evidence, try?}], seenInOrder: [{id, share, edgeContrast, bounds}], values: {dark, middle, light}, askSomeoneLooking, next}",
            has_doc,
            think::critique
        ),
        cmd!(
            query "art.advise",
            "Drawing Advice",
            [],
            None,
            "{problem?: plain words (in English or Vietnamese: \"looks stiff\", \"trông cứng quá\"), of?: id of the thing it is about, name=\"scene\", limit=3 (1–8)} what a drawing teacher would try, written as changes for this scene; no problem → the list of lessons → {lessons: [{id, topic, principle, helps, notWhen, lookAt, changes?, expect, check, mistake}], next}",
            always,
            think::advise
        ),
        cmd!(
            query "art.status",
            "Scene Status",
            [],
            None,
            "{name=\"scene\", scene=false (true: the whole scene, to edit or save)} where the drawing stands → {names, title, brief, things: [{id, kind, parts, is?}], protected, byHand: {part: what}, revisions: [{n, why, changed}], checks, scene?, next}",
            always,
            think::status
        ),
        cmd!(
            "art.resolve",
            "Settle Who Owns a Part",
            [],
            None,
            "{units: [id…] (a thing's id, or one part such as \"robot.head\"; not needed with forget), as: \"redraw\" (drop the hand-made changes and draw it again) | \"mine\" (yours for good: revisions leave it alone) | \"forget\" (the whole scene becomes ordinary art and its description goes), name=\"scene\"} settle parts that were changed by hand, one undo step → {parts, next}",
            has_doc,
            draw::resolve
        ),
        cmd!(
            "art.construct",
            "Show Construction",
            [],
            None,
            "{of?: id (default the whole scene), name=\"scene\"} axes, ellipses, joints and lines of action as paths on the locked template layer `Construction`, which exports leave out; run again to replace them; one undo step → {layer, lines}",
            has_doc,
            draw::construct
        ),
        cmd!(
            "art.stroke",
            "Give Strokes Life",
            [],
            None,
            "{ids?: [id…] (default the selection: stroked paths and groups of them), hand=\"pen\" (pen: swells and tapers | brush: strong swell | pencil: light and uneven | even: one width again), life=0.6 (0–1: how far it departs from even), weight?: pt, seed=1} line weight that varies along each stroke as a hand's does: an editable width profile; the paths themselves don't move, so nothing is roughened; one undo step → {changed}",
            has_doc,
            draw::stroke
        ),
    ]
}

/// The scene name `p` gives.
fn name_of(p: &Value, c: &str) -> Result<String> {
    let n = text_param(p, "name", c)?.map_or(NAME, str::trim);
    if n.is_empty() || n.chars().count() > 60 {
        return Err(bad(c, "`name` must be 1 to 60 characters"));
    }
    Ok(n.to_string())
}

/// The scene called `name` as kept in the document.
fn kept(d: &Document, name: &str, c: &str) -> Result<(Kept, Scene)> {
    let Some(k) = sync::read(d, name) else {
        let have = sync::names(d);
        let what = if have.is_empty() {
            "this document has no scene: draw one first with art.draw {\"things\": [...]}".to_string()
        } else {
            format!("no scene is called `{name}`: this document has {}", have.join(", "))
        };
        return Err(bad(c, what));
    };
    let scene = Scene::new(&k.scene).map_err(|e| bad(c, format!("the scene kept in the document can't be read: {e}")))?;
    Ok((k, scene))
}

fn no(c: &'static str) -> impl Fn(vansoncraft_art::Error) -> crate::EngineError {
    move |e| bad(c, e.to_string())
}

/// A list of words.
fn words(p: &Value, key: &str, c: &str) -> Result<Vec<String>> {
    match p.get(key) {
        None | Some(Value::Null) => Ok(vec![]),
        Some(Value::String(s)) => Ok(vec![s.clone()]),
        Some(Value::Array(a)) if a.len() <= 500 && a.iter().all(Value::is_string) => {
            Ok(a.iter().filter_map(Value::as_str).map(str::to_string).collect())
        }
        Some(_) => Err(bad(c, format!("`{key}` must be a list of ids"))),
    }
}

/// A switch that is on unless it is said to be off.
fn on(p: &Value, key: &str, default: bool, c: &str) -> Result<bool> {
    match p.get(key) {
        None | Some(Value::Null) => Ok(default),
        Some(Value::Bool(b)) => Ok(*b),
        Some(_) => Err(bad(c, format!("`{key}` must be true or false"))),
    }
}

/// The changes `p` gives, a JSON object of paths.
fn paths(v: Option<&Value>, key: &str, c: &str) -> Result<Map<String, Value>> {
    match v {
        Some(Value::Object(m)) if m.len() <= 200 => Ok(m.clone()),
        Some(Value::Object(_)) => Err(bad(c, format!("`{key}` holds more than 200 changes"))),
        _ => Err(bad(c, format!("`{key}` must be an object of path: value, such as {{\"robot.mood\": \"hopeful\"}}"))),
    }
}

/// A command worth running next, ready to send.
fn next(command: &str, params: Value, why: &str) -> Value {
    json!({"command": command, "params": params, "why": why})
}

/// Params that name the scene only when it isn't the usual one.
fn about(name: &str, mut p: Value) -> Value {
    if name != NAME
        && let Some(m) = p.as_object_mut()
    {
        m.insert("name".into(), name.into());
    }
    p
}
