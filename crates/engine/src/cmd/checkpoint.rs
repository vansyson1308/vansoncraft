//! Checkpoints, differences and a lint of the active document, for agents (batch B of the 0.26.0
//! plan): look before and after a series of steps, go back to a point without counting undo steps,
//! and catch the mistakes an agent makes without seeing the canvas.
//!
//! - `checkpoint.create` / `checkpoint.list` / `checkpoint.restore` / `checkpoint.delete`: named
//!   copies of the document, kept while it is open. They live in the session only: never saved
//!   with the file, never in the undo history, gone when the document closes. A copy shares
//!   everything it hasn't changed with the document ([`Arc`]), so one costs little.
//! - `document.diff {from, to?}`: what changed between a checkpoint and another one or the document
//!   as it is now: objects added, removed and changed (any property of their own, or their place in
//!   the stack), and the properties of the document itself that changed.
//! - `document.lint`: Health Check over the whole document (`addon.cleanup.check`: empty, unpainted,
//!   invisible, duplicated and off-artboard art, stray and doubled anchors, needless groups…), each
//!   kind with what to do about it, plus overflowing type and hairline strokes.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use serde_json::{Value, json};
use vansoncraft_doc::{Document, Node, NodeId, NodeKind};

use super::{CommandSpec, bad, cmd, has_doc};
use crate::{EngineError, Result, Session};

/// Checkpoints kept per document: the oldest goes when another is made.
pub(crate) const MAX_CHECKPOINTS: usize = 16;
/// Longest checkpoint name.
const MAX_NAME_CHARS: usize = 64;
/// Most entries one list of `document.diff` or `document.lint` shows (the reply gives the total).
const MAX_ENTRIES: usize = 200;

/// One checkpoint: the document as it was.
#[derive(Clone)]
pub(crate) struct Checkpoint {
    name: String,
    doc: Arc<Document>,
    revision: u64,
}

/// The checkpoints of the open documents, by document uid ([`crate::DocState::uid`]).
#[derive(Clone, Default)]
pub(crate) struct Checkpoints(pub(crate) HashMap<u64, Vec<Checkpoint>>);

impl Checkpoints {
    /// A document closed: its checkpoints go with it.
    pub(crate) fn forget(&mut self, uid: u64) {
        self.0.remove(&uid);
    }
}

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(query "checkpoint.create", "Create Checkpoint", [], None, "{name?: up to 64 characters (default `checkpoint N`); a checkpoint of that name is replaced} → {name, revision, count}: a copy of the active document as it is, kept while it is open (never saved, not an undo step; at most 16, the oldest goes)", has_doc, create),
        cmd!(query "checkpoint.list", "List Checkpoints", [], None, "{} → {checkpoints: [{name, revision, objects}]} of the active document, oldest first", has_doc, list),
        // Not recorded in an Action: the checkpoint it names lives in this session only, and
        // checkpoint.create, a query, isn't recorded either.
        CommandSpec {
            journal: false,
            ..cmd!(
                "checkpoint.restore",
                "Restore Checkpoint",
                [],
                None,
                "{name} → {restored, objects}: the document as it was at the checkpoint, as one undo step that Undo takes back (the checkpoint stays). Objects made since keep their ids out of reuse; the selection is cleared",
                has_doc,
                restore
            )
        },
        cmd!(query "checkpoint.delete", "Delete Checkpoint", [], None, "{name} → {deleted, count}", has_doc, delete),
        cmd!(query "document.diff", "Document Difference", [], None, "{from: checkpoint name, to?: checkpoint name (default: the document now)} → {from, to, added: [{id, kind, name}], removed: [{id, kind, name}], changed: [{id, kind, name, fields}], document: [field], counts: {added, removed, changed}}: fields are the object's own properties that differ (shape: its path, type, image or other content; appearance: its fills, strokes and effects; opacity, name, visible, locked…; a container's members are reported themselves), plus place when it moved to another parent or out of its order among the siblings that stayed; document names the document's own properties that differ (artboards, swatches, symbols…); each list at most 200 entries", has_doc, diff),
        cmd!(query "document.lint", "Check Document", [], None, "{} → {findings: [{rule, label, count, ids (at most 200), artboards?, hint}], counts: {rule: n}, total}: what addon.cleanup.check finds in the whole document (rule is its kind: emptyText, strayPoints, unpainted, zeroOpacity, duplicateObjects, offArtboard, duplicateAnchors, tinyHandles, collinearAnchors, nearPoints, nearlyClosed, filledOpenPaths, needlessClipGroups, needlessCompounds, needlessGroups, emptyArtboards), plus area or path type that overflows (overflow) and visible strokes under 0.25 pt (hairline); hidden and locked objects, guides, clipping paths and compound members are left out; hint says what to do (addon.cleanup.fix fixes a kind)", has_doc, lint),
    ]
}

