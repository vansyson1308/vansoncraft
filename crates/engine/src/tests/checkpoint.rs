//! Checkpoints, `document.diff` and `document.lint` (batch B of the 0.26.0 plan): copies of the
//! document kept while it is open (never saved, never undo steps), what changed between them, and
//! the mistakes an agent makes without seeing the canvas.

use serde_json::{Value, json};

use crate::*;

fn session() -> Session {
    let mut s = Session::new();
    s.execute("file.new", &json!({"width": 400, "height": 300})).unwrap();
    s
}

fn rect(s: &mut Session, x: f64, y: f64, w: f64, h: f64) -> u64 {
    s.execute("shape.rectangle", &json!({"x": x, "y": y, "width": w, "height": h})).unwrap()["id"].as_u64().unwrap()
}

fn ids(list: &Value) -> Vec<u64> {
    list.as_array().unwrap().iter().map(|e| e["id"].as_u64().unwrap()).collect()
}

#[test]
fn a_checkpoint_is_restored_as_one_undo_step_and_never_saved() {
    let mut s = session();
    let a = rect(&mut s, 10.0, 10.0, 50.0, 40.0);
    let before = s.doc().unwrap().doc.clone();
    let steps = s.doc().unwrap().history.undo.len();
    let r = s.execute("checkpoint.create", &json!({"name": "start"})).unwrap();
    assert_eq!((r["name"].clone(), r["count"].clone()), (json!("start"), json!(1)));
    assert_eq!(s.doc().unwrap().history.undo.len(), steps, "not an undo step");
    // More work: a new object, and the first one moved.
    let b = rect(&mut s, 200.0, 100.0, 30.0, 30.0);
    s.execute("select.set", &json!({"ids": [a]})).unwrap();
    s.execute("object.move", &json!({"dx": 50, "dy": 0})).unwrap();
    let d = s.execute("document.diff", &json!({"from": "start"})).unwrap();
    assert_eq!(ids(&d["added"]), [b], "{d}");
    assert!(ids(&d["removed"]).is_empty(), "{d}");
    assert_eq!(ids(&d["changed"]), [a], "{d}");
    assert_eq!(d["changed"][0]["fields"], json!(["shape"]), "{d}");
    assert_eq!(d["document"], json!([]), "{d}");
    assert_eq!(d["counts"], json!({"added": 1, "removed": 0, "changed": 1}));
    // Back to the checkpoint, in one step that undoes like any other.
    let after = s.doc().unwrap().doc.clone();
    s.execute("checkpoint.restore", &json!({"name": "start"})).unwrap();
    assert_eq!(*s.doc().unwrap().doc.layers, *before.layers, "as it was");
    s.execute("edit.undo", &json!({})).unwrap();
    assert_eq!(*s.doc().unwrap().doc.layers, *after.layers, "undone");
    s.execute("edit.redo", &json!({})).unwrap();
    // A new object after the restore never takes the id of one made since the checkpoint.
    let c = rect(&mut s, 0.0, 0.0, 5.0, 5.0);
    assert!(c > b, "{c} after {b}");
    // The file has no trace of it.
    let saved = s.execute("document.json", &json!({})).unwrap().to_string();
    assert!(!saved.contains("checkpoint") && !saved.contains("\"start\""), "{saved}");
    // Listed, then deleted.
    let l = s.execute("checkpoint.list", &json!({})).unwrap();
    assert_eq!(l["checkpoints"][0]["name"], "start");
    s.execute("checkpoint.delete", &json!({"name": "start"})).unwrap();
    let err = s.execute("checkpoint.restore", &json!({"name": "start"})).unwrap_err().to_string();
    assert!(err.contains("no checkpoint `start`"), "{err}");
}

