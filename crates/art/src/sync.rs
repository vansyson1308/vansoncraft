//! Putting a drawing in a document and changing it later without losing anyone's work.
//!
//! The scene, the solved camera and a record of every piece laid down stay with the document (its
//! foreign data, saved in the native file). For each piece the record holds the object's id and a
//! fingerprint of the shape and of the look it was given. When the scene changes, each piece is
//! merged three ways: what the engine last put there, what is there now, and what it would put
//! there. A shape or a look that someone changed is theirs and stays; an object they deleted stays
//! deleted; objects they drew among the engine's keep their place; a piece whose drawing didn't
//! change isn't touched at all. That is remembered while a thing is out of the picture, so going
//! back finds it again.
//!
//! The record comes from a file, so it is not trusted: an id in it is only acted on when the object
//! it names is where, and as, the engine would have left it.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use serde_json::{Map, Value, json};
use vansoncraft_color::Paint;
use vansoncraft_doc::appearance::Appearance;
use vansoncraft_doc::{Document, Node, NodeId, NodeKind};
use vansoncraft_geom::{Affine, PathData, Point, Rect, Shape, Vec2};

use crate::Error;
use crate::chance::{FNV_START, fnv};
use crate::compile::{Drawn, View, compile};
use crate::node::appearance;
use crate::paint::{Piece, Plane, Unit};
use crate::scene::Scene;

/// Where scenes live in the document's foreign data.
pub const KEY: &str = "artScenes";
/// Most revisions a scene remembers.
const MAX_LOG: usize = 40;
/// No drawing reaches this far; a record that says so is damaged.
const FAR: f64 = 1e7;

/// What the engine last put down for one piece: the object and fingerprints of its parts.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Laid {
    id: u64,
    shape: u64,
    look: u64,
    /// Everything else about the object: its name, locks, masks, notes…
    rest: u64,
    /// The shape and the look wherever they are, to know them again after a drag.
    form: u64,
    /// Where its first anchor was put.
    at: (f64, f64),
}

impl Laid {
    fn to_json(self) -> Value {
        json!([self.id, hex(self.shape), hex(self.look), hex(self.rest), hex(self.form), self.at.0, self.at.1])
    }
    fn from_json(p: &Value) -> Option<Self> {
        let print = |i: usize| unhex(p.get(i)?);
        Some(Self {
            id: p.get(0)?.as_u64()?,
            shape: print(1)?,
            look: print(2)?,
            rest: print(3)?,
            form: print(4)?,
            at: (number(p.get(5))?, number(p.get(6))?),
        })
    }
}

/// One unit as laid down.
#[derive(Clone, Debug, Default, PartialEq)]
struct Group {
    /// Its object; 0 while it has none.
    id: u64,
    /// The unit was let go: the engine leaves it alone from now on.
    released: bool,
    /// The group was deleted by hand, and stays deleted.
    gone: bool,
    /// The scene has no such unit now; what is here is what to remember if it comes back.
    away: bool,
    /// How far someone has dragged the whole unit.
    moved: (f64, f64),
    order: Vec<String>,
    pieces: BTreeMap<String, Laid>,
    /// Pieces deleted by hand.
    dropped: BTreeSet<String>,
    /// Pieces the drawing no longer has, which stayed because someone changed them.
    strays: BTreeSet<String>,
}

/// A scene as kept in a document.
#[derive(Clone, Debug)]
pub struct Kept {
    pub scene: Value,
    pub view: Option<View>,
    root: u64,
    /// The clipping path that hides what runs over the edge of the picture.
    page: Option<Laid>,
    planes: BTreeMap<String, u64>,
    units: BTreeMap<String, Group>,
    order: Vec<String>,
    /// Every revision: `{n, why, evidence, expect, changed, scene}`.
    pub log: Vec<Value>,
}

/// What a sync did, by unit.
#[derive(Clone, Debug, Default)]
pub struct Report {
    pub added: BTreeSet<String>,
    pub changed: BTreeSet<String>,
    pub removed: BTreeSet<String>,
    /// Pieces that someone changed by hand and that therefore stayed: `unit/piece` and what of it.
    pub kept: Vec<(String, &'static str)>,
    /// Units left alone because they are protected, locked, released or deleted by hand.
    pub held: BTreeMap<String, &'static str>,
    pub untouched: usize,
    pub pieces: usize,
    pub notes: Vec<crate::compile::Note>,
}

fn hex(v: u64) -> Value {
    Value::String(format!("{v:016x}"))
}
fn number(v: Option<&Value>) -> Option<f64> {
    v.and_then(Value::as_f64).filter(|n| n.abs() < FAR)
}
fn unhex(v: &Value) -> Option<u64> {
    u64::from_str_radix(v.as_str()?, 16).ok()
}

impl Group {
    fn to_json(&self) -> Value {
        let pieces: Map<String, Value> = self.pieces.iter().map(|(k, p)| (k.clone(), p.to_json())).collect();
        let mut m = Map::new();
        m.insert("id".into(), self.id.into());
        m.insert("pieces".into(), pieces.into());
        m.insert("order".into(), json!(self.order));
        if self.released {
            m.insert("released".into(), true.into());
        }
        if self.gone {
            m.insert("gone".into(), true.into());
        }
        if self.away {
            m.insert("away".into(), true.into());
        }
        if self.moved != (0.0, 0.0) {
            m.insert("moved".into(), json!([self.moved.0, self.moved.1]));
        }
        if !self.dropped.is_empty() {
            m.insert("dropped".into(), json!(self.dropped));
        }
        if !self.strays.is_empty() {
            m.insert("strays".into(), json!(self.strays));
        }
        m.into()
    }
    fn from_json(v: &Value) -> Option<Self> {
        let words = |k: &str| {
            v.get(k).and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect::<Vec<_>>()).unwrap_or_default()
        };
        let moved = |i: usize| number(v.get("moved").and_then(|m| m.get(i))).unwrap_or(0.0);
        Some(Self {
            id: v.get("id")?.as_u64()?,
            released: v.get("released").and_then(Value::as_bool).unwrap_or(false),
            gone: v.get("gone").and_then(Value::as_bool).unwrap_or(false),
            away: v.get("away").and_then(Value::as_bool).unwrap_or(false),
            moved: (moved(0), moved(1)),
            order: words("order"),
            pieces: v.get("pieces")?.as_object()?.iter().filter_map(|(k, p)| Some((k.clone(), Laid::from_json(p)?))).collect(),
            dropped: words("dropped").into_iter().collect(),
            strays: words("strays").into_iter().collect(),
        })
    }
}

