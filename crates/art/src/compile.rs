//! From a scene to units of pieces: solve where everything stands, set the camera, let each
//! generator draw, join the cast shadows, and sort back to front.

use std::collections::BTreeMap;

use serde_json::{Map, Value, json};
use vansoncraft_color::BlendMode;
use vansoncraft_color::Color;
use vansoncraft_geom::{PathData, Point, Rect, Shape};

use crate::Error;
use crate::curve;
use crate::paint::{Family, Fill, Look, Painter, Plane, Role, Unit, minus, union, within};
use crate::scene::{Scene, Thing};
use crate::space::{Camera, DOWN, Frame, RIGHT, UP, V3, cast, v3};
use crate::things;
use crate::tone::{self, Light, Palette};

/// Where a thing stands and how much room it takes.
#[derive(Clone, Copy, Debug)]
pub struct Placed {
    /// The middle of its foot.
    pub at: V3,
    pub turn: f64,
    /// Half its width, its height, half its depth.
    pub half: V3,
    /// The height things rest on it at.
    pub top: Option<f64>,
    /// How far what it rests on stands above the ground: hanging feet have this much room.
    pub drop: f64,
}

impl Placed {
    pub fn middle(&self) -> V3 {
        self.at + UP * (self.half.y * 0.5)
    }
    pub fn corners(&self) -> Vec<V3> {
        let mut out = vec![];
        for y in [0.0, self.half.y] {
            for (sx, sz) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                out.push(self.at + v3(self.half.x * sx, 0.0, self.half.z * sz).turned(UP, self.turn) + UP * y);
            }
        }
        out
    }
}

/// The camera as solved: kept with the scene so that changing one thing doesn't move the rest.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub target: V3,
    pub distance: f64,
    pub azimuth: f64,
    pub height: f64,
    pub pitch: f64,
    pub parallel: bool,
    pub frame: Frame,
    /// Where the window that nobody placed was put (its x and y). The sun chose the spot once; when the
    /// hour changes, the light moves and the window doesn't.
    pub window: Option<(f64, f64)>,
}

impl View {
    pub fn camera(&self) -> Camera {
        let mut c = Camera::new(self.target, self.distance, self.azimuth, self.height, self.pitch, self.parallel);
        c.frame = self.frame;
        c
    }
    pub fn to_json(&self) -> Value {
        let mut v = vec![
            self.target.x,
            self.target.y,
            self.target.z,
            self.distance,
            self.azimuth,
            self.height,
            self.pitch,
            f64::from(u8::from(self.parallel)),
            self.frame.k,
            self.frame.ox,
            self.frame.oy,
        ];
        v.extend(self.window.iter().flat_map(|w| [w.0, w.1]));
        json!(v)
    }
    pub fn from_json(v: &Value) -> Option<Self> {
        let n: Vec<f64> = v.as_array()?.iter().filter_map(Value::as_f64).filter(|n| n.abs() < 1e7).collect();
        let [x, y, z, distance, azimuth, height, pitch, parallel, k, ox, oy, rest @ ..] = n.as_slice() else { return None };
        (*distance > 1e-3 && *k > 1e-6).then(|| Self {
            target: v3(*x, *y, *z),
            distance: *distance,
            azimuth: *azimuth,
            height: *height,
            pitch: *pitch,
            parallel: *parallel > 0.5,
            frame: Frame { k: *k, ox: *ox, oy: *oy },
            window: rest.first().copied().zip(rest.get(1).copied()),
        })
    }
}

/// A surface that shadows fall on.
#[derive(Clone, Debug)]
pub struct Receiver {
    pub id: String,
    pub y: f64,
    /// Its top as it appears.
    pub region: PathData,
    pub plane: Plane,
    pub depth: f64,
}

/// The pane openings of a window that the sun comes through, in the wall's plane.
#[derive(Clone, Debug)]
pub struct Beam {
    pub z: f64,
    /// Each pane: left, bottom, right, top.
    pub panes: Vec<[f64; 4]>,
}

/// Something measured about the construction, for the critic and the reply.
#[derive(Clone, Debug, PartialEq)]
pub struct Note {
    pub unit: String,
    /// What was checked: `contact`, `balance`, `reach`, `weight`…
    pub what: &'static str,
    pub ok: bool,
    pub says: String,
}

/// Everything a generator reads.
pub struct Ctx<'a> {
    pub scene: &'a Scene,
    pub placed: &'a BTreeMap<String, Placed>,
    pub cam: Camera,
    pub view: View,
    pub light: Light,
    pub palette: Palette,
    pub look: Look,
    pub receivers: Vec<Receiver>,
    pub beam: Option<Beam>,
    /// How far behind the subject counts as distance.
    pub subject_depth: f64,
}

