//! Putting a drawing in a document and changing it later without losing anyone's work.
//!
//! The scene, the solved camera and a record of every piece laid down stay with the document (its
//! foreign data, saved in the native file). For each piece the record holds the object's id and a
//! fingerprint of the shape and of the look it was given. When the scene changes, each piece is
//! merged three ways: what the engine last put there, what is there now, and what it would put
//! there. A shape or a look that someone changed is theirs and stays; an object they deleted stays
//! deleted; objects they drew among the engine's keep their place; a piece whose drawing didn't
//! change isn't touched at all.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use serde_json::{Map, Value, json};
use vansoncraft_doc::{Document, Node, NodeId, NodeKind};
use vansoncraft_geom::{Affine, PathData, Point, Vec2};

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

/// What the engine last put down for one piece.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Laid {
    id: u64,
    shape: u64,
    look: u64,
}

/// One unit as laid down.
#[derive(Clone, Debug, Default, PartialEq)]
struct Group {
    id: u64,
    /// The unit was let go: the engine leaves it alone from now on.
    released: bool,
    /// The group was deleted by hand, and stays deleted.
    gone: bool,
    /// How far someone has dragged the whole unit.
    moved: (f64, f64),
    order: Vec<String>,
    pieces: BTreeMap<String, Laid>,
    /// Pieces deleted by hand.
    dropped: BTreeSet<String>,
}

/// A scene as kept in a document.
#[derive(Clone, Debug)]
pub struct Kept {
    pub scene: Value,
    pub view: Option<View>,
    root: u64,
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
fn unhex(v: &Value) -> Option<u64> {
    u64::from_str_radix(v.as_str()?, 16).ok()
}

impl Group {
    fn to_json(&self) -> Value {
        let pieces: Map<String, Value> = self.pieces.iter().map(|(k, p)| (k.clone(), json!([p.id, hex(p.shape), hex(p.look)]))).collect();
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
        if self.moved != (0.0, 0.0) {
            m.insert("moved".into(), json!([self.moved.0, self.moved.1]));
        }
        if !self.dropped.is_empty() {
            m.insert("dropped".into(), json!(self.dropped));
        }
        m.into()
    }
    fn from_json(v: &Value) -> Option<Self> {
        let words = |k: &str| {
            v.get(k).and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect::<Vec<_>>()).unwrap_or_default()
        };
        let piece = |p: &Value| Some(Laid { id: p.get(0)?.as_u64()?, shape: unhex(p.get(1)?)?, look: unhex(p.get(2)?)? });
        let moved = |i: usize| v.get("moved").and_then(|m| m.get(i)).and_then(Value::as_f64).filter(|n| n.is_finite()).unwrap_or(0.0);
        Some(Self {
            id: v.get("id")?.as_u64()?,
            released: v.get("released").and_then(Value::as_bool).unwrap_or(false),
            gone: v.get("gone").and_then(Value::as_bool).unwrap_or(false),
            moved: (moved(0), moved(1)),
            order: words("order"),
            pieces: v.get("pieces")?.as_object()?.iter().filter_map(|(k, p)| Some((k.clone(), piece(p)?))).collect(),
            dropped: words("dropped").into_iter().collect(),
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
            units: v.get("units")?.as_object()?.iter().filter_map(|(k, g)| Some((k.clone(), Group::from_json(g)?))).collect(),
            order: v
                .get("order")
                .and_then(Value::as_array)
                .map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect())
                .unwrap_or_default(),
            log: v.get("log").and_then(Value::as_array).cloned().unwrap_or_default(),
        })
    }
    /// The document object that holds the whole scene.
    pub fn root(&self) -> NodeId {
        NodeId(self.root)
    }
    /// Every unit's key and object, front to back order aside.
    pub fn objects(&self) -> impl Iterator<Item = (&str, NodeId)> {
        self.units.iter().filter(|(_, g)| !g.gone).map(|(k, g)| (k.as_str(), NodeId(g.id)))
    }
}

/// The names of the scenes in a document.
pub fn names(doc: &Document) -> Vec<String> {
    doc.unknown.get(KEY).and_then(Value::as_object).map(|m| m.keys().cloned().collect()).unwrap_or_default()
}

