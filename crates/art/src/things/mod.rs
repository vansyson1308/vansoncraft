//! What each kind of thing is: how large it is, where it goes by itself, and how it is drawn.

mod botany;
mod cat;
pub mod figure;
mod mark;
mod outdoors;
mod props;
mod room;
pub mod vessel;

use std::collections::BTreeMap;

use vansoncraft_color::Color;

use crate::compile::{Beam, Ctx, Out, Placed, Receiver};
use crate::curve;
use crate::paint::{Family, Plane};
use crate::scene::{Scene, Thing};
use crate::space::{RIGHT, UP, V3, light_dir, v3};
use crate::tone::Light;

/// How a subject is usually shown.
#[derive(Clone, Copy, Debug)]
pub struct Habit {
    /// Distance in subject heights.
    pub distance: f64,
    /// Degrees the eye looks down on it.
    pub down: f64,
    /// Share of the picture's height.
    pub fill: f64,
    pub place: (f64, f64),
}

impl Default for Habit {
    fn default() -> Self {
        Self { distance: 4.2, down: 8.0, fill: 0.55, place: (0.5, 0.55) }
    }
}

/// Things that have to be placed before this one.
pub fn waits_for(scene: &Scene, t: &Thing) -> Vec<String> {
    let mut v: Vec<String> = ["on", "near", "in"].iter().filter_map(|k| t.said(k)).map(str::to_string).collect();
    if t.kind.id == "bouquet" && v.is_empty() {
        v.extend(scene.first("vase").map(|t| t.id.clone()));
    }
    // What is held is where the hand is.
    v.extend(holder(scene, t).map(|h| h.id.clone()));
    v
}

/// Which way a thing faces when nobody says: someone on a long bench sits a little towards the
/// empty part of it, which also shows the line of the back.
pub fn turned(scene: &Scene, t: &Thing) -> f64 {
    if at_door(scene, t) {
        return 180.0;
    }
    let on = t.said("on").and_then(|i| scene.thing(i));
    match (t.kind.id, on.map(|s| s.kind.id)) {
        ("figure", Some("bench")) => t.given("along").map_or(0.0, |a| if a.abs() < 0.05 { 0.0 } else { -a.signum() * 26.0 }),
        ("chair", _) => -24.0,
        // A stride seen from the front is no stride.
        ("figure", _) if matches!(t.word("pose"), "walk" | "run") => 58.0,
        ("figure", _) if t.word("pose") == "crouch" => 38.0,
        _ => 0.0,
    }
}

/// Whether the picture's subject stands on it: then it is a still life's ground, seen close.
pub fn holds_subject(scene: &Scene, t: &Thing) -> bool {
    let on_floor = |o: &Thing| {
        matches!(o.kind.id, "figure" | "cat" | "chair" | "bench" | "door" | "tree" | "bag" | "umbrella" | "vase" | "boat" | "solid")
            && ["on", "in", "near"].iter().all(|k| o.said(k).is_none())
            && holder(scene, o).is_none()
    };
    // Someone standing beside it means that we see the floor.
    if scene.things.iter().any(on_floor) {
        return false;
    }
    let mut at = subject(scene);
    for _ in 0..=scene.things.len() {
        let Some(s) = at else { return false };
        if s.id == t.id {
            return true;
        }
        at = s.said("on").or_else(|| s.said("in")).and_then(|i| scene.thing(i));
    }
    false
}

/// Whether it is all on a table, seen so close that no floor shows.
pub fn still_life(scene: &Scene) -> bool {
    scene.things.iter().any(|t| t.kind.id == "table" && holds_subject(scene, t))
}

/// Whether someone has raised a hand to knock and there is a door to knock at.
fn at_door(scene: &Scene, t: &Thing) -> bool {
    t.kind.id == "figure" && scene.first("door").is_some() && ["leftHand", "rightHand"].iter().any(|k| t.said(k) == Some("knock"))
}

pub fn person_height(t: &Thing) -> f64 {
    figure::height(t)
}

/// Which way round we stand, in degrees.
pub fn azimuth(scene: &Scene) -> f64 {
    let said = scene.camera.get("azimuth").and_then(serde_json::Value::as_f64);
    // From straight behind, neither the face nor the hand at the door would show.
    said.unwrap_or(if scene.things.iter().any(|t| at_door(scene, t)) { -46.0 } else { 0.0 })
}

/// Who holds a thing.
pub fn holder<'a>(scene: &'a Scene, t: &Thing) -> Option<&'a Thing> {
    scene.things.iter().find(|h| h.said("holds") == Some(t.id.as_str()))
}