fn name_param(p: &Value, cmd: &str, required: bool) -> Result<Option<String>> {
    match p.get("name") {
        None | Some(Value::Null) if !required => Ok(None),
        Some(Value::String(n)) if !n.trim().is_empty() && n.chars().count() <= MAX_NAME_CHARS => Ok(Some(n.clone())),
        _ => Err(bad(cmd, format!("`name` must be a name of 1 to {MAX_NAME_CHARS} characters"))),
    }
}

fn create(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "checkpoint.create";
    let name = name_param(p, C, false)?;
    let st = s.doc()?;
    let (uid, doc, revision) = (st.uid, st.doc.clone(), st.revision);
    // The checkpoints of documents no longer open (a reload gives the document a new uid) go.
    let open: Vec<u64> = s.docs.iter().map(|d| d.uid).collect();
    s.checkpoints.0.retain(|u, _| open.contains(u));
    let list = s.checkpoints.0.entry(uid).or_default();
    let name = name
        .unwrap_or_else(|| (list.len() + 1..).map(|i| format!("checkpoint {i}")).find(|n| !list.iter().any(|c| &c.name == n)).unwrap_or_default());
    list.retain(|c| c.name != name);
    list.push(Checkpoint { name: name.clone(), doc, revision });
    if list.len() > MAX_CHECKPOINTS {
        let extra = list.len() - MAX_CHECKPOINTS;
        list.drain(..extra);
    }
    Ok(json!({"name": name, "revision": revision, "count": list.len()}))
}

fn list(s: &mut Session, _: &Value) -> Result<Value> {
    let uid = s.doc()?.uid;
    let all: Vec<Value> = s
        .checkpoints
        .0
        .get(&uid)
        .into_iter()
        .flatten()
        .map(|c| json!({"name": c.name, "revision": c.revision, "objects": c.doc.node_count()}))
        .collect();
    Ok(json!({"checkpoints": all}))
}

/// The checkpoint `name` of the active document.
fn find(s: &Session, name: &str, cmd: &str) -> Result<Checkpoint> {
    let uid = s.doc()?.uid;
    let list = s.checkpoints.0.get(&uid);
    list.and_then(|l| l.iter().find(|c| c.name == name)).cloned().ok_or_else(|| {
        let names: Vec<&str> = list.into_iter().flatten().map(|c| c.name.as_str()).collect();
        bad(
            cmd,
            if names.is_empty() {
                format!("no checkpoint `{name}`: this document has none")
            } else {
                format!("no checkpoint `{name}` (this document has {})", names.join(", "))
            },
        )
    })
}