pub fn read(doc: &Document, name: &str) -> Option<Kept> {
    Kept::from_json(doc.unknown.get(KEY)?.get(name)?)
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

fn shifted(p: &Piece, by: (f64, f64)) -> Piece {
    let mut q = p.clone();
    if by != (0.0, 0.0) {
        let a = Affine::translate(by);
        q.path.transform(a);
        match &mut q.fill {
            crate::paint::Fill::Linear { from, to, .. } => {
                *from = a * *from;
                *to = a * *to;
            }
            crate::paint::Fill::Radial { center, .. } => *center = a * *center,
            _ => {}
        }
    }
    q
}

fn object(doc: &mut Document, p: &Piece) -> Node {
    let mut n = Node::path(doc.alloc_id(), p.path.clone(), appearance(p));
    n.name = Some(p.name.clone());
    n.opacity = p.opacity as f32;
    n.blend = p.blend;
    n
}

/// The engine's own paths of each unit before a change, by piece.
type Paths = BTreeMap<String, PathData>;

fn first_point(p: &PathData) -> Option<Point> {
    p.subpaths.first()?.anchors.first().map(|a| a.p)
}

/// Whether `a` is `b` moved by `by`, to a hair.
fn is_moved(a: &PathData, b: &PathData, by: Vec2) -> bool {
    let near = |p: Point, q: Point| p.distance(q + by) < 0.02;
    a.subpaths.len() == b.subpaths.len()
        && a.subpaths.iter().zip(&b.subpaths).all(|(s, t)| {
            s.closed == t.closed
                && s.anchors.len() == t.anchors.len()
                && s.anchors.iter().zip(&t.anchors).all(|(x, y)| near(x.p, y.p) && near(x.h_in, y.h_in) && near(x.h_out, y.h_out))
        })
}

/// How far a unit has been dragged: the one distance most of its pieces have moved by.
fn dragged(doc: &Document, g: &Group, old: &Paths) -> Option<Vec2> {
    let at = Vec2::new(g.moved.0, g.moved.1);
    let by: Vec<Vec2> =
        g.pieces.iter().filter_map(|(k, l)| Some(first_point(doc.node(NodeId(l.id))?.path_data()?)? - (first_point(old.get(k)?)? + at))).collect();
    let same = |d: Vec2| by.iter().filter(|b| (**b - d).hypot() < 0.02).count();
    let best = by.iter().copied().max_by_key(|d| same(*d))?;
    (best.hypot() > 0.02 && same(best) * 10 >= by.len() * 6).then_some(best)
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
        units: BTreeMap::new(),
        order: vec![],
        log: vec![],
    });
    // The whole scene's layer was deleted: it starts afresh.
    if doc.node(NodeId(kept.root)).is_none() {
        let id = doc.add_layer(Some(&scene.title));
        kept.root = id.0;
        kept.planes.clear();
        kept.units.clear();
        kept.order.clear();
    }
    // Where the engine's pieces stood before, to tell a drag from a redraw.
    let was: BTreeMap<String, Paths> = match (&old_scene, kept.units.is_empty()) {
        (Some(o), false) => paths(&compile(o, kept.view)?),
        _ => BTreeMap::new(),
    };
    let mut report = Report { notes: drawn.notes.clone(), ..Report::default() };
    let present: BTreeSet<&str> = drawn.units.iter().map(|u| u.key.as_str()).collect();
    let leaving: Vec<String> = kept.units.keys().filter(|k| !present.contains(k.as_str())).cloned().collect();
    for key in leaving {
        leave(doc, scene, &mut kept, &key, &mut report);
    }
    for u in &drawn.units {
        unit(doc, scene, &mut kept, u, was.get(&u.key), &mut report)?;
    }
    order(doc, &mut kept, &drawn);
    // Planes with nothing left in them go, unless someone has put something there.
    let empty: Vec<String> = kept
        .planes
        .iter()
        .filter(|(_, id)| doc.node(NodeId(**id)).is_none_or(|n| n.children().is_none_or(Vec::is_empty)))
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