/// Half width, height, half depth.
pub fn size(_scene: &Scene, t: &Thing) -> V3 {
    match t.kind.id {
        "vase" => {
            let v = vessel::Vessel::new(t);
            v3(v.widest, v.height, v.widest)
        }
        "table" => v3(t.num("width") * 0.5, t.num("height"), t.num("depth") * 0.5),
        "window" => v3(t.num("width") * 0.5, t.num("height"), 5.0),
        "petals" => v3(2.0, 0.5, 2.0),
        "door" => v3(t.num("width") * 0.5, t.num("height"), 2.0),
        "bench" => v3(t.num("length") * 0.5, t.num("height") + if t.flag("back") { 36.0 } else { 0.0 }, t.num("depth") * 0.5),
        "chair" => v3(t.num("width") * 0.5, t.num("seat") + t.num("back"), t.num("width") * 0.5),
        "figure" => figure::size(t),
        "cat" => v3(t.num("height") * 1.0, t.num("height") * if t.word("pose") == "sit" { 1.6 } else { 1.1 }, t.num("height") * 0.45),
        "boat" => v3(t.num("size") * 0.5, t.num("size") * 0.56, t.num("size") * 0.15),
        "umbrella" => v3(t.num("size") * 0.5, t.num("size") * 0.8, t.num("size") * 0.5),
        "bag" => v3(t.num("size") * 0.46, t.num("size"), t.num("size") * 0.3),
        "tree" => v3(t.num("height") * 0.1, t.num("height"), t.num("height") * 0.1),
        "solid" => v3(t.num("width") * 0.5, t.num("height"), t.or("depth", t.num("width")) * 0.5),
        "mark" => v3(t.num("size") * 0.5, t.num("size"), 1.0),
        _ => v3(5.0, 10.0, 5.0),
    }
}

/// The height other things rest at on it, above its own foot.
pub fn top(t: &Thing) -> Option<f64> {
    match t.kind.id {
        "table" | "bench" => Some(t.num("height")),
        "chair" => Some(t.num("seat") + 1.2),
        _ => None,
    }
}

/// The wall stands behind whatever stands furthest back.
pub fn wall_z(placed: &BTreeMap<String, Placed>, scene: &Scene) -> f64 {
    let back = scene
        .things
        .iter()
        .filter(|t| t.kind.id != "window" && t.kind.id != "wall" && t.kind.id != "door")
        .filter_map(|t| placed.get(&t.id))
        .map(|p| p.at.z - p.half.z)
        .fold(f64::INFINITY, f64::min);
    if back.is_finite() { back - 2.0 } else { -100.0 }
}

/// Where the wall is once everything stands: a door or a window is in it.
pub fn back(scene: &Scene, placed: &BTreeMap<String, Placed>) -> f64 {
    let z = |k: &str| scene.first(k).and_then(|t| placed.get(&t.id)).map(|p| p.at.z);
    z("door").or_else(|| z("window")).or_else(|| z("wall")).unwrap_or_else(|| wall_z(placed, scene))
}

/// Things that place themselves by the others: the window goes where the light that reaches the
/// subject comes in.
pub fn settle(scene: &Scene, placed: &mut BTreeMap<String, Placed>) {
    // A cat faces what it has its eye on.
    let right = page_right(scene);
    for t in scene.things.iter().filter(|t| t.kind.id == "cat" && t.given("turn").is_none()) {
        let goal = t.said("looksAt").and_then(|i| placed.get(i)).map(|g| g.at);
        if let (Some(g), Some(p)) = (goal, placed.get_mut(&t.id)) {
            p.turn = if (g - p.at).dot(right) < 0.0 { 180.0 } else { 0.0 };
        }
    }
    let mut z = wall_z(placed, scene);
    if scene.first("door").is_some() {
        // Room before a door for whoever stands at it, and for an arm that hasn't touched it yet.
        let arm = scene.things.iter().filter(|t| t.kind.id == "figure").map(|t| figure::height(t) * 0.24).fold(0.0, f64::max);
        z -= arm;
    }
    let light = Light::new(&scene.light);
    let dir = light_dir(light.azimuth, light.elevation);
    let subject = subject(scene).and_then(|t| placed.get(&t.id)).map(|p| p.middle()).unwrap_or_default();
    let lone_chair = self::subject(scene).is_some_and(|t| t.kind.id == "chair");
    for t in &scene.things {
        if !matches!(t.kind.id, "window" | "wall" | "door") {
            continue;
        }
        let Some(p) = placed.get_mut(&t.id) else { continue };
        if t.given("z").is_none() {
            p.at.z = z;
        }
        if t.kind.id == "window" {
            let h = t.num("height");
            // The sun falls on what matters; for an empty chair, on the empty floor beside it.
            let aim = if lone_chair { v3(subject.x - 34.0, 0.0, subject.z + 34.0) } else { subject };
            let (x, y) = room::way_in(dir, aim, p.at.z).unwrap_or((subject.x - 45.0, subject.y + 30.0));
            if t.given("x").is_none() && t.said("near").is_none() {
                p.at.x = x - t.num("width") * 0.10;
            }
            if t.given("y").is_none() {
                p.at.y = (y - h * 0.48).max(subject.y - 8.0);
            }
        }
        if t.kind.id == "door" && t.given("x").is_none() && t.said("near").is_none() {
            p.at.x = subject.x;
        }
    }
}