/// What the generators make.
#[derive(Default)]
pub struct Out {
    pub units: Vec<Unit>,
    /// Lines of action, by unit.
    pub gesture: Vec<(String, Vec<Point>)>,
    /// Axes, ellipses, joints and other construction, by unit.
    pub guides: Vec<(String, PathData)>,
    pub notes: Vec<Note>,
    /// Shadows cast: who casts, on which receiver, the shape.
    casts: Vec<(String, String, PathData)>,
}

impl Out {
    pub fn guide(&mut self, unit: &str, path: PathData) {
        if !path.is_empty() {
            self.guides.push((unit.to_string(), path));
        }
    }
    pub fn note(&mut self, unit: &str, what: &'static str, ok: bool, says: impl Into<String>) {
        self.notes.push(Note { unit: unit.to_string(), what, ok, says: says.into() });
    }
    pub fn unit(&self, key: &str) -> Option<&Unit> {
        self.units.iter().find(|u| u.key == key)
    }
}

impl Ctx<'_> {
    pub fn painter(&self) -> Painter<'_> {
        Painter { light: &self.light, look: self.look, seed: self.scene.seed }
    }
    pub fn at(&self, id: &str) -> Placed {
        self.placed.get(id).copied().unwrap_or(Placed { at: V3::default(), turn: 0.0, half: v3(1.0, 1.0, 1.0), top: None, drop: 0.0 })
    }
    pub fn narrative(&self) -> bool {
        self.look.family == Family::Narrative
    }
    pub fn minimal(&self) -> bool {
        self.look.family == Family::Minimal
    }
    /// Whether a detail of this importance (0 needed … 1 pure decoration) is drawn. Lowering
    /// `detail` therefore always drops the least important first.
    pub fn shows(&self, rank: f64) -> bool {
        let d = if self.minimal() { self.look.detail * 0.55 } else { self.look.detail };
        rank <= d
    }
    /// Depth behind the subject (cm), for the air between.
    pub fn far(&self, p: V3) -> f64 {
        (self.cam.depth(p) - self.subject_depth).max(0.0)
    }
    /// How much sun gets to `p`: all of it outdoors, and only what comes through a pane where a
    /// window lets it in.
    pub fn sun_at(&self, p: V3) -> f64 {
        let Some(b) = &self.beam else { return 1.0 };
        let l = self.light.dir;
        if p.z <= b.z || l.z >= -1e-3 {
            return 0.35;
        }
        let t = (b.z - p.z) / l.z;
        let (x, y) = (p.x + l.x * t, p.y + l.y * t);
        // Near an edge the light falls off over a few centimetres.
        let inside = b.panes.iter().map(|[x0, y0, x1, y1]| (x - x0).min(x1 - x).min(y - y0).min(y1 - y)).fold(f64::MIN, f64::max);
        0.22 + 0.78 * curve::ease(-9.0, 3.0, inside)
    }
    /// Key light on a surface at `p` that faces `n`; thin things (`through` > 0) also glow when lit
    /// from behind.
    pub fn lit(&self, p: V3, n: V3, through: f64) -> f64 {
        let d = n.dot(self.light.dir);
        d.max(-d * through).max(0.0) * self.sun_at(p)
    }
    pub fn seen(&self, pts: &[V3]) -> Vec<Point> {
        self.cam.line(pts)
    }
    pub fn depth(&self, p: V3) -> f64 {
        self.cam.depth(p)
    }
    /// The surface a thing rests on.
    fn below(&self, t: &str) -> Option<&Receiver> {
        let mut at = self.scene.thing(t);
        for _ in 0..8 {
            let on = at.and_then(|t| t.said("on").or_else(|| t.said("in")))?;
            if let Some(r) = self.receivers.iter().find(|r| r.id == on) {
                return Some(r);
            }
            at = self.scene.thing(on);
        }
        None
    }
    /// Throw the shadow of a convex set of points on what the thing rests on and on the ground.
    pub fn cast(&self, out: &mut Out, unit: &str, pts: &[V3]) {
        let thing = unit.split('.').next().unwrap_or(unit);
        let low = pts.iter().map(|p| p.y).fold(f64::INFINITY, f64::min);
        let first = self.below(thing);
        for r in first.into_iter().chain(self.receivers.iter().filter(|r| r.id == "ground" && first.is_none_or(|f| f.id != "ground"))) {
            if low < r.y - 1.0 && r.id != "ground" {
                continue;
            }
            let on: Vec<V3> = pts.iter().map(|p| cast(v3(p.x, p.y.max(r.y), p.z), self.light.dir, r.y)).collect();
            let shape = curve::polygon(&curve::hull(&self.cam.line(&on)));
            if !shape.is_empty() {
                out.casts.push((unit.to_string(), r.id.clone(), shape));
            }
        }
    }
    /// The shadow of a row of balls (a limb, a stem): the hull of each neighbouring pair.
    pub fn cast_balls(&self, out: &mut Out, unit: &str, balls: &[(V3, f64)]) {
        let (u, v) = self.light.dir.basis();
        let disc = |(c, r): &(V3, f64)| -> Vec<V3> {
            (0..12)
                .map(|i| {
                    let (s, k) = (std::f64::consts::TAU * f64::from(i) / 12.0).sin_cos();
                    *c + u * (k * r) + v * (s * r)
                })
                .collect()
        };
        match balls {
            [one] => self.cast(out, unit, &disc(one)),
            _ => {
                for w in balls.windows(2) {
                    let pts: Vec<V3> = w.iter().flat_map(&disc).collect();
                    self.cast(out, unit, &pts);
                }
            }
        }
    }
    /// The page as a path, and a little beyond.
    pub fn page(&self) -> PathData {
        let (w, h) = (self.scene.width, self.scene.height);
        curve::polygon(&[Point::new(0.0, 0.0), Point::new(w, 0.0), Point::new(w, h), Point::new(0.0, h)])
    }
    pub fn role(&self, t: &Thing, setting: &str, role: &str) -> Color {
        t.color(setting).unwrap_or_else(|| self.palette.role(role))
    }
}