/// Like Undo, the restore swaps the whole document in, as one step: no edit pass runs on the
/// restored document (Global Edit would spread the last change onto the members again), and what
/// follows the history afterwards follows it here too (editing modes, isolation, new art).
fn restore(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "checkpoint.restore";
    let name = name_param(p, C, true)?.unwrap_or_default();
    let cp = find(s, &name, C)?;
    if s.script_running() {
        return Err(EngineError::Busy);
    }
    // Typing or a drag in progress is kept as a step of its own first, as Undo keeps it.
    super::settle_interaction(s)?;
    let menu = s.menu.clone();
    let st = s.doc_mut()?;
    let editing = st.doc.mask_edit.map(|m| m.layer);
    let editing_symbol = st.doc.symbol_edit.clone();
    // The objects made since the checkpoint keep their ids out of reuse, whether or not the
    // session keeps ids unique after an undo.
    let next = st.doc.peek_next_id();
    st.id_floor = st.id_floor.max(next);
    let mut doc = cp.doc.clone();
    if doc.peek_next_id() < next {
        Arc::make_mut(&mut doc).raise_next_id(next);
    }
    let objects = doc.node_count();
    let before = std::mem::replace(&mut st.doc, doc);
    let before_selection = Arc::new(std::mem::take(&mut st.selection));
    st.push_undo("Restore Checkpoint".into(), before, before_selection);
    st.revision += 1;
    st.selection.prune(&st.doc);
    crate::deselect_hidden(&menu, &st.doc, &mut st.selection);
    st.sync_new_art();
    super::maskedit::follow_history(st, editing);
    super::symboledit::follow_history(st, editing_symbol.as_ref());
    super::leave_isolation_if_gone(st);
    super::globaledit::follow_history(st);
    st.drop_stale_variables_highlight();
    Ok(json!({"restored": name, "objects": objects}))
}

fn delete(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "checkpoint.delete";
    let name = name_param(p, C, true)?.unwrap_or_default();
    find(s, &name, C)?;
    let uid = s.doc()?.uid;
    let list = s.checkpoints.0.entry(uid).or_default();
    list.retain(|c| c.name != name);
    Ok(json!({"deleted": name, "count": list.len()}))
}

/// Each object of a document by id, with its parent (none for a layer).
type Index<'a> = HashMap<NodeId, (&'a Arc<Node>, Option<NodeId>)>;

fn index(d: &Document) -> Index<'_> {
    fn visit<'a>(n: &'a Arc<Node>, parent: Option<NodeId>, out: &mut Index<'a>) {
        out.insert(n.id, (n, parent));
        for c in n.children().into_iter().flatten() {
            visit(c, Some(n.id), out);
        }
    }
    let mut out = HashMap::new();
    for l in &d.layers {
        visit(l, None, &mut out);
    }
    out
}

/// The ids of the children of `parent` (of the document, the layers, for none), bottom first.
fn children_of(d: &Document, ix: &Index, parent: Option<NodeId>) -> Vec<NodeId> {
    match parent {
        None => d.layers.iter().map(|l| l.id).collect(),
        Some(p) => ix.get(&p).and_then(|(n, _)| n.children()).into_iter().flatten().map(|c| c.id).collect(),
    }
}

/// For each place in `seq`, whether it is in one longest increasing run (not necessarily
/// contiguous): the members that kept their order.
fn longest_increasing(seq: &[usize]) -> Vec<bool> {
    // `tails[k]`: the place of the smallest last value of an increasing run of length k + 1.
    let mut tails: Vec<usize> = vec![];
    let mut before: Vec<Option<usize>> = vec![None; seq.len()];
    for (i, v) in seq.iter().enumerate() {
        let k = tails.partition_point(|t| seq.get(*t).is_some_and(|w| w < v));
        if let Some(b) = before.get_mut(i) {
            *b = k.checked_sub(1).and_then(|k| tails.get(k).copied());
        }
        match tails.get_mut(k) {
            Some(t) => *t = i,
            None => tails.push(i),
        }
    }
    let mut keep = vec![false; seq.len()];
    let mut at = tails.last().copied();
    while let Some(i) = at {
        if let Some(k) = keep.get_mut(i) {
            *k = true;
        }
        at = before.get(i).copied().flatten();
    }
    keep
}