impl Kept {
    fn to_json(&self) -> Value {
        json!({
            "scene": self.scene,
            "view": self.view.map(|v| v.to_json()),
            "root": self.root,
            "planes": self.planes,
            "page": self.page.map(Laid::to_json),
            "units": self.units.iter().map(|(k, g)| (k.clone(), g.to_json())).collect::<Map<_, _>>(),
            "order": self.order,
            "log": self.log,
        })
    }
    fn from_json(v: &Value) -> Option<Self> {
        Some(Self {
            scene: v.get("scene")?.clone(),
            view: v.get("view").and_then(View::from_json),
            root: v.get("root")?.as_u64()?,
            planes: v.get("planes")?.as_object()?.iter().filter_map(|(k, n)| Some((k.clone(), n.as_u64()?))).collect(),
            page: v.get("page").and_then(Laid::from_json),
            units: v.get("units")?.as_object()?.iter().filter_map(|(k, g)| Some((k.clone(), Group::from_json(g)?))).collect(),
            order: v
                .get("order")
                .and_then(Value::as_array)
                .map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect())
                .unwrap_or_default(),
            log: v.get("log").and_then(Value::as_array).cloned().unwrap_or_default(),
        })
    }
    /// No object stands for two things: of a record that says so, the first counts.
    fn untangled(mut self) -> Self {
        let mut seen = BTreeSet::from([self.root]);
        self.page = self.page.filter(|l| seen.insert(l.id));
        self.planes.retain(|_, id| seen.insert(*id));
        for g in self.units.values_mut() {
            if g.id != 0 && !seen.insert(g.id) {
                g.gone = true;
            }
            g.pieces.retain(|_, l| seen.insert(l.id));
        }
        self
    }
    /// The document object that holds the whole scene.
    pub fn root(&self) -> NodeId {
        NodeId(self.root)
    }
    /// The key of every unit in the scene, those given up or deleted by hand included.
    pub fn units(&self) -> Vec<String> {
        self.units.iter().filter(|(_, g)| !g.away).map(|(k, _)| k.clone()).collect()
    }
    /// Every unit's key and object, front to back order aside.
    pub fn objects(&self) -> impl Iterator<Item = (&str, NodeId)> {
        self.units.iter().filter(|(_, g)| !g.gone && !g.away && g.id != 0).map(|(k, g)| (k.as_str(), NodeId(g.id)))
    }
}

/// The names of the scenes in a document.
pub fn names(doc: &Document) -> Vec<String> {
    doc.unknown.get(KEY).and_then(Value::as_object).map(|m| m.keys().cloned().collect()).unwrap_or_default()
}

pub fn read(doc: &Document, name: &str) -> Option<Kept> {
    Kept::from_json(doc.unknown.get(KEY)?.get(name)?).map(Kept::untangled)
}

fn write(doc: &mut Document, name: &str, k: &Kept) {
    let all = doc.unknown.entry(KEY.to_string()).or_insert_with(|| Value::Object(Map::new()));
    if !all.is_object() {
        *all = Value::Object(Map::new());
    }
    if let Some(m) = all.as_object_mut() {
        m.insert(name.to_string(), k.to_json());
    }
}

/// Forget a scene, leaving its art as ordinary art.
pub fn forget(doc: &mut Document, name: &str) -> bool {
    let Some(m) = doc.unknown.get_mut(KEY).and_then(Value::as_object_mut) else { return false };
    let had = m.remove(name).is_some();
    if m.is_empty() {
        doc.unknown.remove(KEY);
    }
    had
}

fn print(v: &impl serde::Serialize) -> u64 {
    fnv(FNV_START, serde_json::to_string(v).unwrap_or_default().as_bytes())
}

fn shape_print(n: &Node) -> Option<u64> {
    let NodeKind::Path { path, .. } = &n.kind else { return None };
    Some(print(path))
}

fn look_print(n: &Node) -> u64 {
    fnv(print(&*n.appearance), format!("{:.4}/{:?}/{}", n.opacity, n.blend, n.visible).as_bytes())
}

/// What else there is to an object: a lock, a name, a mask, a note, a link, a part in clipping.
fn rest_print(n: &Node) -> u64 {
    let mut shell = Node::path(NodeId(0), PathData::default(), Default::default());
    shell.name.clone_from(&n.name);
    (shell.locked, shell.isolate, shell.knockout, shell.knockout_shape) = (n.locked, n.isolate, n.knockout, n.knockout_shape);
    shell.bbox_angle = n.bbox_angle;
    shell.extras = n.extras.clone();
    let part = match &n.kind {
        NodeKind::Path { live, clipping, guide, .. } => (live.is_some(), *clipping, *guide),
        _ => (true, true, true),
    };
    fnv(print(&shell), format!("{part:?}").as_bytes())
}

/// The shape and the look with their place taken out, rounded so that a move leaves them the same.
fn form_print(n: &Node) -> u64 {
    fn round(v: &mut Value) {
        match v {
            Value::Number(x) => *v = x.as_f64().map_or(Value::Null, |x| json!((x * 1e4).round() as i64)),
            Value::Array(a) => a.iter_mut().for_each(round),
            Value::Object(m) => m.values_mut().for_each(round),
            _ => {}
        }
    }
    let Some(path) = n.path_data() else { return 0 };
    let home = first_point(path).map_or(Affine::IDENTITY, |p| Affine::translate((-p.x, -p.y)));
    let (mut path, mut look) = (path.clone(), (*n.appearance).clone());
    path.transform(home);
    look.transform_gradients(home);
    let mut v = json!([path, look]);
    round(&mut v);
    fnv(print(&v), format!("{:.4}/{:?}/{}", n.opacity, n.blend, n.visible).as_bytes())
}

fn laid(n: &Node) -> Laid {
    let at = n.path_data().and_then(first_point).unwrap_or_default();
    Laid { id: n.id.0, shape: shape_print(n).unwrap_or(0), look: look_print(n), rest: rest_print(n), form: form_print(n), at: (at.x, at.y) }
}

/// Whether nobody has changed anything about a piece.
fn is_own(n: &Node, l: &Laid) -> bool {
    shape_print(n) == Some(l.shape) && look_print(n) == l.look && rest_print(n) == l.rest
}

/// Whether the engine may take a piece away: it is as it was laid, and where.
fn may_go(doc: &Document, group: NodeId, l: &Laid) -> bool {
    doc.node(NodeId(l.id)).is_some_and(|n| is_own(n, l)) && doc.parent_of(NodeId(l.id)) == Some(group)
}

/// Whether an object is the group the engine made for a unit.
fn is_group_of(n: &Node, key: &str) -> bool {
    n.children().is_some() && n.extras().attrs.as_ref().is_some_and(|a| a.data.iter().any(|(k, v)| k == "art" && v == key))
}

fn is_empty(doc: &Document, id: u64) -> bool {
    doc.node(NodeId(id)).is_some_and(|n| n.children().is_some_and(Vec::is_empty))
}

/// Whether an object or anything it is in is locked.
fn is_locked(doc: &Document, id: u64) -> bool {
    let mut at = Some(NodeId(id));
    for _ in 0..64 {
        let Some(i) = at else { return false };
        if doc.node(i).is_some_and(|n| n.locked) {
            return true;
        }
        at = doc.parent_of(i);
    }
    true
}

fn object(doc: &mut Document, p: &Piece) -> Node {
    let mut n = Node::path(doc.alloc_id(), p.path.clone(), appearance(p));
    n.name = Some(p.name.clone());
    n.opacity = p.opacity as f32;
    n.blend = p.blend;
    n
}

fn first_point(p: &PathData) -> Option<Point> {
    p.subpaths.first()?.anchors.first().map(|a| a.p)
}

/// How far a unit has been dragged since it was laid: the one distance most of its pieces have
/// moved by.
fn dragged(doc: &Document, g: &Group) -> Option<Vec2> {
    let by: Vec<Vec2> = g
        .pieces
        .values()
        .filter_map(|l| Some(first_point(doc.node(NodeId(l.id))?.path_data()?)? - Point::new(l.at.0, l.at.1)))
        .filter(|d| d.hypot() < FAR)
        .collect();
    let same = |d: Vec2| by.iter().filter(|b| (**b - d).hypot() < 0.02).count();
    let best = by.iter().copied().max_by_key(|d| same(*d))?;
    (best.hypot() > 0.02 && same(best) * 10 >= by.len() * 6).then_some(best)
}