/// A scene drawn: everything needed to put it in a document or to look at it.
pub struct Drawn {
    pub units: Vec<Unit>,
    pub gesture: Vec<(String, Vec<Point>)>,
    pub guides: Vec<(String, PathData)>,
    pub notes: Vec<Note>,
    pub view: View,
    pub look: Look,
    pub paper: Color,
    pub placed: BTreeMap<String, Placed>,
}

fn look(scene: &Scene, palette: &Palette) -> Look {
    let family = match scene.style.get("family").and_then(Value::as_str) {
        Some("ink") => Family::Ink,
        Some("minimal") => Family::Minimal,
        _ => Family::Narrative,
    };
    let n = |k: &str, d: f64| scene.style.get(k).and_then(Value::as_f64).unwrap_or(d);
    let (line, hatch) = match family {
        Family::Narrative => (0.22, 0.0),
        Family::Ink => (0.8, 0.8),
        Family::Minimal => (0.0, 0.0),
    };
    let organic = if family == Family::Minimal { 0.25 } else { 0.6 };
    Look {
        family,
        line: n("line", line),
        hatch: n("hatch", hatch),
        detail: n("detail", 0.7),
        organic: n("organic", organic),
        ink: palette.role("ink"),
        paper: tone::mix(palette.role("paper"), Color::WHITE, 0.25),
        pen: (scene.width * scene.height).sqrt() / 420.0,
    }
}

/// Where everything stands.
pub fn place(scene: &Scene) -> BTreeMap<String, Placed> {
    let mut out: BTreeMap<String, Placed> = BTreeMap::new();
    // A thing waits for what it rests on or stands near; links never circle (checked).
    for _ in 0..=scene.things.len() {
        for t in &scene.things {
            if out.contains_key(&t.id) || things::waits_for(scene, t).iter().any(|i| !out.contains_key(i)) {
                continue;
            }
            let mut p = place_one(scene, t, &out);
            make_room(scene, t, &mut p, &out);
            out.insert(t.id.clone(), p);
        }
    }
    things::settle(scene, &mut out);
    out
}