#[test]
fn checkpoints_are_named_capped_and_go_with_their_document() {
    let mut s = session();
    for _ in 0..crate::cmd::checkpoint::MAX_CHECKPOINTS + 2 {
        s.execute("checkpoint.create", &json!({})).unwrap();
    }
    let l = s.execute("checkpoint.list", &json!({})).unwrap();
    let names: Vec<&str> = l["checkpoints"].as_array().unwrap().iter().map(|c| c["name"].as_str().unwrap()).collect();
    assert_eq!(names.len(), crate::cmd::checkpoint::MAX_CHECKPOINTS, "the oldest go");
    assert_eq!(names.last(), Some(&"checkpoint 18"));
    // The same name again replaces it.
    s.execute("checkpoint.create", &json!({"name": "x"})).unwrap();
    let n = s.execute("checkpoint.create", &json!({"name": "x"})).unwrap()["count"].clone();
    assert_eq!(n, crate::cmd::checkpoint::MAX_CHECKPOINTS);
    for bad in [json!({"name": ""}), json!({"name": "x".repeat(65)}), json!({"name": 3})] {
        assert!(s.execute("checkpoint.create", &bad).is_err(), "{bad}");
    }
    let err = s.execute("checkpoint.restore", &json!({"name": "nope"})).unwrap_err().to_string();
    assert!(err.contains("checkpoint 18") || err.contains(", x"), "names the ones there are: {err}");
    // Another document has its own; closing one forgets its checkpoints.
    s.execute("file.new", &json!({"width": 100, "height": 100})).unwrap();
    assert_eq!(s.execute("checkpoint.list", &json!({})).unwrap()["checkpoints"], json!([]));
    s.execute("checkpoint.create", &json!({"name": "second"})).unwrap();
    let uid = s.doc().unwrap().uid;
    let index = s.active_index().unwrap();
    s.close_document(index);
    assert!(!s.checkpoints.0.contains_key(&uid));
}

#[test]
fn a_diff_between_two_checkpoints_names_what_was_removed() {
    let mut s = session();
    let a = rect(&mut s, 10.0, 10.0, 50.0, 40.0);
    s.execute("checkpoint.create", &json!({"name": "one"})).unwrap();
    s.execute("select.set", &json!({"ids": [a]})).unwrap();
    s.execute("edit.clear", &json!({})).unwrap();
    s.execute("checkpoint.create", &json!({"name": "two"})).unwrap();
    let d = s.execute("document.diff", &json!({"from": "one", "to": "two"})).unwrap();
    assert_eq!(ids(&d["removed"]), [a], "{d}");
    assert_eq!(d["to"], "two");
    assert!(s.execute("document.diff", &json!({})).is_err(), "`from` is needed");
}

fn fields(d: &Value, id: u64) -> Vec<String> {
    d["changed"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| e["id"] == id)
        .flat_map(|e| e["fields"].as_array().unwrap().iter().map(|f| f.as_str().unwrap().to_string()))
        .collect()
}

/// The diff sees what an object summary doesn't (an effect, an anchor moved inside the bounds,
/// the document's own properties), and a move in the stack is reported for the object that moved
/// only.
#[test]
fn a_diff_names_every_change_and_only_the_objects_that_moved() {
    let mut s = session();
    let bottom = rect(&mut s, 10.0, 10.0, 50.0, 40.0);
    let middle = rect(&mut s, 100.0, 10.0, 50.0, 40.0);
    let top = rect(&mut s, 200.0, 10.0, 50.0, 40.0);
    s.execute("checkpoint.create", &json!({"name": "a"})).unwrap();
    s.execute("effect.apply", &json!({"effect": "stylize.dropShadow", "ids": [middle]})).unwrap();
    let d = s.execute("document.diff", &json!({"from": "a"})).unwrap();
    assert_eq!(ids(&d["changed"]), [middle], "{d}");
    assert_eq!(fields(&d, middle), ["appearance"], "{d}");
    // Sending the top one to the back moves it alone.
    s.execute("checkpoint.create", &json!({"name": "b"})).unwrap();
    s.execute("select.set", &json!({"ids": [top]})).unwrap();
    s.execute("object.arrange.sendToBack", &json!({})).unwrap();
    let d = s.execute("document.diff", &json!({"from": "b"})).unwrap();
    assert_eq!(ids(&d["changed"]), [top], "{d}");
    assert_eq!(fields(&d, top), ["place"], "{d}");
    // Deleting the bottom one moves none of the others.
    s.execute("checkpoint.create", &json!({"name": "c"})).unwrap();
    s.execute("select.set", &json!({"ids": [top]})).unwrap();
    s.execute("edit.clear", &json!({})).unwrap();
    let d = s.execute("document.diff", &json!({"from": "c"})).unwrap();
    assert_eq!((ids(&d["removed"]), ids(&d["changed"])), (vec![top], vec![]), "{d}");
    // An anchor moved inside the bounds changes the shape; a new artboard changes the document.
    s.execute("checkpoint.create", &json!({"name": "d"})).unwrap();
    s.execute("path.reverse", &json!({"ids": [bottom]})).unwrap();
    s.execute("artboard.new", &json!({"x": 600, "y": 0, "width": 200, "height": 200})).unwrap();
    let d = s.execute("document.diff", &json!({"from": "d"})).unwrap();
    assert_eq!(fields(&d, bottom), ["shape"], "{d}");
    assert!(d["document"].as_array().unwrap().iter().any(|f| f == "artboards"), "{d}");
}