/// Someone dragged the whole unit: it stays where they put it, and is still the engine's to redraw
/// there. What they changed besides stays changed.
fn settle_drag(doc: &Document, g: &mut Group, by: Vec2) {
    g.moved = (g.moved.0 + by.x, g.moved.1 + by.y);
    for l in g.pieces.values_mut() {
        let Some(n) = doc.node(NodeId(l.id)) else { continue };
        let Some(at) = n.path_data().and_then(first_point) else { continue };
        if (at - Point::new(l.at.0, l.at.1) - by).hypot() < 0.02 && form_print(n) == l.form {
            (l.shape, l.look, l.at) = (shape_print(n).unwrap_or(l.shape), look_print(n), (at.x, at.y));
        }
    }
}

/// Take note of what was dragged since the last time. Returns how far the picture as a whole has
/// been moved, which is where new things belong.
fn follow(doc: &Document, scene: &Scene, kept: &mut Kept) -> (f64, f64) {
    let mut all = vec![];
    for (key, g) in &mut kept.units {
        if g.away || g.id == 0 || hold(doc, scene, key, g).is_some() {
            continue;
        }
        if let Some(by) = dragged(doc, g) {
            settle_drag(doc, g, by);
        }
        all.push(g.moved);
    }
    let same = |d: (f64, f64)| all.iter().filter(|m| (m.0 - d.0).hypot(m.1 - d.1) < 0.05).count();
    all.iter().copied().max_by_key(|d| same(*d)).filter(|d| same(*d) * 10 >= all.len() * 6).unwrap_or_default()
}

/// Draw `scene` into the document under `name`, or bring what is there in line with it.
///
/// `reframe` solves the camera anew even though nothing about it changed.
pub fn put(doc: &mut Document, name: &str, scene: &Scene, reframe: bool) -> Result<Report, Error> {
    let before = read(doc, name);
    let old_scene = before.as_ref().and_then(|k| Scene::new(&k.scene).ok());
    let keep = before.as_ref().and_then(|k| k.view).filter(|_| !reframe && old_scene.as_ref().is_some_and(|o| same_view(o, scene)));
    let drawn = compile(scene, keep)?;
    let mut kept = before.unwrap_or_else(|| Kept {
        scene: Value::Null,
        view: None,
        root: 0,
        planes: BTreeMap::new(),
        page: None,
        units: BTreeMap::new(),
        order: vec![],
        log: vec![],
    });
    // The whole scene's layer was deleted: it starts afresh.
    if doc.node(NodeId(kept.root)).is_none_or(|n| n.children().is_none()) {
        let id = doc.add_layer(Some(&scene.title));
        kept.root = id.0;
        kept.planes.clear();
        kept.page = None;
        kept.units.clear();
        kept.order.clear();
    }
    let place = follow(doc, scene, &mut kept);
    let mut report = Report { notes: drawn.notes.clone(), ..Report::default() };
    let present: BTreeSet<&str> = drawn.units.iter().map(|u| u.key.as_str()).collect();
    let leaving: Vec<String> = kept.units.keys().filter(|k| !present.contains(k.as_str())).cloned().collect();
    for key in leaving {
        leave(doc, scene, &mut kept, &key, &mut report);
    }
    for u in &drawn.units {
        unit(doc, scene, &mut kept, u, place, &mut report)?;
    }
    order(doc, &mut kept, &drawn);
    crop(doc, scene, &mut kept, &drawn, place);
    // Planes with nothing left in them go, unless someone has put something there.
    let root = NodeId(kept.root);
    let empty: Vec<String> = kept
        .planes
        .iter()
        .filter(|(_, id)| doc.node(NodeId(**id)).is_none() || (is_empty(doc, **id) && doc.parent_of(NodeId(**id)) == Some(root)))
        .map(|(k, _)| k.clone())
        .collect();
    for k in empty {
        if let Some(id) = kept.planes.remove(&k) {
            // Already gone when it was deleted by hand.
            let _ = doc.remove(NodeId(id));
        }
    }
    kept.scene = scene.to_json();
    kept.view = Some(drawn.view);
    write(doc, name, &kept);
    Ok(report)
}

/// Hide what runs over the edge of the picture (a table goes on, a window is cut by the frame) with
/// an ordinary clipping path on the scene's layer. Nothing that needs none gets one.
fn crop(doc: &mut Document, scene: &Scene, kept: &mut Kept, drawn: &Drawn, place: (f64, f64)) {
    let root = NodeId(kept.root);
    if is_locked(doc, kept.root) {
        return;
    }
    let page = Rect::from_origin_size(scene.at, (scene.width, scene.height));
    let mut n =
        Node::path(NodeId(0), vansoncraft_geom::shapes::rectangle(page + Vec2::from(place)), Appearance::basic(Paint::None, Paint::None, 0.0));
    n.name = Some("Page".into());
    if let NodeKind::Path { clipping, .. } = &mut n.kind {
        *clipping = true;
    }
    let want = laid(&n);
    if let Some(l) = kept.page {
        // Another size: the frame follows, unless someone reshaped it or took it away.
        if want.form != l.form
            && let Some(old) = doc.node_mut(NodeId(l.id)).filter(|o| form_print(o) == l.form && rest_print(o) == l.rest)
        {
            old.kind = n.kind;
            kept.page = Some(Laid { id: l.id, ..want });
        }
        return;
    }
    let over = page.inflate(1.0, 1.0);
    let runs_over = drawn.units.iter().flat_map(|u| &u.pieces).any(|p| {
        let b = p.path.to_bezpath().bounding_box();
        b.x0 < over.x0 || b.y0 < over.y0 || b.x1 > over.x1 || b.y1 > over.y1
    });
    // Art someone put straight on the layer isn't to be hidden.
    let only_ours = doc.node(root).and_then(Node::children).is_some_and(|c| c.iter().all(|k| kept.planes.values().any(|p| *p == k.id.0)));
    if !runs_over || !only_ours || doc.node(root).is_none_or(Node::clips) {
        return;
    }
    n.id = doc.alloc_id();
    let id = n.id;
    if doc.insert(Some(root), 0, n).is_ok() {
        if let Some(layer) = doc.node_mut(root) {
            layer.set_clips(true);
        }
        kept.page = Some(Laid { id: id.0, ..want });
    }
}

/// Whether the camera would be the same: a change to a thing leaves the picture's framing alone.
fn same_view(a: &Scene, b: &Scene) -> bool {
    let id = |s: &Scene| crate::things::subject(s).map(|t| t.id.clone());
    a.camera == b.camera && a.width == b.width && a.height == b.height && id(a) == id(b)
}

/// Whether a scene protects a unit: by its key or its thing's id.
fn protected(scene: &Scene, key: &str) -> bool {
    scene.protect.iter().any(|p| key == p || key.strip_prefix(p.as_str()).is_some_and(|r| r.starts_with('.')))
}

/// Why a unit is to be left alone.
fn hold(doc: &Document, scene: &Scene, key: &str, g: &Group) -> Option<&'static str> {
    if g.released {
        return Some("released: it is yours now");
    }
    if g.gone {
        return Some("you deleted it");
    }
    if protected(scene, key) {
        return Some("protected");
    }
    (g.id != 0 && is_locked(doc, g.id)).then_some("locked")
}

