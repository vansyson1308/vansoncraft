//! `document.reload` (VC-10) and `document.inspect` with no document open (VC-06).

use serde_json::json;

use crate::*;

fn tmp(name: &str) -> String {
    let dir = std::env::temp_dir().join(format!("vansoncraft-engine-reload-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir.join(name).to_string_lossy().to_string()
}

#[test]
fn inspect_answers_with_no_document_open() {
    let mut s = Session::new();
    let r = s.execute("document.inspect", &json!({})).unwrap();
    assert_eq!(r, json!({"documentOpen": false, "documents": []}));
    // Nothing to scope.
    assert!(s.execute("document.inspect", &json!({"ids": [1]})).is_err());
    assert!(s.execute("document.inspect", &json!({"depth": 0})).is_ok());
    s.execute("file.new", &json!({})).unwrap();
    let r = s.execute("document.inspect", &json!({"depth": 0})).unwrap();
    assert_eq!(r["documentOpen"], true);
    assert_eq!(r["documents"][0]["uid"], r["uid"]);
    assert_eq!(r["documents"][0]["active"], true);
}

#[test]
fn reload_reads_the_saved_file_again_as_a_new_document() {
    let path = tmp("doc.vansoncraft");
    let mut s = Session::new();
    s.execute("file.new", &json!({})).unwrap();
    s.execute("shape.rectangle", &json!({"x": 0, "y": 0, "width": 10, "height": 10})).unwrap();
    s.execute("document.save", &json!({"path": path})).unwrap();
    let saved = s.doc().unwrap().doc.node_count();
    let uid = s.doc().unwrap().uid;
    // A clean document reloads (File › Revert only reverts a changed one).
    let r = s.execute("document.reload", &json!({})).unwrap();
    assert_eq!((r["index"].as_u64(), r["discardedChanges"].as_bool()), (Some(0), Some(false)));
    let new_uid = s.doc().unwrap().uid;
    assert_ne!(new_uid, uid);
    assert_eq!(r["uid"].as_u64(), Some(new_uid));
    assert!(s.doc().unwrap().history.undo.is_empty());
    // A command pinned to the old uid no longer reaches it.
    assert!(s.documents().iter().all(|d| d.uid != uid));
    // Unsaved changes are kept unless the call says to drop them.
    s.execute("shape.ellipse", &json!({"x": 0, "y": 0, "width": 10, "height": 10})).unwrap();
    let e = s.execute("document.reload", &json!({})).unwrap_err().to_string();
    assert!(e.contains("unsaved changes") && e.contains("discardChanges: true"), "{e}");
    assert_eq!(s.doc().unwrap().doc.node_count(), saved + 1);
    let r = s.execute("document.reload", &json!({"discardChanges": true})).unwrap();
    assert_eq!(r["discardedChanges"], true);
    assert_eq!(s.doc().unwrap().doc.node_count(), saved);
    // A tab in the back, by index; the current document stays current.
    s.execute("file.new", &json!({})).unwrap();
    let front = s.doc().unwrap().uid;
    s.execute("document.reload", &json!({"index": 0})).unwrap();
    assert_eq!(s.doc().unwrap().uid, front);
    assert!(s.execute("document.reload", &json!({"index": 5})).unwrap_err().to_string().contains("no document in tab 5"));
    // A document never saved has no file to read.
    let e = s.execute("document.reload", &json!({})).unwrap_err().to_string();
    assert!(e.contains("never been saved"), "{e}");
}

#[test]
fn a_file_that_cant_be_read_leaves_the_document_as_it_is() {
    let path = tmp("gone.vansoncraft");
    let mut s = Session::new();
    s.execute("file.new", &json!({})).unwrap();
    s.execute("document.save", &json!({"path": path})).unwrap();
    std::fs::write(&path, b"not a document").unwrap();
    let uid = s.doc().unwrap().uid;
    assert!(s.execute("document.reload", &json!({})).is_err());
    assert_eq!(s.doc().unwrap().uid, uid);
}