/// A restore swaps the document in as Undo does: Global Edit doesn't spread the change onto the
/// other members again.
#[test]
fn a_restore_under_global_edit_gives_back_every_member_as_it_was() {
    let mut s = session();
    let a = rect(&mut s, 10.0, 10.0, 50.0, 40.0);
    let b = rect(&mut s, 100.0, 10.0, 50.0, 40.0);
    s.execute("paint.setFill", &json!({"ids": [a], "color": "#ff0000"})).unwrap();
    s.execute("paint.setFill", &json!({"ids": [b], "color": "#0000ff"})).unwrap();
    let before = s.doc().unwrap().doc.clone();
    s.execute("checkpoint.create", &json!({"name": "two colours"})).unwrap();
    s.execute("select.set", &json!({"ids": [a]})).unwrap();
    let ge = s.execute("select.globalEdit", &json!({})).unwrap();
    assert_eq!(ge["count"], 2, "{ge}");
    s.execute("paint.setFill", &json!({"color": "#00ff00"})).unwrap();
    assert_ne!(*s.doc().unwrap().doc.layers, *before.layers);
    s.select(|_, sel| sel.set(vec![vansoncraft_doc::NodeId(a)])).unwrap();
    s.execute("checkpoint.restore", &json!({"name": "two colours"})).unwrap();
    assert_eq!(*s.doc().unwrap().doc.layers, *before.layers, "both as they were");
    assert!(!crate::cmd::find_command("checkpoint.restore").unwrap().journal, "not recorded in an Action");
    // Not journaled, yet it waits for an edit a tool is still computing, as every edit does.
    assert!(crate::waits_for_tool_edit("checkpoint.restore") && crate::waits_for_tool_edit("checkpoint.create"));
    assert!(!crate::waits_for_tool_edit("checkpoint.list"));
}

fn rules(r: &Value) -> Vec<String> {
    r["findings"].as_array().unwrap().iter().map(|f| f["rule"].as_str().unwrap().to_string()).collect()
}