/// What the picture is about.
pub fn subject(scene: &Scene) -> Option<&Thing> {
    if let Some(t) = scene.camera.get("subject").and_then(serde_json::Value::as_str).and_then(|i| scene.thing(i)) {
        return Some(t);
    }
    ["figure", "cat", "mark", "vase", "chair", "tree", "boat", "bag", "umbrella", "solid", "bench", "bouquet"]
        .iter()
        .find_map(|k| scene.first(k))
        .or_else(|| scene.things.first())
}

pub fn habit(scene: &Scene, t: &Thing) -> Habit {
    match t.kind.id {
        "vase" => {
            Habit { distance: 3.6, down: if still_life(scene) || t.said("on").is_none() { 15.0 } else { 9.0 }, fill: 0.70, place: (0.545, 0.515) }
        }
        "figure" if t.said("on").and_then(|i| scene.thing(i)).is_some_and(|s| s.kind.id == "bench") => {
            // Someone alone on a long seat: the empty part of it belongs in the picture.
            let along = t.given("along").unwrap_or(0.0);
            Habit { distance: 6.0, down: 5.0, fill: 0.36, place: (0.5 + along * 0.38, 0.50) }
        }
        "figure" if t.word("pose") == "sit" => Habit { distance: 5.0, down: 6.0, fill: 0.55, place: (0.5, 0.55) },
        "figure" => Habit { distance: 4.2, down: 3.0, fill: 0.62, place: (0.5, 0.54) },
        "chair" => Habit { distance: 4.4, down: 16.0, fill: 0.46, place: (0.60, 0.61) },
        "cat" => Habit { distance: 5.0, down: 8.0, fill: 0.34, place: (0.44, 0.62) },
        "tree" => Habit { distance: 3.0, down: 0.5, fill: 0.66, place: (0.46, 0.50) },
        "boat" | "bag" => Habit { distance: 4.5, down: 16.0, fill: 0.36, place: (0.5, 0.58) },
        "mark" => Habit { distance: 20.0, down: 0.0, fill: 0.5, place: (0.5, 0.5) },
        "solid" => Habit { distance: 4.5, down: 20.0, fill: 0.5, place: (0.5, 0.55) },
        _ => Habit::default(),
    }
}

/// The points that have to be in the picture for the subject to be seen whole.
pub fn extent(scene: &Scene, t: &Thing, placed: &BTreeMap<String, Placed>) -> Vec<V3> {
    let p = placed.get(&t.id).copied();
    let mut v = match (t.kind.id, p) {
        ("figure", _) => scene.things.iter().filter(|f| f.kind.id == "figure").flat_map(|f| figure::extent(scene, f, placed)).collect(),
        ("cat", Some(p)) => cat::extent(t, p.at, p.turn),
        ("tree", Some(p)) => outdoors::tree_extent(t, p.at, scene.seed, page_right(scene)),
        (_, Some(p)) => p.corners(),
        _ => vec![],
    };
    if t.kind.id == "vase" {
        for b in scene.things.iter().filter(|b| b.kind.id == "bouquet") {
            v.extend(botany::extent(scene, b, placed));
        }
    }
    // A load belongs to whoever carries it.
    for u in scene.things.iter().filter(|u| matches!(u.kind.id, "umbrella" | "bag")) {
        if let (Some(p), true) = (placed.get(&u.id), t.kind.id == "figure" && holder(scene, u).is_some()) {
            let s = u.num("size");
            v.push(p.at + UP * (s * if u.kind.id == "bag" { 1.0 } else { 0.62 }));
            v.extend([-1.0, 1.0].map(|q| p.at + page_right(scene) * (q * s * 0.48) + UP * (s * 0.4)));
        }
    }
    v
}