/// Nobody said where on the table it goes: beside what is there already, not inside it. A small
/// thing goes a little in front, a big one a little behind.
fn make_room(scene: &Scene, t: &Thing, p: &mut Placed, done: &BTreeMap<String, Placed>) {
    let loose = |t: &Thing| {
        !matches!(t.kind.id, "wall" | "window" | "door" | "land" | "rain" | "mark" | "bouquet")
            && things::holder(scene, t).is_none()
            && t.said("in").is_none()
    };
    let told = ["x", "z", "along"].iter().any(|k| t.given(k).is_some()) || t.said("near").is_some();
    if told || !loose(t) {
        return;
    }
    let there: Vec<&Placed> =
        scene.things.iter().filter(|o| o.id != t.id && o.said("on") == t.said("on") && loose(o)).filter_map(|o| done.get(&o.id)).collect();
    let Some(first) = there.first() else { return };
    let clash =
        |at: V3| there.iter().any(|o| (at.x - o.at.x).abs() < (p.half.x + o.half.x) * 0.98 && (at.z - o.at.z).abs() < (p.half.z + o.half.z) * 0.98);
    if !clash(p.at) {
        return;
    }
    let (right, front) = match p.half.y / first.half.y.max(0.1) {
        r if r < 0.45 => (0.85, 0.55),
        r if r > 2.2 => (0.8, -0.6),
        _ => (1.0, 0.0),
    };
    let gap = p.half.x.min(first.half.x).mul_add(0.35, 1.0).min(40.0);
    let step = v3((p.half.x + first.half.x + gap) * right, 0.0, (p.half.z + first.half.z + gap) * front);
    let spot = (0..24).map(|i| {
        let side = if i % 2 == 0 { 1.0 } else { -1.0 };
        let far = 1.0 + 0.3 * f64::from(i / 2);
        first.at + v3(step.x * side * far, 0.0, step.z * far)
    });
    // Best where it covers none of the others as we see it.
    let hides = |at: V3| there.iter().skip(1).any(|o| (at.x - o.at.x).abs() < (p.half.x + o.half.x) * 0.8);
    if let Some(s) = spot.clone().find(|s| !clash(*s) && !hides(*s)).or_else(|| spot.clone().find(|s| !clash(*s))) {
        (p.at.x, p.at.z) = (s.x, s.z);
    }
}

fn place_one(scene: &Scene, t: &Thing, done: &BTreeMap<String, Placed>) -> Placed {
    let half = things::size(scene, t);
    let mut at = V3::default();
    let on = t.said("on").and_then(|i| done.get(i));
    if let Some(s) = on {
        at = v3(s.at.x, s.top.unwrap_or(s.at.y + s.half.y), s.at.z);
        if let Some(a) = t.given("along") {
            at = at + facing(s.turn).0 * (a * (s.half.x - half.x).max(0.0));
        }
    }
    if let Some(n) = t.said("near").and_then(|i| done.get(i)) {
        let gap = t.num("gap");
        let (dx, dz) = (n.half.x + half.x + gap, n.half.z + half.z + gap);
        at = match t.word("side") {
            "left" => v3(n.at.x - dx, at.y, n.at.z),
            "front" => v3(n.at.x, at.y, n.at.z + dz),
            "behind" => v3(n.at.x, at.y, n.at.z - dz),
            _ => v3(n.at.x + dx, at.y, n.at.z),
        };
        if on.is_none() {
            at.y = n.at.y;
        }
    }
    let mut turn = t.given("turn").unwrap_or_else(|| things::turned(scene, t));
    if let Some(h) = things::holder(scene, t) {
        let (held, faces) = things::figure::held_at(scene, h, done, t);
        at = held;
        turn += faces;
    }
    at = v3(t.or("x", at.x), t.or("y", at.y), t.or("z", at.z));
    Placed { at, turn, half, top: things::top(t).map(|h| at.y + h), drop: on.map_or(0.0, |s| (at.y - s.at.y).max(0.0)) }
}

/// The camera that shows the subject as asked, or as such a subject is usually best seen.
fn solve_view(scene: &Scene, placed: &BTreeMap<String, Placed>) -> View {
    let (view, back) = view_from(scene, placed, 1.0);
    // Room for the others comes from walking back, not only from a wider lens.
    if back > 1.3 && !scene.camera.contains_key("distance") { view_from(scene, placed, back.min(5.0)).0 } else { view }
}