fn ids_of(r: &Value, rule: &str) -> Vec<u64> {
    r["findings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["rule"] == rule)
        .flat_map(|f| f["ids"].as_array().unwrap().iter().map(|i| i.as_u64().unwrap()))
        .collect()
}

/// The lint is Health Check over the document, with a hint for each kind, plus overflowing type
/// and hairline strokes.
#[test]
fn lint_finds_what_prints_nothing_or_nowhere() {
    let mut s = session();
    // Art that is fine: a painted shape, a compound path, a clipping group, a ruler guide and a
    // stroked line.
    let ok = rect(&mut s, 20.0, 20.0, 60.0, 60.0);
    let c1 = rect(&mut s, 100.0, 20.0, 40.0, 40.0);
    let c2 = rect(&mut s, 110.0, 30.0, 10.0, 10.0);
    s.execute("select.set", &json!({"ids": [c1, c2]})).unwrap();
    s.execute("object.compoundPath.make", &json!({})).unwrap();
    let art = rect(&mut s, 200.0, 20.0, 60.0, 60.0);
    let clip = rect(&mut s, 210.0, 30.0, 30.0, 30.0);
    s.execute("select.set", &json!({"ids": [art, clip]})).unwrap();
    s.execute("object.clippingMask.make", &json!({})).unwrap();
    s.execute("guide.add", &json!({"vertical": false, "pos": 150})).unwrap();
    let clean = s.execute("document.lint", &json!({})).unwrap();
    assert_eq!(clean["total"], 0, "{clean}");
    let _ = ok;
    // Painting an object sets the paint of new art too: the objects whose paint changes come last.
    let away = rect(&mut s, 2000.0, 2000.0, 20.0, 20.0);
    let faded = rect(&mut s, 50.0, 150.0, 20.0, 20.0);
    s.execute("object.setProps", &json!({"id": faded, "opacity": 0})).unwrap();
    let first = rect(&mut s, 150.0, 150.0, 20.0, 20.0);
    let twin = rect(&mut s, 150.0, 150.0, 20.0, 20.0);
    let text = s
        .execute(
            "text.create",
            &json!({"x": 200, "y": 200, "size": 24, "area": {"width": 30, "height": 20}, "text": "a long line of type that cannot fit"}),
        )
        .unwrap()["id"]
        .as_u64()
        .unwrap();
    let thin = rect(&mut s, 100.0, 200.0, 20.0, 20.0);
    s.execute("select.set", &json!({"ids": [thin]})).unwrap();
    s.execute("stroke.set", &json!({"weight": 0.1})).unwrap();
    let unpainted = rect(&mut s, 10.0, 200.0, 20.0, 20.0);
    s.execute("paint.setFill", &json!({"ids": [unpainted], "none": true})).unwrap();
    s.execute("paint.setStroke", &json!({"ids": [unpainted], "none": true})).unwrap();
    let r = s.execute("document.lint", &json!({})).unwrap();
    assert_eq!(ids_of(&r, "unpainted"), [unpainted], "{r}");
    assert_eq!(ids_of(&r, "offArtboard"), [away], "{r}");
    assert_eq!(ids_of(&r, "zeroOpacity"), [faded], "{r}");
    assert_eq!(ids_of(&r, "hairline"), [thin], "{r}");
    assert_eq!(ids_of(&r, "overflow"), [text], "{r}");
    let doubled = ids_of(&r, "duplicateObjects");
    assert!(doubled == [twin] || doubled == [first], "one of the two: {r}");
    for f in r["findings"].as_array().unwrap() {
        let hint = f["hint"].as_str().unwrap();
        assert!(!hint.is_empty() && f["count"].as_u64().unwrap() >= 1 && !f["label"].as_str().unwrap().is_empty(), "{f}");
        let rule = f["rule"].as_str().unwrap();
        assert!(matches!(rule, "overflow" | "hairline") || hint.contains(&format!("scope: \"document\", kinds: [\"{rule}\"]")), "{f}");
    }
    assert_eq!(r["counts"]["hairline"], 1, "{r}");
    assert!(!rules(&r).iter().any(|k| k == "noPaint" || k == "duplicate"), "the old rules are gone: {r}");
}

/// A path of one anchor and a group of one object are Health Check's stray points and needless
/// groups.
#[test]
fn lint_finds_stray_points_and_needless_groups() {
    let mut s = session();
    let stray = s.execute("path.create", &json!({"anchors": [{"x": 30, "y": 30}], "closed": false})).unwrap()["id"].as_u64().unwrap();
    let alone = rect(&mut s, 100.0, 100.0, 20.0, 20.0);
    s.execute("select.set", &json!({"ids": [alone]})).unwrap();
    let group = s.execute("object.group", &json!({})).unwrap();
    let r = s.execute("document.lint", &json!({})).unwrap();
    assert_eq!(ids_of(&r, "strayPoints"), [stray], "{r}");
    assert_eq!(ids_of(&r, "needlessGroups").len(), 1, "{group} {r}");
}
