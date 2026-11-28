//! Agents that restart or reopen a file: `doc_inspect` with no document open (VC-06) and
//! `open_file` of a file already open (VC-10).

use serde_json::{Value, json};

use crate::{Headless, ToolResult, call_tool};

fn text(r: &ToolResult) -> Value {
    assert!(!r.is_error, "{r:?}");
    serde_json::from_str(r.content[0]["text"].as_str().unwrap()).unwrap()
}

fn error(r: &ToolResult) -> String {
    assert!(r.is_error, "{r:?}");
    r.content[0]["text"].as_str().unwrap().to_string()
}

fn tmp(name: &str) -> String {
    let dir = std::env::temp_dir().join(format!("vansoncraft-mcp-reliability-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir.join(name).to_string_lossy().to_string()
}

fn objects(h: &Headless) -> usize {
    h.session.doc().unwrap().doc.node_count()
}

/// VC-06: with no document open, `doc_inspect` answers where the tools act and that nothing is
/// open, instead of "not available right now".
#[test]
fn doc_inspect_answers_with_no_document_open() {
    let mut h = Headless::new();
    let r = text(&call_tool(&mut h, "doc_inspect", &json!({})));
    assert_eq!(r["documentOpen"], false, "{r}");
    assert_eq!(r["documents"], json!([]));
    assert_eq!(r["backend"]["kind"], "headless");
    // With documents open, they are listed in tab order with the active one marked.
    call_tool(&mut h, "command_run", &json!({"id": "file.new", "params": {}}));
    call_tool(&mut h, "command_run", &json!({"id": "file.new", "params": {}}));
    let r = text(&call_tool(&mut h, "doc_inspect", &json!({"depth": 0})));
    assert_eq!(r["documentOpen"], true);
    let docs = r["documents"].as_array().unwrap();
    assert_eq!(docs.len(), 2);
    assert_eq!((docs[0]["active"].as_bool(), docs[1]["active"].as_bool()), (Some(false), Some(true)));
    assert_eq!(docs[1]["uid"], r["uid"]);
}

/// VC-10: a file already open is its tab, said so, never a second copy; `reload` reads the disk
/// into it as a new document, and refuses to drop unsaved changes unless told to.
#[test]
fn open_file_of_an_open_file_says_so_and_reload_reads_the_disk() {
    let path = tmp("reopen.vansoncraft");
    let mut h = Headless::with_document();
    call_tool(&mut h, "draw_shape", &json!({"shape": "rect", "x": 10, "y": 10, "width": 20, "height": 20}));
    text(&call_tool(&mut h, "save_file", &json!({"path": path})));
    let saved = objects(&h);
    let uid = h.session.active().unwrap().uid;
    // Changed after the save.
    call_tool(&mut h, "draw_shape", &json!({"shape": "ellipse", "x": 50, "y": 10, "width": 20, "height": 20}));
    let r = text(&call_tool(&mut h, "open_file", &json!({"path": path})));
    assert_eq!((r["alreadyOpen"].as_bool(), r["reloaded"].as_bool(), r["dirty"].as_bool()), (Some(true), Some(false), Some(true)), "{r}");
    assert_eq!(r["uid"], uid);
    assert!(r["hint"].as_str().unwrap().contains("reload: true"));
    assert_eq!(h.session.documents().len(), 1, "no second copy");
    assert_eq!(objects(&h), saved + 1, "the tab as it is");
    // Unsaved changes are never dropped without discardChanges.
    let e = error(&call_tool(&mut h, "open_file", &json!({"path": path, "reload": true})));
    assert!(e.contains("unsaved changes") && e.contains("discardChanges: true"), "{e}");
    assert_eq!((objects(&h), h.session.active().unwrap().uid), (saved + 1, uid), "left as it was");
    let r = text(&call_tool(&mut h, "open_file", &json!({"path": path, "reload": true, "discardChanges": true})));
    assert_eq!((r["reloaded"].as_bool(), r["discardedChanges"].as_bool(), r["dirty"].as_bool()), (Some(true), Some(true), Some(false)), "{r}");
    assert_ne!(r["uid"], uid, "a new document");
    assert_eq!(objects(&h), saved, "what the file holds");
    assert_eq!(h.session.documents().len(), 1);
    // The file changed by another program: reload reads it.
    let mut other = Headless::with_document();
    for x in [0, 30, 60] {
        call_tool(&mut other, "draw_shape", &json!({"shape": "rect", "x": x, "y": 0, "width": 10, "height": 10}));
    }
    text(&call_tool(&mut other, "save_file", &json!({"path": path})));
    let r = text(&call_tool(&mut h, "open_file", &json!({"path": path, "reload": true})));
    assert_eq!((r["reloaded"].as_bool(), r["discardedChanges"].as_bool()), (Some(true), Some(false)));
    assert_eq!(objects(&h), objects(&other));
    // A file not open yet says it wasn't.
    let other_path = tmp("other.vansoncraft");
    text(&call_tool(&mut other, "save_file", &json!({"path": other_path})));
    assert_eq!(text(&call_tool(&mut h, "open_file", &json!({"path": other_path})))["alreadyOpen"], false);
}