/// The view from `back` times as far as its subject needs, and how much smaller the subject had to
/// be for the others to fit.
fn view_from(scene: &Scene, placed: &BTreeMap<String, Placed>, back: f64) -> (View, f64) {
    let c = &scene.camera;
    let n = |k: &str| c.get(k).and_then(Value::as_f64);
    let subject = things::subject(scene);
    let pts = subject.map(|t| things::extent(scene, t, placed)).unwrap_or_default();
    let (mut lo, mut hi) = (v3(f64::MAX, f64::MAX, f64::MAX), v3(f64::MIN, f64::MIN, f64::MIN));
    for p in &pts {
        lo = v3(lo.x.min(p.x), lo.y.min(p.y), lo.z.min(p.z));
        hi = v3(hi.x.max(p.x), hi.y.max(p.y), hi.z.max(p.z));
    }
    if pts.is_empty() {
        (lo, hi) = (v3(-10.0, 0.0, -10.0), v3(10.0, 20.0, 10.0));
    }
    let habit = subject.map(|t| things::habit(scene, t)).unwrap_or_default();
    let target = (lo + hi) * 0.5;
    let span = (hi.y - lo.y).max((hi.x - lo.x) * 0.7).max(1.0);
    let distance = n("distance").unwrap_or(span * habit.distance * back);
    let word = c.get("view").and_then(Value::as_str);
    let down: f64 = match word {
        Some("low") => -9.0,
        Some("high") => 30.0,
        Some("top") => 56.0,
        _ => habit.down,
    };
    let height = crate::space::between(n("height").unwrap_or(distance * down.to_radians().tan()), -distance * 3.0, distance * 3.0);
    // Looking steeply down with an upright picture plane would stretch things: tip the camera.
    let pitch = n("pitch").unwrap_or(0.0).max(if word == Some("top") { 40.0 } else { 0.0 }) + if word == Some("high") { 14.0 } else { 0.0 };
    let mut view = View {
        target,
        distance,
        azimuth: things::azimuth(scene),
        height,
        pitch,
        parallel: c.get("projection").and_then(Value::as_str) == Some("parallel"),
        frame: Frame::default(),
        window: None,
    };
    let seen = view.camera().line(&pts);
    let Some(b) = bounds(&seen) else { return (view, 1.0) };
    let fill = n("fill").unwrap_or(habit.fill);
    let k =
        (scene.height * fill / b.height().max(1e-6)).min(if n("fill").is_some() { f64::INFINITY } else { scene.width * 0.86 / b.width().max(1e-6) });
    let (px, py) = (n("placeX").unwrap_or(habit.place.0), n("placeY").unwrap_or(habit.place.1));
    let mid = b.center();
    view.frame = Frame { k, ox: scene.width * px - mid.x * k, oy: scene.height * py - mid.y * k };
    if n("fill").is_none() {
        let free = (n("placeX").is_none(), n("placeY").is_none());
        for t in company(scene, subject) {
            let bare = View { frame: Frame::default(), ..view };
            view.frame = let_in(scene, view.frame, b, &bare.camera().line(&things::extent(scene, t, placed)), free);
        }
    }
    (view, k / view.frame.k.max(1e-9))
}

/// The others in the picture: whoever was named belongs in the frame, not only the subject. What
/// the subject rests on may run out of it, as a table does in a still life.
fn company<'a>(scene: &'a Scene, subject: Option<&'a Thing>) -> impl Iterator<Item = &'a Thing> {
    let under = subject.and_then(|s| s.said("on"));
    scene.things.iter().filter(move |t| {
        !matches!(t.kind.id, "wall" | "window" | "land" | "rain" | "mark" | "bouquet")
            // A table is seen by what stands on it.
            && !(things::top(t).is_some() && scene.things.iter().any(|o| o.said("on") == Some(t.id.as_str())))
            && Some(t.id.as_str()) != under
            && subject.is_none_or(|s| s.id != t.id)
            && things::holder(scene, t).is_none()
    })
}

/// The frame drawn back and moved, no more than it takes, until `pts` (camera units) are in it
/// with the subject. One so far off that the subject would shrink to nothing stays out.
fn let_in(scene: &Scene, f: Frame, subject: Rect, pts: &[Point], free: (bool, bool)) -> Frame {
    let Some(b) = bounds(pts) else { return f };
    let (mx, my) = (scene.width * 0.06, scene.height * 0.06);
    let all = b.union(subject);
    let k = f.k.min((scene.width - 2.0 * mx) / all.width().max(1e-6)).min((scene.height - 2.0 * my) / all.height().max(1e-6));
    if k < f.k * 0.28 {
        return f;
    }
    // Drawn back about the subject, then slid until both edges are in. The further back, the more
    // it is a picture of them together: their middle goes to the middle.
    let c = subject.center();
    let far = ((f.k / k - 1.0) / 1.2).clamp(0.0, 1.0);
    let toward = |at: f64, c: f64, all: f64, page: f64| at + (page - (all - c) * k - at) * far;
    let cx = toward(c.x * f.k + f.ox, c.x, all.center().x, scene.width * 0.5);
    let cy = toward(c.y * f.k + f.oy, c.y, all.center().y, scene.height * 0.56);
    let slide = |o: f64, lo: f64, hi: f64, from: f64, to: f64, free: bool| {
        if !free {
            return o;
        }
        o + (from - (lo * k + o)).max(0.0) - ((hi * k + o) - to).max(0.0)
    };
    Frame {
        k,
        ox: slide(cx - c.x * k, all.x0, all.x1, mx, scene.width - mx, free.0),
        oy: slide(cy - c.y * k, all.y0, all.y1, my, scene.height - my, free.1),
    }
}