/// Take away a unit the scene no longer has, but nothing of it that someone changed or added. What
/// they did is remembered: the unit may come back.
fn leave(doc: &mut Document, scene: &Scene, kept: &mut Kept, key: &str, report: &mut Report) {
    let Some(g) = kept.units.get_mut(key) else { return };
    if g.away || g.gone {
        return;
    }
    if !doc.node(NodeId(g.id)).is_some_and(|n| is_group_of(n, key)) {
        g.gone = true;
        return;
    }
    if let Some(why) = hold(doc, scene, key, g) {
        report.held.insert(key.to_string(), why);
        return;
    }
    for k in g.pieces.keys().cloned().collect::<Vec<_>>() {
        if stray(doc, g, &k) {
            report.kept.push((format!("{key}/{k}"), "no longer in the scene, but you changed it"));
        }
    }
    if is_empty(doc, g.id) {
        // It was there a moment ago.
        let _ = doc.remove(NodeId(g.id));
        g.id = 0;
    }
    g.away = true;
    if g.id == 0 && g.pieces.is_empty() && g.dropped.is_empty() && g.moved == (0.0, 0.0) {
        kept.units.remove(key);
    }
    report.removed.insert(key.to_string());
}

/// A piece the drawing no longer has goes, unless someone changed it: whether it newly stays for
/// that reason.
fn stray(doc: &mut Document, g: &mut Group, key: &str) -> bool {
    let Some(l) = g.pieces.get(key).copied() else { return false };
    if doc.node(NodeId(l.id)).is_none() {
        g.pieces.remove(key);
        g.strays.remove(key);
        g.dropped.insert(key.to_string());
        return false;
    }
    if may_go(doc, NodeId(g.id), &l) {
        // It was there a moment ago.
        let _ = doc.remove(NodeId(l.id));
        g.pieces.remove(key);
        g.strays.remove(key);
        return false;
    }
    g.strays.insert(key.to_string())
}

fn plane_layer(doc: &mut Document, kept: &mut Kept, plane: Plane) -> Result<NodeId, Error> {
    let name = plane.name();
    if let Some(id) = kept.planes.get(name).map(|n| NodeId(*n)).filter(|id| doc.node(*id).is_some_and(|n| n.children().is_some())) {
        return Ok(id);
    }
    let id = doc.alloc_id();
    let mut n = Node::group(id, vec![]);
    n.name = Some(name.to_string());
    // After the planes behind it.
    let root = NodeId(kept.root);
    let at = Plane::ALL
        .iter()
        .take_while(|p| **p != plane)
        .filter_map(|p| kept.planes.get(p.name()))
        .filter_map(|id| doc.position(NodeId(*id)))
        .filter(|(parent, _, _)| *parent == Some(root))
        .map(|(_, i, _)| i + 1)
        .max()
        // The clipping path stays the first.
        .unwrap_or_else(|| usize::from(doc.node(root).is_some_and(Node::clips)));
    doc.insert(Some(root), at, n).map_err(|e| Error::Scene(format!("the scene's layer can't take new art: {e}")))?;
    kept.planes.insert(name.to_string(), id.0);
    Ok(id)
}

fn unit(doc: &mut Document, scene: &Scene, kept: &mut Kept, u: &Unit, place: (f64, f64), report: &mut Report) -> Result<(), Error> {
    let mut g = kept.units.get(&u.key).cloned().unwrap_or_default();
    g.away = false;
    let fresh = g.id == 0;
    if !fresh && !g.gone && !doc.node(NodeId(g.id)).is_some_and(|n| is_group_of(n, &u.key)) {
        g.gone = true;
    }
    if let Some(why) = hold(doc, scene, &u.key, &g).filter(|_| !fresh || g.gone || g.released) {
        report.held.insert(u.key.clone(), why);
        kept.units.insert(u.key.clone(), g);
        return Ok(());
    }
    if fresh {
        if is_locked(doc, kept.planes.get(u.plane.name()).copied().unwrap_or(kept.root)) || is_locked(doc, kept.root) {
            report.held.insert(u.key.clone(), "its layer is locked");
            return Ok(());
        }
        let layer = plane_layer(doc, kept, u.plane)?;
        let id = doc.alloc_id();
        let mut n = Node::group(id, vec![]);
        n.name = Some(u.name.clone());
        n.edit_attrs(|a| a.data = vec![("art".into(), u.key.clone())]);
        let end = doc.node(layer).and_then(|n| n.children().map(Vec::len)).unwrap_or(0);
        doc.insert(Some(layer), end, n).map_err(|e| Error::Scene(format!("the scene's layer can't take new art: {e}")))?;
        g.id = id.0;
        if g.moved == (0.0, 0.0) {
            g.moved = place;
        }
        report.added.insert(u.key.clone());
    }
    let changed = pieces(doc, &mut g, u, report);
    if !fresh {
        if changed {
            report.changed.insert(u.key.clone());
        } else {
            report.untouched += 1;
        }
    }
    kept.units.insert(u.key.clone(), g);
    Ok(())
}

/// Merge a unit's pieces; whether anything in the document changed.
fn pieces(doc: &mut Document, g: &mut Group, u: &Unit, report: &mut Report) -> bool {
    let wanted: BTreeSet<&str> = u.pieces.iter().map(|p| p.key.as_str()).collect();
    let before = g.pieces.len();
    for k in g.pieces.keys().filter(|k| !wanted.contains(k.as_str())).cloned().collect::<Vec<_>>() {
        if stray(doc, g, &k) {
            report.kept.push((format!("{}/{k}", u.key), "no longer in the drawing, but you changed it"));
        }
    }
    let mut changed = g.pieces.len() != before;
    for p in &u.pieces {
        report.pieces += 1;
        g.strays.remove(&p.key);
        if !g.dropped.contains(&p.key) {
            changed |= piece(doc, g, u, p, report);
        }
    }
    let order: Vec<String> = u.pieces.iter().map(|p| p.key.clone()).collect();
    if order != g.order {
        let ids = |v: &[String]| -> Vec<NodeId> { v.iter().filter_map(|k| g.pieces.get(k)).map(|l| NodeId(l.id)).collect() };
        reorder(doc, NodeId(g.id), &ids(&g.order), &ids(&order));
        g.order = order;
    }
    changed
}

/// Merge one piece; whether the document changed.
fn piece(doc: &mut Document, g: &mut Group, u: &Unit, p: &Piece, report: &mut Report) -> bool {
    let new = object(doc, &p.moved(g.moved));
    let want = laid(&new);
    let Some(l) = g.pieces.get(&p.key).copied() else {
        let at = place_for(doc, g, u, &p.key);
        let done = doc.insert(Some(NodeId(g.id)), at, new).is_ok();
        if done {
            g.pieces.insert(p.key.clone(), want);
        }
        return done;
    };
    let Some(n) = doc.node(NodeId(l.id)) else {
        g.pieces.remove(&p.key);
        g.dropped.insert(p.key.clone());
        return false;
    };
    if want.form == l.form && (want.at.0 - l.at.0).hypot(want.at.1 - l.at.1) < 0.02 {
        // The engine has nothing new to say about it. After a drag the numbers differ in the last digit.
        return false;
    }
    let mine = shape_print(n) != Some(l.shape) || n.live_shape().is_some();
    let looks = look_print(n) != l.look;
    let (reshape, relook) = (want.shape != l.shape, want.look != l.look);
    let name = format!("{}/{}", u.key, p.key);
    if n.locked {
        // The record stays too: unlocked, the piece is the engine's again.
        if reshape || relook {
            report.kept.push((name, "you locked it"));
        }
        return false;
    }
    if mine && reshape {
        report.kept.push((name.clone(), "the shape you drew"));
    }
    if looks && relook {
        report.kept.push((name, "the colours and line you chose"));
    }
    // The record is what the engine would have there: while someone's change stands, the object
    // differs from it and goes on being theirs.
    g.pieces.insert(p.key.clone(), Laid { id: l.id, rest: l.rest, ..want });
    let (reshape, relook) = (reshape && !mine, relook && !looks);
    if !(reshape || relook) {
        return false;
    }
    let Some(n) = doc.node_mut(NodeId(l.id)) else { return false };
    if reshape && let (NodeKind::Path { path, rule, .. }, NodeKind::Path { path: to, rule: by, .. }) = (&mut n.kind, new.kind) {
        (*path, *rule) = (to, by);
    }
    if relook {
        (n.appearance, n.opacity, n.blend) = (new.appearance, new.opacity, new.blend);
    }
    true
}