/// The objects that moved: into another parent, or out of their order among the siblings that
/// stayed. The fewest that explain the new order count, so adding or deleting one object, or
/// sending one to the back, moves no other.
fn moved(da: &Document, ia: &Index, db: &Document, ib: &Index) -> HashSet<NodeId> {
    let mut out = HashSet::new();
    let mut parents = vec![None];
    for (id, (na, pa)) in ia {
        let Some((nb, pb)) = ib.get(id) else { continue };
        if pa != pb {
            out.insert(*id);
        }
        // A container that is the same object in both has its children in the same order.
        if na.children().is_some() && !Arc::ptr_eq(na, nb) {
            parents.push(Some(*id));
        }
    }
    for p in parents {
        let order: HashMap<NodeId, usize> = children_of(db, ib, p).into_iter().enumerate().map(|(i, id)| (id, i)).collect();
        let stayed: Vec<(NodeId, usize)> = children_of(da, ia, p).into_iter().filter_map(|id| order.get(&id).map(|i| (id, *i))).collect();
        let seq: Vec<usize> = stayed.iter().map(|(_, i)| *i).collect();
        for ((id, _), kept) in stayed.iter().zip(longest_increasing(&seq)) {
            if !kept {
                out.insert(*id);
            }
        }
    }
    out
}

/// A property name as an agent reads it: camel case, and `shape` for what the object is (its
/// path, type, image or other content).
fn field_name(key: &str) -> String {
    if key == "kind" {
        return "shape".into();
    }
    let mut out = String::new();
    let mut upper = false;
    for c in key.chars() {
        if c == '_' {
            upper = true;
        } else if upper {
            out.extend(c.to_uppercase());
            upper = false;
        } else {
            out.push(c);
        }
    }
    out
}

/// The keys whose values differ between `x` and `y`, `skip` left out.
fn changed_keys(x: &serde_json::Map<String, Value>, y: &serde_json::Map<String, Value>, skip: &[&str]) -> Vec<String> {
    let mut keys: Vec<String> =
        x.keys().chain(y.keys()).filter(|k| !skip.contains(&k.as_str()) && x.get(*k) != y.get(*k)).map(|k| field_name(k)).collect();
    keys.sort_unstable();
    keys.dedup();
    keys
}

/// The properties of an object that differ between `a` and `b`, its children left out (they are
/// reported themselves).
fn own_fields(a: &Node, b: &Node) -> Vec<String> {
    let own = |n: &Node| {
        let mut n = n.clone();
        if let Some(c) = n.children_mut() {
            c.clear();
        }
        n
    };
    let (a, b) = (own(a), own(b));
    if a == b {
        return vec![];
    }
    match (serde_json::to_value(&a), serde_json::to_value(&b)) {
        // What differs only in what isn't saved (type's layout caches) is no change.
        (Ok(Value::Object(x)), Ok(Value::Object(y))) => changed_keys(&x, &y, &["id"]),
        _ => vec!["object".into()],
    }
}

/// What differs in the document itself (artboards, swatches, symbols, styles, settings…), its
/// layers and the id counter left out.
fn document_fields(a: &Document, b: &Document) -> Vec<String> {
    let bare = |d: &Document| {
        let mut d = d.clone();
        d.layers.clear();
        serde_json::to_value(&d)
    };
    match (bare(a), bare(b)) {
        // The view and the Layers panel's open rows, written at a save, aren't changes to the art.
        (Ok(Value::Object(x)), Ok(Value::Object(y))) => changed_keys(&x, &y, &["layers", "next_id", "last_view", "layers_open"]),
        _ => vec![],
    }
}

fn entry(n: &Node) -> Value {
    json!({"id": n.id.0, "kind": n.kind_label(), "name": n.display_name()})
}