pub fn bounds(pts: &[Point]) -> Option<Rect> {
    let mut it = pts.iter().filter(|p| p.x.is_finite() && p.y.is_finite());
    let first = it.next()?;
    Some(it.fold(Rect::from_points(*first, *first), |r, p| r.union_pt(*p)))
}

/// Draw a scene. With `keep`, the camera stays as it was solved before.
pub fn compile(scene: &Scene, keep: Option<View>) -> Result<Drawn, Error> {
    let mut placed = place(scene);
    let free = scene.first("window").filter(|w| ["x", "y"].iter().all(|k| w.given(k).is_none()) && w.said("near").is_none());
    let window = free.and_then(|w| placed.get_mut(&w.id));
    let settled = window.map(|p| {
        if let Some((x, y)) = keep.and_then(|v| v.window) {
            (p.at.x, p.at.y) = (x, y);
        }
        (p.at.x, p.at.y)
    });
    let view = View { window: settled, ..keep.unwrap_or_else(|| solve_view(scene, &placed)) };
    let cam = view.camera();
    let light = Light::new(&scene.light);
    let palette = Palette::new(&scene.palette);
    let look = look(scene, &palette);
    let mut ctx =
        Ctx { scene, placed: &placed, cam, view, light, palette, look, receivers: vec![], beam: None, subject_depth: cam.depth(view.target) };
    ctx.beam = things::beam(&ctx);
    ctx.receivers = things::receivers(&ctx);
    let mut out = Out::default();
    things::backdrop(&ctx, &mut out);
    for t in &scene.things {
        things::draw(&ctx, t, &mut out);
    }
    things::reflect(&ctx, &mut out);
    shadows(&ctx, &mut out);
    emphasise(&ctx, &mut out);
    tidy(&ctx, &mut out);
    set_down(scene, &mut out);
    let paper = things::paper(&ctx);
    Ok(Drawn { units: out.units, gesture: out.gesture, guides: out.guides, notes: out.notes, view, look, paper, placed: placed.clone() })
}

/// Join what is cast on each receiver, one shape for each thing that casts, none darkening twice.
fn shadows(ctx: &Ctx, out: &mut Out) {
    if ctx.look.family == Family::Ink && ctx.look.hatch < 0.01 {
        return;
    }
    let casts = std::mem::take(&mut out.casts);
    for r in &ctx.receivers {
        let mut by: BTreeMap<&str, Vec<PathData>> = BTreeMap::new();
        for (unit, on, shape) in &casts {
            if *on == r.id {
                by.entry(unit.split('.').next().unwrap_or(unit)).or_default().push(shape.clone());
            }
        }
        // What the window doesn't light is in shade already.
        let lit = ctx.beam.as_ref().map(|b| patches(ctx, b, r.y));
        let mut unit = Unit::new(format!("shadow.{}", r.id), format!("Shadows on {}", r.id), r.plane, r.depth);
        let color = match ctx.look.family {
            Family::Ink => tone::mix(ctx.look.paper, ctx.look.ink, 0.30),
            _ => ctx.light.shadow_multiplier(),
        };
        let strength = (1.0 - 0.72 * ctx.light.soft).clamp(0.15, 1.0);
        let mut taken: Vec<PathData> = vec![];
        if let Some(lit) = &lit {
            let shade = minus(&within(&r.region, &ctx.page()), lit);
            if let Some(p) = unit.add("shade", "Room shade", Role::Tone, shade.clone(), Fill::Flat(color)) {
                p.blend = BlendMode::Multiply;
                p.opacity = strength;
            }
            taken.push(shade);
            // Where the sun doesn't reach, a thing still darkens what it stands on.
            for t in ctx.scene.things.iter().filter(|t| matches!(t.kind.id, "chair" | "cat" | "figure" | "bag" | "solid" | "boat")) {
                let place = ctx.at(&t.id);
                if (place.at.y - r.y).abs() > 0.5 {
                    continue;
                }
                let square = matches!(t.kind.id, "chair" | "solid");
                let foot: Vec<V3> = curve::steps(if square { 4 } else { 24 })
                    .map(|q| {
                        let (s, c) = ((q + if square { 0.125 } else { 0.0 }) * std::f64::consts::TAU).sin_cos();
                        let k = if square { 1.5 } else { 1.0 };
                        place.at + v3(place.half.x * c * k, 0.0, place.half.z * s * k).turned(UP, place.turn)
                    })
                    .collect();
                let shape = within(&within(&curve::polygon(&ctx.cam.polygon(&foot)), &r.region), &ctx.page());
                if let Some(p) = unit.add(format!("{}/under", t.id), format!("Under {}", t.id), Role::Tone, shape, Fill::Flat(color)) {
                    p.blend = BlendMode::Multiply;
                    p.opacity = strength * 0.55;
                }
            }
        }
        for (thing, shapes) in by {
            let mut shape = within(&within(&union(&shapes), &r.region), &ctx.page());
            for t in &taken {
                shape = minus(&shape, t);
            }
            if crate::paint::area(&shape) < 1.0 {
                continue;
            }
            if let Some(p) = unit.add(thing, format!("{thing} shadow"), Role::Tone, shape.clone(), Fill::Flat(color)) {
                p.blend = BlendMode::Multiply;
                p.opacity = strength;
            }
            taken.push(shape);
        }
        if !unit.pieces.is_empty() {
            out.units.push(unit);
        }
    }
}