/// Whether the camera would be the same: a change to a thing leaves the picture's framing alone.
fn same_view(a: &Scene, b: &Scene) -> bool {
    let id = |s: &Scene| crate::things::subject(s).map(|t| t.id.clone());
    a.camera == b.camera && a.width == b.width && a.height == b.height && id(a) == id(b)
}

fn paths(d: &Drawn) -> BTreeMap<String, Paths> {
    d.units.iter().map(|u| (u.key.clone(), u.pieces.iter().map(|p| (p.key.clone(), p.path.clone())).collect())).collect()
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
    doc.node(NodeId(g.id)).is_some_and(|n| n.locked).then_some("locked")
}

/// Take away a unit the scene no longer has, but nothing of it that someone changed or added.
fn leave(doc: &mut Document, scene: &Scene, kept: &mut Kept, key: &str, report: &mut Report) {
    let Some(g) = kept.units.get(key).cloned() else { return };
    if g.gone {
        kept.units.remove(key);
        return;
    }
    if let Some(why) = hold(doc, scene, key, &g) {
        report.held.insert(key.to_string(), why);
        return;
    }
    let mut theirs = false;
    for (k, laid) in &g.pieces {
        let Some(n) = doc.node(NodeId(laid.id)) else { continue };
        if shape_print(n) == Some(laid.shape) && look_print(n) == laid.look {
            // It was there a moment ago.
            let _ = doc.remove(NodeId(laid.id));
        } else {
            theirs = true;
            report.kept.push((format!("{key}/{k}"), "no longer in the scene, but you changed it"));
        }
    }
    if !theirs && doc.node(NodeId(g.id)).is_some_and(|n| n.children().is_none_or(Vec::is_empty)) {
        let _ = doc.remove(NodeId(g.id));
    }
    kept.units.remove(key);
    report.removed.insert(key.to_string());
}