fn diff(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "document.diff";
    let from_name = p.get("from").and_then(Value::as_str).ok_or_else(|| bad(C, "`from` must name a checkpoint (checkpoint.list)"))?.to_string();
    let from = find(s, &from_name, C)?;
    let (to_doc, to_label) = match p.get("to") {
        None | Some(Value::Null) => (s.doc()?.doc.clone(), json!(null)),
        Some(Value::String(n)) => (find(s, n, C)?.doc, json!(n)),
        Some(_) => return Err(bad(C, "`to` must name a checkpoint, or be left out for the document now")),
    };
    let (da, db) = (&*from.doc, &*to_doc);
    let (ia, ib) = (index(da), index(db));
    let moved = moved(da, &ia, db, &ib);
    let sorted = |ix: &Index| {
        let mut ids: Vec<NodeId> = ix.keys().copied().collect();
        ids.sort_unstable();
        ids
    };
    let mut added = Vec::new();
    let mut removed = Vec::new();
    let mut changed = Vec::new();
    for id in sorted(&ib) {
        if let (false, Some((n, _))) = (ia.contains_key(&id), ib.get(&id)) {
            added.push(entry(n));
        }
    }
    for id in sorted(&ia) {
        let Some((na, _)) = ia.get(&id) else { continue };
        let Some((nb, _)) = ib.get(&id) else {
            removed.push(entry(na));
            continue;
        };
        let mut fields = if Arc::ptr_eq(na, nb) { vec![] } else { own_fields(na, nb) };
        if moved.contains(&id) {
            fields.push("place".into());
        }
        if !fields.is_empty() {
            let mut e = entry(nb);
            e["fields"] = json!(fields);
            changed.push(e);
        }
    }
    let document = if std::ptr::eq(da, db) { vec![] } else { document_fields(da, db) };
    let counts = json!({"added": added.len(), "removed": removed.len(), "changed": changed.len()});
    for l in [&mut added, &mut removed, &mut changed] {
        l.truncate(MAX_ENTRIES);
    }
    Ok(json!({"from": from_name, "to": to_label, "added": added, "removed": removed, "changed": changed, "document": document, "counts": counts}))
}

/// What `addon.cleanup.fix` does about each kind of issue Health Check finds, for the hint.
const FIXES: &[(&str, &str)] = &[
    ("emptyText", "deletes them"),
    ("strayPoints", "deletes them"),
    ("unpainted", "deletes them; give them a fill or a stroke instead if they should show"),
    ("zeroOpacity", "deletes them; raise their opacity instead if they should show"),
    ("duplicateObjects", "deletes the copies"),
    ("offArtboard", "deletes them; move them onto an artboard instead to export them"),
    ("duplicateAnchors", "merges them"),
    ("tinyHandles", "retracts them"),
    ("collinearAnchors", "removes those anchors"),
    ("nearPoints", "snaps the anchors together"),
    ("nearlyClosed", "closes the paths"),
    ("filledOpenPaths", "closes the paths"),
    ("needlessClipGroups", "puts their contents in their place"),
    ("needlessCompounds", "puts their contents in their place"),
    ("needlessGroups", "puts their members in their place"),
    ("emptyArtboards", "deletes them"),
];

fn health_hint(kind: &str) -> String {
    let fix = FIXES.iter().find(|(k, _)| *k == kind).map_or("fixes them", |(_, f)| f);
    let fix = format!("addon.cleanup.fix {{scope: \"document\", kinds: [\"{kind}\"]}} {fix}");
    if kind == "emptyArtboards" { fix } else { format!("{fix} (addon.cleanup.show {{scope: \"document\", kind: \"{kind}\"}} selects them first)") }
}

/// Strokes thinner than this print as hairlines, or not at all.
const HAIRLINE: f64 = 0.25;
/// Most objects the lint's own rules look at.
const MAX_LINTED: usize = 250_000;