/// The sunlit shapes a window throws on the level `y`.
fn patches(ctx: &Ctx, b: &Beam, y: f64) -> PathData {
    let panes: Vec<PathData> = b
        .panes
        .iter()
        .map(|[x0, y0, x1, y1]| {
            let c = [v3(*x0, y0.max(y), b.z), v3(*x1, y0.max(y), b.z), v3(*x1, y1.max(y), b.z), v3(*x0, y1.max(y), b.z)];
            curve::polygon(&ctx.cam.polygon(&c.map(|p| cast(p, ctx.light.dir, y))))
        })
        .collect();
    union(&panes)
}

/// The lightness what stands behind the subjects has, by area.
fn ground_tone(out: &Out) -> Option<Color> {
    let mut sum = [0.0; 4];
    for p in out.units.iter().filter(|u| u.plane < Plane::Shadows).flat_map(|u| &u.pieces) {
        let color = match &p.fill {
            Fill::Flat(c) => *c,
            Fill::Linear { stops, .. } | Fill::Radial { stops, .. } => match (stops.first(), stops.last()) {
                (Some(a), Some(b)) => tone::mix(a.1, b.1, 0.5),
                _ => continue,
            },
            Fill::None => continue,
        };
        let a = crate::paint::area(&p.path) * p.opacity;
        let rgb = color.to_rgb();
        for (s, v) in sum.iter_mut().zip([rgb[0], rgb[1], rgb[2], 1.0]) {
            *s += f64::from(v) * a;
        }
    }
    let [r, g, b, a] = sum;
    (a > 0.0).then(|| Color::rgb((r / a) as f32, (g / a) as f32, (b / a) as f32))
}

/// Set a thing's colours apart from the ground behind it, or closer to it.
fn emphasise(ctx: &Ctx, out: &mut Out) {
    let asks: BTreeMap<&str, f64> = ctx.scene.things.iter().map(|t| (t.id.as_str(), t.num("emphasis"))).filter(|(_, e)| e.abs() > 0.01).collect();
    if asks.is_empty() {
        return;
    }
    let Some(ground) = ground_tone(out) else { return };
    let level = tone::lightness(ground);
    for u in &mut out.units {
        let Some(e) = asks.get(u.thing()).copied() else { continue };
        // The unit moves as one, so its own light and shade stay as they were to each other.
        let own: Vec<f64> = u
            .pieces
            .iter()
            .filter(|p| p.role == crate::paint::Role::Mass)
            .filter_map(|p| match &p.fill {
                Fill::Flat(c) => Some(tone::lightness(*c)),
                _ => None,
            })
            .collect();
        let mean = if own.is_empty() { 0.5 } else { own.iter().sum::<f64>() / own.len() as f64 };
        let away = if mean >= level { 1.0 } else { -1.0 };
        let change = |c: &mut Color| {
            *c = if e > 0.0 { tone::shift(*c, 0.24 * e * away, 1.0 + 0.45 * e, 0.0) } else { tone::mix(*c, ground, -0.55 * e) };
        };
        for p in &mut u.pieces {
            match &mut p.fill {
                Fill::Flat(c) => change(c),
                Fill::Linear { stops, .. } | Fill::Radial { stops, .. } => stops.iter_mut().for_each(|s| change(&mut s.1)),
                Fill::None => {}
            }
            if e < 0.0
                && let Some(m) = &mut p.mark
            {
                change(&mut m.color);
            }
        }
    }
}