fn plane_layer(doc: &mut Document, kept: &mut Kept, plane: Plane) -> Result<NodeId, Error> {
    let name = plane.name();
    if let Some(id) = kept.planes.get(name).map(|n| NodeId(*n)).filter(|id| doc.node(*id).is_some()) {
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
        .unwrap_or(0);
    doc.insert(Some(root), at, n).map_err(|e| Error::Scene(format!("the scene's layer can't take new art: {e}")))?;
    kept.planes.insert(name.to_string(), id.0);
    Ok(id)
}

fn unit(doc: &mut Document, scene: &Scene, kept: &mut Kept, u: &Unit, was: Option<&Paths>, report: &mut Report) -> Result<(), Error> {
    let mut g = kept.units.get(&u.key).cloned().unwrap_or_default();
    let fresh = g.id == 0;
    if !fresh && !g.gone && doc.node(NodeId(g.id)).is_none() {
        g.gone = true;
        kept.units.insert(u.key.clone(), g.clone());
    }
    if !fresh && let Some(why) = hold(doc, scene, &u.key, &g) {
        report.held.insert(u.key.clone(), why);
        return Ok(());
    }
    if fresh {
        let layer = plane_layer(doc, kept, u.plane)?;
        let id = doc.alloc_id();
        let mut n = Node::group(id, vec![]);
        n.name = Some(u.name.clone());
        n.edit_attrs(|a| a.data = vec![("art".into(), u.key.clone())]);
        let end = doc.node(layer).and_then(|n| n.children().map(Vec::len)).unwrap_or(0);
        doc.insert(Some(layer), end, n).map_err(|e| Error::Scene(format!("the scene's layer can't take new art: {e}")))?;
        g.id = id.0;
        report.added.insert(u.key.clone());
    } else if let Some(old) = was
        && let Some(by) = dragged(doc, &g, old)
    {
        settle_drag(doc, &mut g, by, old);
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

/// Someone dragged the whole unit: it stays where they put it, and is still the engine's to redraw
/// there.
fn settle_drag(doc: &Document, g: &mut Group, by: Vec2, old: &Paths) {
    g.moved = (g.moved.0 + by.x, g.moved.1 + by.y);
    let at = Vec2::new(g.moved.0, g.moved.1);
    for (k, laid) in &mut g.pieces {
        let (Some(n), Some(was)) = (doc.node(NodeId(laid.id)), old.get(k)) else { continue };
        // A piece that was moved and nothing else is still the engine's own.
        if n.path_data().is_some_and(|p| is_moved(p, was, at)) {
            laid.shape = shape_print(n).unwrap_or(laid.shape);
            // A gradient moves with its shape.
            if matches!(n.appearance.fill().map(|f| &f.paint), Some(vansoncraft_color::Paint::Gradient(_))) {
                laid.look = look_print(n);
            }
        }
    }
}

/// Merge a unit's pieces; whether anything in the document changed.
fn pieces(doc: &mut Document, g: &mut Group, u: &Unit, report: &mut Report) -> bool {
    let parent = NodeId(g.id);
    let mut changed = false;
    let wanted: BTreeSet<&str> = u.pieces.iter().map(|p| p.key.as_str()).collect();
    for k in g.pieces.keys().filter(|k| !wanted.contains(k.as_str())).cloned().collect::<Vec<_>>() {
        let Some(laid) = g.pieces.remove(&k) else { continue };
        let Some(n) = doc.node(NodeId(laid.id)) else { continue };
        if shape_print(n) == Some(laid.shape) && look_print(n) == laid.look {
            // It was there a moment ago.
            let _ = doc.remove(NodeId(laid.id));
            changed = true;
        } else {
            report.kept.push((format!("{}/{k}", u.key), "no longer in the drawing, but you changed it"));
        }
    }
    g.dropped.retain(|k| wanted.contains(k.as_str()));
    for p in &u.pieces {
        report.pieces += 1;
        if g.dropped.contains(&p.key) {
            continue;
        }
        let new = object(doc, &shifted(p, g.moved));
        let (shape, look) = (shape_print(&new).unwrap_or(0), look_print(&new));
        let Some(laid) = g.pieces.get(&p.key).copied() else {
            let at = place_for(doc, g, u, &p.key);
            let id = new.id.0;
            if doc.insert(Some(parent), at, new).is_ok() {
                g.pieces.insert(p.key.clone(), Laid { id, shape, look });
                changed = true;
            }
            continue;
        };
        let Some(n) = doc.node(NodeId(laid.id)) else {
            g.pieces.remove(&p.key);
            g.dropped.insert(p.key.clone());
            continue;
        };
        let (mine, looks) = (shape_print(n) != Some(laid.shape), look_print(n) != laid.look);
        let (reshape, relook) = (shape != laid.shape, look != laid.look);
        if mine && reshape {
            report.kept.push((format!("{}/{}", u.key, p.key), "the shape you drew"));
        }
        if looks && relook {
            report.kept.push((format!("{}/{}", u.key, p.key), "the colours and line you chose"));
        }
        if ((reshape && !mine) || (relook && !looks))
            && let Some(n) = doc.node_mut(NodeId(laid.id))
        {
            if reshape && !mine {
                n.kind = new.kind;
            }
            if relook && !looks {
                n.appearance = new.appearance;
                n.opacity = new.opacity;
                n.blend = new.blend;
            }
            changed = true;
        }
        // The record is what the engine would have there: while someone's change stands, the
        // object differs from it and goes on being theirs.
        g.pieces.insert(p.key.clone(), Laid { id: laid.id, shape, look });
    }
    let order: Vec<String> = u.pieces.iter().map(|p| p.key.clone()).collect();
    if order != g.order {
        let ids = |v: &[String]| -> Vec<NodeId> { v.iter().filter_map(|k| g.pieces.get(k)).map(|l| NodeId(l.id)).collect() };
        reorder(doc, parent, &ids(&g.order), &ids(&order));
        g.order = order;
    }
    changed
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
        .unwrap_or(0)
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
    let n = k.log.last().and_then(|l| l.get("n")).and_then(Value::as_u64).unwrap_or(0) + 1;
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
            for l in g.pieces.values() {
                // A piece deleted by hand is gone already.
                let _ = doc.remove(NodeId(l.id));
            }
            if doc.node(NodeId(g.id)).is_some_and(|n| n.children().is_none_or(Vec::is_empty)) {
                let _ = doc.remove(NodeId(g.id));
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