/// Area and path type that overflows, and objects with a visible stroke under [`HAIRLINE`], among
/// the visible, unlocked objects that can be edited. As Health Check, guides, clipping paths and
/// the members of compound paths (which the compound paints) are left out.
fn overflow_and_hairlines(d: &Document) -> (Vec<NodeId>, Vec<NodeId>) {
    struct Walk<'a> {
        editable: Box<dyn Fn(NodeId) -> bool + 'a>,
        seen: usize,
        overflow: Vec<NodeId>,
        hairline: Vec<NodeId>,
    }
    fn visit(n: &Node, in_compound: bool, w: &mut Walk) {
        if !n.visible || n.locked || n.is_ruler_guide() || w.seen >= MAX_LINTED {
            return;
        }
        w.seen += 1;
        let compound = matches!(n.kind, NodeKind::Compound { .. });
        for c in n.children().into_iter().flatten() {
            visit(c, compound, w);
        }
        if in_compound || n.is_guide() || matches!(n.kind, NodeKind::Path { clipping: true, .. }) || !(w.editable)(n.id) {
            return;
        }
        if let NodeKind::Text(t) = &n.kind
            && !matches!(t.kind, vansoncraft_doc::TextKind::Point)
            && vansoncraft_text::layout(vansoncraft_text::FontDb::global(), t).overflow
        {
            w.overflow.push(n.id);
        }
        let thin = n.appearance.items.iter().any(|i| {
            matches!(i, vansoncraft_doc::AppearanceItem::Stroke(st) if st.visible && !st.paint.is_none() && st.width > 0.0 && st.width < HAIRLINE)
        });
        if thin {
            w.hairline.push(n.id);
        }
    }
    let mut w = Walk { editable: Box::new(d.editable()), seen: 0, overflow: vec![], hairline: vec![] };
    for l in &d.layers {
        visit(l, false, &mut w);
    }
    (w.overflow, w.hairline)
}

fn lint_finding(rule: &str, label: &str, count: usize, ids: &[Value], hint: &str) -> Value {
    json!({"rule": rule, "label": label, "count": count, "ids": ids.iter().take(MAX_ENTRIES).collect::<Vec<_>>(), "hint": hint})
}

/// `document.lint`: Health Check over the whole document (`addon.cleanup.check`), each kind with
/// what to do about it, and two rules of its own: type that overflows and hairline strokes.
fn lint(s: &mut Session, _: &Value) -> Result<Value> {
    let health = s.execute("addon.cleanup.check", &json!({"scope": "document"}))?;
    let mut findings = Vec::new();
    for f in health.get("findings").and_then(Value::as_array).into_iter().flatten() {
        let kind = f.get("kind").and_then(Value::as_str).unwrap_or_default();
        let label = f.get("label").and_then(Value::as_str).unwrap_or(kind);
        let count = f.get("count").and_then(Value::as_u64).and_then(|c| usize::try_from(c).ok()).unwrap_or(0);
        let ids = f.get("ids").and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default();
        let mut v = lint_finding(kind, label, count, ids, &health_hint(kind));
        if let Some(boards) = f.get("artboards").filter(|b| b.as_array().is_some_and(|b| !b.is_empty())) {
            v["artboards"] = boards.clone();
        }
        findings.push(v);
    }
    let (overflow, hairline) = overflow_and_hairlines(&s.doc()?.doc);
    let as_ids = |l: &[NodeId]| l.iter().map(|id| json!(id.0)).collect::<Vec<_>>();
    if !overflow.is_empty() {
        let hint = "enlarge the frame or the path, shorten the text, or let the frame fit it (add_text with fit)";
        findings.push(lint_finding("overflow", "Overflowing Type", overflow.len(), &as_ids(&overflow), hint));
    }
    if !hairline.is_empty() {
        let hint = "stroke.set {ids, weight} of 0.25 pt or more, or paint.setStroke {ids, none: true}";
        findings.push(lint_finding("hairline", "Hairline Strokes", hairline.len(), &as_ids(&hairline), hint));
    }
    let mut counts = serde_json::Map::new();
    let mut total = 0;
    for f in &findings {
        let n = f.get("count").and_then(Value::as_u64).unwrap_or(0);
        total += n;
        if let Some(rule) = f.get("rule").and_then(Value::as_str) {
            counts.insert(rule.into(), json!(n));
        }
    }
    Ok(json!({"findings": findings, "counts": counts, "total": total}))
}