/// The picture's right, before the camera is solved.
fn page_right(scene: &Scene) -> V3 {
    RIGHT.turned(UP, azimuth(scene))
}

pub fn beam(ctx: &Ctx) -> Option<Beam> {
    room::beam(ctx)
}

pub fn receivers(ctx: &Ctx) -> Vec<Receiver> {
    let mut v = vec![];
    for t in &ctx.scene.things {
        let p = ctx.at(&t.id);
        let Some(y) = p.top else { continue };
        let mut c = p.corners();
        c.truncate(4);
        let pts: Vec<V3> = c.iter().map(|q| v3(q.x, y, q.z)).collect();
        let (plane, depth) = if t.kind.id == "table" && holds_subject(ctx.scene, t) {
            (Plane::Shadows, ctx.depth(p.at))
        } else {
            (Plane::Subject, props::behind(ctx, &p) + 1.9)
        };
        v.push(Receiver { id: t.id.clone(), y, region: curve::polygon(&ctx.cam.polygon(&pts)), plane, depth });
    }
    if !still_life(ctx.scene) && ctx.scene.first("mark").is_none() {
        v.push(Receiver { id: "ground".into(), y: 0.0, region: outdoors::ground(ctx), plane: Plane::Shadows, depth: 1e6 });
    }
    v
}

fn indoors(scene: &Scene) -> bool {
    scene.first("land").is_none() && scene.first("rain").is_none()
}

/// What stands behind everything when no thing says so.
pub fn backdrop(ctx: &Ctx, out: &mut Out) {
    if ctx.scene.first("mark").is_some() {
        mark::ground(ctx, out);
    } else if ctx.scene.first("wall").is_none() && indoors(ctx.scene) {
        room::wall(ctx, None, back(ctx.scene, ctx.placed), out);
    }
}

/// What stands over water is seen in it.
pub fn reflect(ctx: &Ctx, out: &mut Out) {
    let Some(t) = ctx.scene.first("land").filter(|t| t.num("wet") > 0.05) else { return };
    let mut look = ctx.look;
    look.detail = look.detail.min(0.3);
    look.line = 0.0;
    look.hatch = 0.0;
    let mirror = Ctx {
        cam: ctx.cam.mirrored(0.0),
        look,
        light: ctx.light.clone(),
        palette: ctx.palette.clone(),
        receivers: vec![],
        beam: ctx.beam.clone(),
        ..*ctx
    };
    let mut seen = Out::default();
    for t in ctx.scene.things.iter().filter(|t| !matches!(t.kind.id, "land" | "rain" | "wall" | "window" | "door" | "table")) {
        draw(&mirror, t, &mut seen);
    }
    seen.units.sort_by(|a, b| a.plane.cmp(&b.plane).then(b.depth.total_cmp(&a.depth)));
    outdoors::water(ctx, t, seen.units, out);
}

pub fn draw(ctx: &Ctx, t: &Thing, out: &mut Out) {
    match t.kind.id {
        "vase" => vessel::draw(ctx, t, out),
        "bouquet" => botany::draw(ctx, t, out),
        "petals" => botany::fallen(ctx, t, out),
        "table" => room::table(ctx, t, out),
        "window" => room::window(ctx, t, out),
        "wall" => room::wall(ctx, Some(t), ctx.at(&t.id).at.z, out),
        "door" => props::door(ctx, t, out),
        "bench" => props::bench(ctx, t, out),
        "chair" => props::chair(ctx, t, out),
        "figure" => figure::draw(ctx, t, out),
        "cat" => cat::draw(ctx, t, out),
        "boat" => props::boat(ctx, t, out),
        "umbrella" => props::umbrella(ctx, t, out),
        "bag" => props::bag(ctx, t, out),
        "tree" => outdoors::tree(ctx, t, out),
        "land" => outdoors::land(ctx, t, out),
        "rain" => outdoors::rain(ctx, t, out),
        "solid" => props::plain(ctx, t, out),
        "mark" => mark::draw(ctx, t, out),
        _ => {}
    }
}

/// The page's own colour.
pub fn paper(ctx: &Ctx) -> Color {
    if ctx.scene.first("mark").is_some() {
        return ctx.palette.role("paper");
    }
    if ctx.look.family == Family::Ink { ctx.look.paper } else { ctx.painter().tone(ctx.palette.role("wall"), 0.3, 1.0, 0.0) }
}