/// Move the finished drawing to where the scene stands in the document.
fn set_down(scene: &Scene, out: &mut Out) {
    if scene.at == (0.0, 0.0) {
        return;
    }
    let a = vansoncraft_geom::Affine::translate(scene.at);
    for p in out.units.iter_mut().flat_map(|u| &mut u.pieces) {
        *p = p.moved(scene.at);
    }
    for (_, l) in &mut out.gesture {
        l.iter_mut().for_each(|p| *p = a * *p);
    }
    for (_, g) in &mut out.guides {
        g.transform(a);
    }
}

/// Leave out what can't be seen, and sort back to front.
fn tidy(ctx: &Ctx, out: &mut Out) {
    let page = Rect::new(0.0, 0.0, ctx.scene.width, ctx.scene.height);
    for u in &mut out.units {
        u.pieces.retain(|p| {
            let b = p.path.to_bezpath().bounding_box();
            b.x0.is_finite()
                && b.x1.is_finite()
                && b.y0.is_finite()
                && b.y1.is_finite()
                && b.x1 >= page.x0
                && b.x0 <= page.x1
                && b.y1 >= page.y0
                && b.y0 <= page.y1
        });
    }
    // Clean outlines: no two anchors on one spot, for whoever edits them next.
    for s in out.units.iter_mut().flat_map(|u| &mut u.pieces).flat_map(|p| &mut p.path.subpaths) {
        vansoncraft_pathops::addons::merge_duplicate_anchors(s, 0.02);
        vansoncraft_pathops::addons::retract_tiny_handles(s, 0.01);
    }
    out.units.retain(|u| !u.pieces.is_empty());
    // Stable: units made in order at one depth stay in it.
    out.units.sort_by(|a, b| a.plane.cmp(&b.plane).then(b.depth.total_cmp(&a.depth)));
}

/// The scene's compact facts, for replies: how many pieces each thing took.
pub fn tally(units: &[Unit]) -> Map<String, Value> {
    let mut m: BTreeMap<String, usize> = BTreeMap::new();
    for u in units {
        *m.entry(u.thing().to_string()).or_default() += u.pieces.len();
    }
    m.into_iter().map(|(k, v)| (k, v.into())).collect()
}

/// Level directions of a thing turned by `deg`: its right and its front.
pub fn facing(deg: f64) -> (V3, V3) {
    (RIGHT.turned(UP, deg), v3(0.0, 0.0, 1.0).turned(UP, deg))
}

/// The straight-down direction, for hanging things.
pub const fn hang() -> V3 {
    DOWN
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    /// From above, a wide bowl's flowers stood behind it: they went by another measure of depth.
    #[test]
    fn flowers_stand_in_the_vessel_from_every_height() {
        for form in ["bowl", "bottle", "round"] {
            for camera in ["low", "eye", "high", "top"] {
                let s = Scene::new(&json!({"camera": camera, "things": ["table", {"kind": "vase", "form": form, "on": "table"}, {"kind": "bouquet", "in": "vase", "count": 9}]})).unwrap();
                let d = compile(&s, None).unwrap();
                let vase = d.units.iter().position(|u| u.key == "vase").unwrap();
                assert!(d.units.iter().skip(vase).filter(|u| u.key.starts_with("bouquet.")).count() == 9, "{form} {camera}");
            }
        }
    }

    #[test]
    fn things_on_one_table_stand_beside_each_other() {
        let s =
            Scene::new(&json!({"things": ["table", {"kind": "vase", "on": "table"}, {"id": "petals", "kind": "petals", "on": "table", "count": 1},
            {"id": "second", "kind": "vase", "on": "table"}, {"kind": "chair"}, {"kind": "person"}]}))
            .unwrap();
        let at = place(&s);
        let apart = |a: &str, b: &str| {
            let (a, b) = (at[a], at[b]);
            (a.at.x - b.at.x).abs() >= (a.half.x + b.half.x) * 0.98 || (a.at.z - b.at.z).abs() >= (a.half.z + b.half.z) * 0.98
        };
        for (a, b) in [("vase", "petals"), ("vase", "second"), ("table", "chair"), ("table", "person"), ("chair", "person")] {
            assert!(apart(a, b), "{a} is inside {b}");
        }
        assert_eq!((at["vase"].at.x, at["vase"].at.z), (at["table"].at.x, at["table"].at.z), "the first keeps its place");
        assert_eq!(at["petals"].at.y, at["vase"].at.y);
    }
}