/// Where a new piece goes: just above the piece drawn before it.
fn place_for(doc: &Document, g: &Group, u: &Unit, key: &str) -> usize {
    let before = u.pieces.iter().take_while(|p| p.key != key);
    before
        .filter_map(|p| g.pieces.get(&p.key))
        .filter_map(|l| doc.position(NodeId(l.id)))
        .filter(|(parent, _, _)| *parent == Some(NodeId(g.id)))
        .map(|(_, i, _)| i + 1)
        .last()
        // Someone's clipping path stays the first.
        .unwrap_or_else(|| usize::from(doc.node(NodeId(g.id)).is_some_and(Node::clips)))
}

/// Put the engine's children of `parent` in the order `want`, unless someone has reordered them
/// since they were in the order `was`. Everything else keeps its place in the stack.
fn reorder(doc: &mut Document, parent: NodeId, was: &[NodeId], want: &[NodeId]) {
    let Some(kids) = doc.node(parent).and_then(Node::children) else { return };
    let ours: BTreeSet<NodeId> = want.iter().copied().collect();
    let now: Vec<NodeId> = kids.iter().map(|k| k.id).filter(|i| ours.contains(i)).collect();
    let old: Vec<NodeId> = now.iter().copied().filter(|i| was.contains(i)).collect();
    let expected: Vec<NodeId> = was.iter().copied().filter(|i| now.contains(i)).collect();
    let next: Vec<NodeId> = want.iter().copied().filter(|i| now.contains(i)).collect();
    if old != expected || now == next {
        return;
    }
    let mut by: BTreeMap<NodeId, Arc<Node>> = kids.iter().filter(|k| ours.contains(&k.id)).map(|k| (k.id, k.clone())).collect();
    let mut it = next.into_iter();
    let Some(kids) = doc.node_mut(parent).and_then(Node::children_mut) else { return };
    for k in kids.iter_mut().filter(|k| ours.contains(&k.id)) {
        if let Some(n) = it.next().and_then(|i| by.remove(&i)) {
            *k = n;
        }
    }
}

fn order(doc: &mut Document, kept: &mut Kept, drawn: &Drawn) {
    let order: Vec<String> = drawn.units.iter().map(|u| u.key.clone()).collect();
    if order != kept.order {
        for plane in Plane::ALL {
            let Some(layer) = kept.planes.get(plane.name()).map(|i| NodeId(*i)) else { continue };
            let here: BTreeSet<&str> = drawn.units.iter().filter(|u| u.plane == plane).map(|u| u.key.as_str()).collect();
            let ids = |v: &[String]| -> Vec<NodeId> {
                v.iter().filter(|k| here.contains(k.as_str())).filter_map(|k| kept.units.get(k)).map(|g| NodeId(g.id)).collect()
            };
            reorder(doc, layer, &ids(&kept.order), &ids(&order));
        }
        kept.order = order;
    }
}

/// Note a revision with the scene: what was wrong, what shows it, what was changed and what should
/// follow. The scene as it was before is kept with it, so it can be gone back to.
pub fn record(doc: &mut Document, name: &str, mut entry: Map<String, Value>, before: &Value) {
    let Some(mut k) = read(doc, name) else { return };
    let n = k.log.last().and_then(|l| l.get("n")).and_then(Value::as_u64).unwrap_or(0).saturating_add(1);
    entry.insert("n".into(), n.into());
    entry.insert("before".into(), before.clone());
    k.log.push(entry.into());
    if k.log.len() > MAX_LOG {
        k.log.remove(0);
    }
    write(doc, name, &k);
}

/// Give a unit up: its art stays as ordinary art that the engine no longer changes.
pub fn release(doc: &mut Document, name: &str, units: &[String]) -> usize {
    let Some(mut k) = read(doc, name) else { return 0 };
    let mut n = 0;
    for u in units {
        if let Some(g) = k.units.get_mut(u) {
            g.released = true;
            n += 1;
        }
    }
    write(doc, name, &k);
    n
}

/// Drop what is there of the units, hand changes and deletions included, so the next [`put`] draws
/// them anew.
pub fn discard(doc: &mut Document, name: &str, units: &[String]) -> usize {
    let Some(mut k) = read(doc, name) else { return 0 };
    let mut n = 0;
    for u in units {
        if let Some(g) = k.units.remove(u) {
            let group = NodeId(g.id);
            for l in g.pieces.values() {
                // What was deleted by hand is gone already; what was moved elsewhere stays there.
                if doc.node(NodeId(l.id)).is_some_and(|n| n.path_data().is_some()) && doc.parent_of(NodeId(l.id)) == Some(group) {
                    let _ = doc.remove(NodeId(l.id));
                }
            }
            if doc.node(group).is_some_and(|n| is_group_of(n, u)) && is_empty(doc, g.id) {
                let _ = doc.remove(group);
            }
            n += 1;
        }
    }
    write(doc, name, &k);
    n
}

/// The unit an object belongs to, and whether it still is as the engine drew it.
pub fn theirs(doc: &Document, k: &Kept) -> Vec<(String, &'static str)> {
    let mut out = vec![];
    for (key, g) in &k.units {
        if g.away && g.id == 0 {
            continue;
        }
        if g.released {
            out.push((key.clone(), "released"));
            continue;
        }
        if g.gone || doc.node(NodeId(g.id)).is_none() {
            out.push((key.clone(), "deleted by hand"));
            continue;
        }
        for (p, l) in &g.pieces {
            match doc.node(NodeId(l.id)) {
                None => out.push((format!("{key}/{p}"), "deleted by hand")),
                Some(n) => {
                    if shape_print(n) != Some(l.shape) {
                        out.push((format!("{key}/{p}"), "shape changed by hand"));
                    }
                    if look_print(n) != l.look {
                        out.push((format!("{key}/{p}"), "look changed by hand"));
                    }
                    if rest_print(n) != l.rest {
                        out.push((format!("{key}/{p}"), "locked, masked, named or noted by hand"));
                    }
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::Scene;
    use vansoncraft_geom::Affine;

    fn scene() -> Scene {
        Scene::new(&json!({"size": [400, 480], "seed": 3, "light": "lateAfternoon", "things": [
            "window", "table", {"kind": "vase", "on": "table"}, {"id": "flowers", "kind": "bouquet", "in": "vase", "count": 5}]}))
        .unwrap()
    }
    fn change(s: &Scene, c: Value) -> Scene {
        s.with(c.as_object().unwrap()).unwrap()
    }
    fn drawn() -> (Document, Scene) {
        let mut d = Document::new(400.0, 480.0);
        let s = scene();
        let r = put(&mut d, "scene", &s, false).unwrap();
        assert!(r.pieces > 100 && r.added.contains("flowers.1") && r.kept.is_empty());
        (d, s)
    }
    fn unit_id(d: &Document, key: &str) -> NodeId {
        read(d, "scene").unwrap().objects().find(|(k, _)| *k == key).unwrap().1
    }
    fn piece(d: &Document, unit: &str, key: &str) -> NodeId {
        NodeId(read(d, "scene").unwrap().units[unit].pieces[key].id)
    }

    #[test]
    fn drawing_the_same_scene_again_touches_nothing() {
        let (mut d, s) = drawn();
        let before = serde_json::to_value(&d).unwrap();
        let r = put(&mut d, "scene", &s, false).unwrap();
        assert!(r.changed.is_empty() && r.added.is_empty() && r.removed.is_empty() && r.kept.is_empty(), "{r:?}");
        assert_eq!(serde_json::to_value(&d.layers).unwrap(), before["layers"]);
    }

    #[test]
    fn one_flower_changes_and_its_neighbours_do_not() {
        let (mut d, s) = drawn();
        let r = put(&mut d, "scene", &change(&s, json!({"flowers.1": {"age": 0.9, "weight": 1.8, "bend": 0.6}})), false).unwrap();
        // Its shadow may change with it; nothing else does.
        assert!(r.changed.contains("flowers.1") && r.changed.iter().all(|k| k == "flowers.1" || k == "shadow.table"), "{r:?}");
    }

    #[test]
    fn what_a_person_changed_stays_theirs() {
        let (mut d, s) = drawn();
        let (body, stem, gone) = (piece(&d, "vase", "glaze.shape"), piece(&d, "flowers.1", "stem"), piece(&d, "vase", "rim"));
        d.node_mut(body).unwrap().path_data_mut().unwrap().subpaths[0].anchors[0].p.x += 9.0;
        d.node_mut(stem).unwrap().opacity = 0.5;
        d.remove(gone).unwrap();
        let mine = Node::path(
            d.alloc_id(),
            vansoncraft_geom::shapes::rectangle(vansoncraft_geom::Rect::new(0.0, 0.0, 9.0, 9.0)),
            vansoncraft_doc::appearance::Appearance::default_art(),
        );
        let (mine_id, group) = (mine.id, unit_id(&d, "vase"));
        d.insert(Some(group), 2, mine).unwrap();
        let shape = d.node(body).unwrap().path_data().cloned();

        let r = put(&mut d, "scene", &change(&s, json!({"vase": {"form": "round"}, "palette": "meadow"})), false).unwrap();
        assert!(r.kept.iter().any(|k| k.0 == "vase/glaze.shape") && r.kept.iter().any(|k| k.0 == "flowers.1/stem"), "{:?}", r.kept);
        assert_eq!(d.node(body).unwrap().path_data().cloned(), shape);
        assert_eq!(d.node(stem).unwrap().opacity, 0.5);
        assert!(d.node(gone).is_none() && d.node(mine_id).is_some());
        // The colour of the shape they redrew is still the engine's to change.
        assert_ne!(r.changed.get("vase"), None);
        // And it all still holds the next time.
        put(&mut d, "scene", &s, false).unwrap();
        assert_eq!(d.node(body).unwrap().path_data().cloned(), shape);
    }

    #[test]
    fn a_dragged_unit_is_redrawn_where_it_was_put() {
        let (mut d, s) = drawn();
        let id = unit_id(&d, "flowers.2");
        let kids: Vec<NodeId> = d.node(id).unwrap().children().unwrap().iter().map(|k| k.id).collect();
        for k in &kids {
            d.node_mut(*k).unwrap().path_data_mut().unwrap().transform(Affine::translate((20.0, -5.0)));
        }
        let r = put(&mut d, "scene", &change(&s, json!({"flowers.2.age": 0.8})), false).unwrap();
        assert!(r.kept.is_empty() && r.changed.contains("flowers.2"), "{r:?}");
        let k = read(&d, "scene").unwrap();
        assert!((k.units["flowers.2"].moved.0 - 20.0).abs() < 0.01);
    }

    #[test]
    fn protected_locked_and_released_units_are_left_alone() {
        let (mut d, s) = drawn();
        let id = unit_id(&d, "flowers.3");
        d.node_mut(id).unwrap().locked = true;
        assert_eq!(release(&mut d, "scene", &["flowers.4".into()]), 1);
        let r = put(&mut d, "scene", &change(&s, json!({"palette": "ochre", "protect": ["vase"]})), false).unwrap();
        for k in ["flowers.3", "flowers.4", "vase"] {
            assert!(r.held.contains_key(k), "{k}: {:?}", r.held);
        }
        assert!(r.changed.contains("flowers.1"));
    }

    fn drag(d: &mut Document, id: NodeId, by: (f64, f64)) {
        let kids: Vec<NodeId> = d.node(id).unwrap().children().map(|c| c.iter().map(|k| k.id).collect()).unwrap_or_default();
        for k in kids {
            drag(d, k, by);
        }
        let n = d.node_mut(id).unwrap();
        if n.path_data().is_some() {
            n.transform(Affine::translate(by), false);
        }
    }
    fn left(d: &Document, key: &str) -> f64 {
        d.node(unit_id(d, key)).unwrap().geometric_bounds().unwrap().x0
    }
    fn mine(d: &mut Document) -> NodeId {
        let id = d.alloc_id();
        let square = vansoncraft_geom::shapes::rectangle(vansoncraft_geom::Rect::new(0.0, 0.0, 9.0, 9.0));
        let n = Node::path(id, square, vansoncraft_doc::appearance::Appearance::default_art());
        d.insert(None, 0, n).unwrap()
    }

    #[test]
    fn a_look_chosen_before_a_drag_stays_chosen() {
        let (mut d, s) = drawn();
        let light = piece(&d, "vase", "bounceClay");
        d.node_mut(light).unwrap().opacity = 0.33;
        let vase = unit_id(&d, "vase");
        drag(&mut d, vase, (12.0, 3.0));
        put(&mut d, "scene", &change(&s, json!({"flowers.1.age": 0.9})), false).unwrap();
        put(&mut d, "scene", &change(&s, json!({"light": "morning"})), false).unwrap();
        assert_eq!(d.node(light).unwrap().opacity, 0.33);
        assert!((read(&d, "scene").unwrap().units["vase"].moved.0 - 12.0).abs() < 0.01);
    }

    #[test]
    fn what_was_done_by_hand_is_remembered_while_a_thing_is_away() {
        let (mut d, s) = drawn();
        let (gone, dragged) = (unit_id(&d, "flowers.4"), unit_id(&d, "flowers.5"));
        d.remove(gone).unwrap();
        drag(&mut d, dragged, (30.0, 0.0));
        let was = left(&d, "flowers.5");
        let fewer = change(&s, json!({"flowers.count": 3}));
        let r = put(&mut d, "scene", &fewer, false).unwrap();
        assert!(r.removed.contains("flowers.5"), "{r:?}");
        assert!(!read(&d, "scene").unwrap().units().contains(&"flowers.5".to_string()));
        // Nothing is said twice about what is away.
        assert!(put(&mut d, "scene", &fewer, false).unwrap().removed.is_empty());
        let r = put(&mut d, "scene", &s, false).unwrap();
        assert!(r.held.contains_key("flowers.4") && r.added.contains("flowers.5"), "{r:?}");
        assert!((left(&d, "flowers.5") - was).abs() < 0.1);
    }

    #[test]
    fn a_piece_changed_by_hand_is_found_again_when_its_drawing_returns() {
        let (mut d, s) = drawn();
        let plain = change(&s, json!({"style": "minimal"}));
        let full: BTreeSet<String> = read(&d, "scene").unwrap().units["vase"].pieces.keys().cloned().collect();
        let few: BTreeSet<String> = {
            let mut other = Document::new(400.0, 480.0);
            put(&mut other, "scene", &plain, false).unwrap();
            read(&other, "scene").unwrap().units["vase"].pieces.keys().cloned().collect()
        };
        let mut only = full.difference(&few);
        let (edited, deleted) = (only.next().unwrap(), only.next().unwrap());
        let (e, x) = (piece(&d, "vase", edited), piece(&d, "vase", deleted));
        d.node_mut(e).unwrap().opacity = 0.123;
        d.remove(x).unwrap();
        put(&mut d, "scene", &plain, false).unwrap();
        put(&mut d, "scene", &s, false).unwrap();
        assert_eq!(piece(&d, "vase", edited), e);
        assert_eq!(d.node(e).unwrap().opacity, 0.123);
        assert!(!read(&d, "scene").unwrap().units["vase"].pieces.contains_key(deleted));
    }

    #[test]
    fn a_lock_a_mask_a_name_or_another_layer_makes_a_piece_theirs() {
        let (mut d, s) = drawn();
        let keys: Vec<String> = read(&d, "scene").unwrap().units["flowers.5"].pieces.keys().take(5).cloned().collect();
        let ids: Vec<NodeId> = keys.iter().map(|k| piece(&d, "flowers.5", k)).collect();
        d.node_mut(ids[0]).unwrap().locked = true;
        d.node_mut(ids[1]).unwrap().name = Some("the one I like".into());
        d.node_mut(ids[2]).unwrap().edit_attrs(|a| a.note = "keep".into());
        if let NodeKind::Path { clipping, .. } = &mut d.node_mut(ids[3]).unwrap().kind {
            *clipping = true;
        }
        let mine = d.add_layer(Some("mine"));
        let n = d.remove(ids[4]).unwrap();
        d.insert(Some(mine), 0, (*n).clone()).unwrap();
        // Locked, it doesn't change; the rest of the flower does.
        let look = d.node(ids[0]).unwrap().clone();
        put(&mut d, "scene", &change(&s, json!({"palette": "meadow", "light": "dusk"})), false).unwrap();
        assert_eq!(d.node(ids[0]), Some(&look));
        assert!(matches!(d.node(ids[3]).unwrap().kind, NodeKind::Path { clipping: true, .. }));
        put(&mut d, "scene", &change(&s, json!({"flowers.count": 4})), false).unwrap();
        for i in ids {
            assert!(d.node(i).is_some(), "{i:?}");
        }
    }

    #[test]
    fn a_locked_layer_protects_all_that_is_on_it() {
        let (mut d, s) = drawn();
        let root = read(&d, "scene").unwrap().root();
        d.node_mut(root).unwrap().locked = true;
        let before = d.layers.clone();
        let other = change(&s, json!({"palette": "ochre", "vase.x": 8, "flowers.count": 7}));
        let r = put(&mut d, "scene", &other, false).unwrap();
        assert!(r.changed.is_empty() && r.added.is_empty() && r.held.len() > 7, "{r:?}");
        assert_eq!(d.layers, before);
        // Unlocked, all of it follows, and nothing passes for dragged.
        d.node_mut(root).unwrap().locked = false;
        let r = put(&mut d, "scene", &other, false).unwrap();
        assert!(r.changed.contains("vase") && r.added.contains("flowers.7") && r.kept.is_empty(), "{r:?}");
        assert!(read(&d, "scene").unwrap().units.values().all(|g| g.moved == (0.0, 0.0)));
    }

    #[test]
    fn what_runs_over_the_edge_is_hidden_by_a_path_that_can_be_taken_away() {
        let (mut d, s) = drawn();
        let root = read(&d, "scene").unwrap().root();
        let page = |d: &Document| read(d, "scene").unwrap().page.map(|l| NodeId(l.id));
        let frame = |d: &Document| d.node(page(d).unwrap()).unwrap().geometric_bounds().unwrap();
        assert!(d.node(root).unwrap().clips() && d.node(root).unwrap().children().unwrap()[0].id == page(&d).unwrap());
        assert_eq!(frame(&d), Rect::new(0.0, 0.0, 400.0, 480.0));
        // It follows the picture's size.
        let wide = change(&s, json!({"size": [600, 480]}));
        put(&mut d, "scene", &wide, false).unwrap();
        assert_eq!(frame(&d), Rect::new(0.0, 0.0, 600.0, 480.0));
        assert_eq!(d.node(root).unwrap().children().unwrap()[0].id, page(&d).unwrap());
        // Taken away, it stays away.
        d.remove(page(&d).unwrap()).unwrap();
        d.node_mut(root).unwrap().set_clips(false);
        put(&mut d, "scene", &s, false).unwrap();
        assert!(!d.node(root).unwrap().clips());
        // A mark that keeps inside its page has none.
        let mut d = Document::new(400.0, 480.0);
        let s = Scene::new(&json!({"size": [400, 480], "things": [{"kind": "mark", "idea": "orbit"}]})).unwrap();
        put(&mut d, "scene", &s, false).unwrap();
        assert!(!d.node(read(&d, "scene").unwrap().root()).unwrap().clips() && page(&d).is_none());
    }

    #[test]
    fn new_things_come_where_the_picture_was_moved_to() {
        let (mut d, s) = drawn();
        let was = left(&d, "flowers.1");
        let root = read(&d, "scene").unwrap().root();
        drag(&mut d, root, (1000.0, 0.0));
        let r = put(&mut d, "scene", &s, false).unwrap();
        assert!(r.changed.is_empty() && r.kept.is_empty(), "{r:?}");
        put(&mut d, "scene", &change(&s, json!({"flowers.count": 7})), false).unwrap();
        assert!((left(&d, "flowers.1") - was - 1000.0).abs() < 60.0);
        assert!(left(&d, "flowers.6") > 1000.0);
    }

    #[test]
    fn a_clipping_path_someone_put_in_a_group_stays_its_first() {
        let (mut d, s) = drawn();
        let id = unit_id(&d, "shadow.table");
        let clip = mine(&mut d);
        let n = d.remove(clip).unwrap();
        d.insert(Some(id), 0, (*n).clone()).unwrap();
        d.node_mut(id).unwrap().set_clips(true);
        for light in ["night", "rain", "noon"] {
            put(&mut d, "scene", &change(&s, json!({"light": light})), false).unwrap();
            assert_eq!(d.node(id).unwrap().children().unwrap()[0].id, clip, "{light}");
        }
    }

    /// A file can say anything about which object is whose. Only the engine's own art is acted on.
    #[test]
    fn a_false_record_harms_nothing_else() {
        let (d, s) = drawn();
        let twist = |f: &dyn Fn(&mut Document, &mut Value, NodeId, NodeId)| {
            let mut d = d.clone();
            let art = mine(&mut d);
            let layer = d.add_layer(Some("mine"));
            let inside = mine(&mut d);
            let n = d.remove(inside).unwrap();
            d.insert(Some(layer), 0, (*n).clone()).unwrap();
            let mut rec = d.unknown[KEY]["scene"].clone();
            f(&mut d, &mut rec, art, layer);
            d.unknown[KEY]["scene"] = rec;
            discard(&mut d, "scene", &["vase".into()]);
            for c in [json!({"palette": "ochre"}), json!({"flowers.count": 2, "style": "ink"}), json!({"light": "night"})] {
                // A refusal is fine.
                let _ = put(&mut d, "scene", &change(&s, c), false);
                record(&mut d, "scene", Map::new(), &json!({}));
            }
            for i in [art, layer, inside] {
                assert!(d.node(i).is_some(), "{i:?}");
            }
            let (mut all, mut n) = (BTreeSet::new(), 0);
            d.walk(|x| {
                all.insert(x.id);
                n += 1;
            });
            assert_eq!(all.len(), n, "an object is there twice");
        };
        twist(&|_, r, art, _| r["planes"]["subject"] = art.0.into());
        twist(&|_, r, _, layer| r["planes"]["subject"] = layer.0.into());
        twist(&|_, r, art, _| r["units"]["vase"]["pieces"]["rim"][0] = art.0.into());
        twist(&|_, r, _, layer| r["units"]["vase"]["pieces"]["rim"][0] = layer.0.into());
        twist(&|_, r, _, layer| r["units"]["vase"]["id"] = layer.0.into());
        twist(&|_, r, _, layer| r["units"]["flowers.1"]["id"] = layer.0.into());
        twist(&|_, r, art, _| r["root"] = art.0.into());
        twist(&|_, r, art, _| r["page"][0] = art.0.into());
        twist(&|_, r, _, layer| r["page"][0] = layer.0.into());
        twist(&|_, r, _, layer| {
            r["root"] = layer.0.into();
            r["page"] = Value::Null;
        });
        twist(&|_, r, _, _| {
            let p = r["units"]["flowers.1"]["pieces"].as_object_mut().unwrap();
            let first = p.values().next().cloned().unwrap();
            p.values_mut().for_each(|v| *v = first.clone());
            let o: Vec<Value> = r["units"]["flowers.1"]["order"].as_array().unwrap().iter().rev().cloned().collect();
            r["units"]["flowers.1"]["order"] = o.into();
        });
        twist(&|_, r, _, _| r["log"] = json!([{"n": u64::MAX}]));
        for big in [1e308, 9.9e6, 1e-300] {
            for at in 0..11 {
                twist(&|_, r, _, _| r["view"][at] = big.into());
            }
            twist(&|_, r, _, _| r["view"] = json!(vec![big; 11]));
        }
        twist(&|_, r, _, _| r["units"]["flowers.2"]["moved"] = json!([1e300, 1e300]));
    }

    /// What a person did to a piece, to be found again whatever happens to the scene after.
    #[derive(Default)]
    struct Hand {
        opacity: BTreeMap<NodeId, f32>,
        notes: BTreeMap<NodeId, String>,
        shapes: BTreeMap<NodeId, PathData>,
        gone: BTreeSet<(String, String)>,
    }
    impl Hand {
        fn act(&mut self, d: &mut Document, r: &mut impl FnMut(usize) -> usize) {
            let k = read(d, "scene").unwrap();
            let here: Vec<(&String, &Group)> = k.units.iter().filter(|(_, g)| g.id != 0 && !g.away && !g.gone).collect();
            let (unit, g) = here[r(here.len())];
            let there: Vec<(&String, &Laid)> = g.pieces.iter().filter(|(_, l)| d.node(NodeId(l.id)).is_some()).collect();
            if there.is_empty() {
                return;
            }
            let (key, l) = there[r(there.len())];
            let id = NodeId(l.id);
            match r(6) {
                0 => {
                    let v = 0.2 + r(60) as f32 / 100.0;
                    d.node_mut(id).unwrap().opacity = v;
                    self.opacity.insert(id, v);
                }
                1 => {
                    let note = format!("note {}", r(1000));
                    d.node_mut(id).unwrap().edit_attrs(|a| a.note.clone_from(&note));
                    self.notes.insert(id, note);
                }
                2 => {
                    let n = d.node_mut(id).unwrap();
                    n.path_data_mut().unwrap().subpaths[0].anchors[0].p.y += 5.0 + r(20) as f64;
                    self.shapes.insert(id, n.path_data().unwrap().clone());
                }
                3 => {
                    d.remove(id).unwrap();
                    self.opacity.remove(&id);
                    self.notes.remove(&id);
                    self.shapes.remove(&id);
                    self.gone.insert((unit.clone(), key.clone()));
                }
                _ => {
                    let by = (r(80) as f64 - 40.0, r(80) as f64 / 3.0);
                    drag(d, NodeId(g.id), by);
                    for l in g.pieces.values() {
                        if let Some(p) = self.shapes.get_mut(&NodeId(l.id)) {
                            p.transform(Affine::translate(by));
                        }
                    }
                }
            }
        }
        fn check(&self, d: &Document, said: &str) {
            for (id, v) in &self.opacity {
                assert_eq!(d.node(*id).map(|n| n.opacity), Some(*v), "{said}: opacity of {id:?}");
            }
            for (id, v) in &self.notes {
                assert_eq!(d.node(*id).and_then(|n| n.extras().attrs.as_ref().map(|a| a.note.clone())).as_ref(), Some(v), "{said}: note of {id:?}");
            }
            for (id, p) in &self.shapes {
                let now = d.node(*id).and_then(Node::path_data).unwrap_or_else(|| panic!("{said}: {id:?} is gone"));
                let far = |a: Point, b: Point| (a - b).hypot() > 0.01;
                assert!(
                    now.subpaths[0].anchors.len() == p.subpaths[0].anchors.len()
                        && !now.subpaths[0].anchors.iter().zip(&p.subpaths[0].anchors).any(|(a, b)| far(a.p, b.p)),
                    "{said}: the shape of {id:?}"
                );
            }
            let k = read(d, "scene").unwrap();
            for (unit, key) in &self.gone {
                assert!(!k.units.get(unit).is_some_and(|g| g.pieces.contains_key(key)), "{said}: {unit}/{key} came back");
            }
        }
    }

    #[test]
    fn no_hand_work_is_lost_whatever_happens_to_the_scene() {
        let changes = [
            json!({"palette": "meadow"}),
            json!({"palette": "clay"}),
            json!({"light": "night"}),
            json!({"light": "lateAfternoon"}),
            json!({"style": "minimal"}),
            json!({"style": "narrative"}),
            json!({"flowers.count": 3}),
            json!({"flowers.count": 7}),
            json!({"vase.form": "round"}),
            json!({"flowers.2.age": 0.9}),
            json!({"window": null}),
            json!({"seed": 9}),
        ];
        for seed in 1..=12_u64 {
            let mut state = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15);
            let mut r = |n: usize| {
                state ^= state << 13;
                state ^= state >> 7;
                state ^= state << 17;
                (state % n.max(1) as u64) as usize
            };
            let (mut d, mut s) = drawn();
            let mut hand = Hand::default();
            let mut said = format!("seed {seed}");
            for _ in 0..7 {
                for _ in 0..1 + r(4) {
                    hand.act(&mut d, &mut r);
                }
                let c = &changes[r(changes.len())];
                if let Ok(next) = s.with(c.as_object().unwrap()) {
                    said = format!("{said}, {c}");
                    s = next;
                }
                put(&mut d, "scene", &s, false).unwrap();
                hand.check(&d, &said);
            }
        }
    }

    #[test]
    fn discarding_draws_a_unit_anew() {
        let (mut d, s) = drawn();
        let id = unit_id(&d, "vase");
        d.remove(id).unwrap();
        assert!(put(&mut d, "scene", &s, false).unwrap().held.contains_key("vase"));
        discard(&mut d, "scene", &["vase".into()]);
        let r = put(&mut d, "scene", &s, false).unwrap();
        assert!(r.added.contains("vase"));
    }
}
