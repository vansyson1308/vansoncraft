//! Agents that lose a reply, restart or reopen a file: `doc_inspect` with no document open
//! (VC-06), `open_file` of a file already open (VC-10) and `request_id` (VC-15).

use serde_json::{Value, json};

use crate::backend::Backend;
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

/// VC-15: a tool call sent again with its `request_id` gets its first reply, marked `replayed`, and
/// changes nothing again; `doc_inspect` lists the ids that ran.
#[test]
fn a_tool_call_sent_again_with_its_request_id_runs_once() {
    let mut h = Headless::with_document();
    let rect = json!({"shape": "rect", "x": 10, "y": 10, "width": 20, "height": 20, "request_id": "draw-1"});
    let first = text(&call_tool(&mut h, "draw_shape", &rect));
    let after = objects(&h);
    let again = text(&call_tool(&mut h, "draw_shape", &rect));
    assert_eq!(again["replayed"], true, "{again}");
    assert_eq!(again["id"], first["id"]);
    assert_eq!(objects(&h), after, "drawn once");
    // An undo whose reply was lost, sent again: one step undone.
    call_tool(&mut h, "draw_shape", &json!({"shape": "ellipse", "x": 50, "y": 10, "width": 20, "height": 20}));
    let steps = h.session.doc().unwrap().history.undo.len();
    text(&call_tool(&mut h, "undo", &json!({"request_id": "undo-7"})));
    let again = text(&call_tool(&mut h, "undo", &json!({"request_id": "undo-7"})));
    assert_eq!(again["replayed"], true);
    assert_eq!(h.session.doc().unwrap().history.undo.len(), steps - 1, "undone once");
    // Another id runs again.
    text(&call_tool(&mut h, "undo", &json!({"request_id": "undo-8"})));
    assert_eq!(h.session.doc().unwrap().history.undo.len(), steps - 2);
    // doc_inspect lists them, newest first.
    let r = text(&call_tool(&mut h, "doc_inspect", &json!({"depth": 0})));
    assert_eq!(r["lastRequestId"], "undo-8", "{r}");
    let ids: Vec<&str> = r["recentRequests"].as_array().unwrap().iter().filter_map(|e| e["requestId"].as_str()).collect();
    assert_eq!(ids, ["undo-8", "undo-7", "draw-1"]);
    // A bad id is refused before anything runs.
    for bad in [json!("a#1"), json!(""), json!(7), json!("x".repeat(129))] {
        let e = error(&call_tool(&mut h, "undo", &json!({"request_id": bad})));
        assert!(e.contains("`request_id` must be"), "{e}");
    }
    assert_eq!(h.session.doc().unwrap().history.undo.len(), steps - 2);
}

/// A stand-in for the desktop app that records each request's params and answers each with a
/// plain result.
struct Recorder {
    seen: Vec<(String, Value)>,
    features: Value,
}

impl Backend for Recorder {
    fn call(&mut self, method: &str, params: Value) -> Result<Value, String> {
        self.seen.push((method.to_string(), params));
        Ok(json!({"undone": "Rectangle"}))
    }
    fn has_ui(&self) -> bool {
        true
    }
    fn describe(&self) -> String {
        "remote".into()
    }
    fn app(&self) -> Option<Value> {
        Some(json!({"name": "VansonCraft", "features": self.features}))
    }
}

fn keys(r: &Recorder) -> Vec<Option<String>> {
    r.seen.iter().map(|(_, p)| p.get("idempotencyKey").and_then(Value::as_str).map(str::to_string)).collect()
}

/// VC-15: the keys come from the `request_id` alone, so a server process started after a broken
/// connection sends a retried call with the keys the first one used, and the app, which keeps
/// them, answers it from the first time.
#[test]
fn a_retry_from_a_new_server_process_sends_the_same_keys() {
    let features = json!(["idempotencyKey", "openReload"]);
    let mut first = Recorder { seen: vec![], features: features.clone() };
    let mut second = Recorder { seen: vec![], features };
    for app in [&mut first, &mut second] {
        call_tool(app, "undo", &json!({"request_id": "undo-1"}));
    }
    assert_eq!(keys(&first), [Some("undo-1#0".to_string())]);
    assert_eq!(keys(&first), keys(&second));
    // A read changes nothing and sends no key; neither does a call without request_id.
    let mut app = Recorder { seen: vec![], features: json!(["idempotencyKey"]) };
    call_tool(&mut app, "doc_inspect", &json!({"request_id": "look-1"}));
    call_tool(&mut app, "undo", &json!({}));
    assert!(keys(&app).iter().all(Option::is_none), "{:?}", app.seen);
    // An app older than the server, without the feature, gets the params as before.
    let mut old = Recorder { seen: vec![], features: json!([]) };
    call_tool(&mut old, "undo", &json!({"request_id": "undo-2"}));
    assert_eq!(keys(&old), [None]);
    let e = error(&call_tool(&mut old, "open_file", &json!({"path": tmp("x.vansoncraft"), "reload": true})));
    assert!(e.contains("older than the server"), "{e}");
}

#[test]
fn every_tool_takes_a_request_id_and_those_that_change_something_say_so() {
    for t in crate::tool_definitions() {
        let name = t["name"].as_str().unwrap();
        assert!(t["inputSchema"]["properties"]["request_id"].is_object(), "{name}");
        let read_only = t["annotations"]["readOnlyHint"] == true;
        assert_eq!(t["description"].as_str().unwrap().contains("Pass `request_id`"), !read_only, "{name}");
    }
}

/// VC-15: a call that failed ran nothing and is not kept, so its retry runs; the same id on
/// another call is refused with nothing run.
#[test]
fn a_failed_call_runs_again_and_a_reused_id_is_refused() {
    let mut h = Headless::with_document();
    // Nothing to undo yet: the call fails and leaves no reply behind.
    assert!(call_tool(&mut h, "undo", &json!({"request_id": "u-1"})).is_error);
    call_tool(&mut h, "draw_shape", &json!({"shape": "rect", "x": 0, "y": 0, "width": 5, "height": 5}));
    let r = text(&call_tool(&mut h, "undo", &json!({"request_id": "u-1"})));
    assert!(r.get("replayed").is_none(), "it ran: {r}");
    assert_eq!(objects(&h), 1, "the rectangle was undone");
    // A counter started again elsewhere: "u-1" on another call.
    let e = error(&call_tool(&mut h, "draw_shape", &json!({"shape": "rect", "x": 0, "y": 0, "width": 5, "height": 5, "request_id": "u-1"})));
    assert!(e.contains("already used for another call") && e.contains("nothing was run"), "{e}");
    assert_eq!(objects(&h), 1);
    // A reused id refuses the rest of its call too, sent nowhere: not the retry it was taken for.
    let before = objects(&h);
    let batch = |shapes: &[&str]| json!({"request_id": "batch-1", "stop_on_error": false, "steps": shapes.iter().map(|k| json!({"id": format!("shape.{k}"), "params": {"x": 0, "y": 0, "width": 5, "height": 5}})).collect::<Vec<_>>()});
    text(&call_tool(&mut h, "command_batch", &batch(&["rectangle"])));
    let r = call_tool(&mut h, "command_batch", &batch(&["ellipse", "polygon"]));
    assert!(r.content[0]["text"].as_str().unwrap().contains("already used for another call"), "{r:?}");
    assert_eq!(objects(&h), before + 1, "only the first batch drew");
    // A step of command_batch takes no request_id of its own.
    let steps = json!({"steps": [{"id": "draw_shape", "params": {"shape": "rect", "x": 0, "y": 0, "width": 5, "height": 5, "request_id": "s"}}]});
    let r = call_tool(&mut h, "command_batch", &steps);
    assert!(r.content[0]["text"].as_str().unwrap().contains("goes on command_batch itself"), "{r:?}");
}

/// An app older than the server answers a file already open with `activated: true` only: the
/// reply still says it was already open.
#[test]
fn an_older_apps_already_open_reply_says_so() {
    struct Old;
    impl Backend for Old {
        fn call(&mut self, _: &str, _: Value) -> Result<Value, String> {
            Ok(json!({"index": 0, "title": "a.vansoncraft", "activated": true}))
        }
        fn has_ui(&self) -> bool {
            true
        }
        fn describe(&self) -> String {
            "remote".into()
        }
        fn app(&self) -> Option<Value> {
            Some(json!({"name": "VansonCraft", "version": "0.25.0"}))
        }
    }
    assert_eq!(text(&call_tool(&mut Old, "open_file", &json!({"path": tmp("a.vansoncraft")})))["alreadyOpen"], true);
}

/// VC-06: after the desktop app restarted, every change is refused until the agent inspects the
/// new launch; a launch with no document open answers that inspect, and the agent goes on.
#[test]
fn a_restarted_app_with_no_document_open_can_be_inspected_and_used() {
    use std::io::{BufRead as _, BufReader, Write as _};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap().to_string();
    std::thread::spawn(move || {
        for (launch, calls) in [("first", 1), ("second", usize::MAX)] {
            let Ok((stream, _)) = listener.accept() else { return };
            let mut out = stream.try_clone().unwrap();
            let mut answered = 0;
            for line in BufReader::new(stream).lines() {
                let Ok(line) = line else { break };
                let msg: Value = serde_json::from_str(&line).unwrap();
                let result = match msg["method"].as_str() {
                    Some("app.identity") => {
                        json!({"name": "VansonCraft", "version": "9.9.9", "pid": 1, "instance": launch, "features": ["openReload"]})
                    }
                    // The new launch has no document open, and says so (VC-06).
                    Some("document.inspect") if launch == "second" => json!({"documentOpen": false, "documents": []}),
                    _ => json!({"launch": launch}),
                };
                if msg["method"] != "app.identity" {
                    answered += 1;
                }
                if writeln!(out, "{}", json!({"id": msg["id"], "ok": true, "result": result})).is_err() || answered >= calls {
                    break;
                }
            }
        }
    });
    let mut r = crate::Remote::connect_verified(&addr).unwrap();
    r.call("document.inspect", json!({})).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(200));
    let e = r.call("app.open", json!({"path": "/x.vansoncraft"})).unwrap_err();
    assert!(e.contains("was restarted"), "{e}");
    let inspect = text(&call_tool(&mut r, "doc_inspect", &json!({})));
    assert_eq!(inspect["documentOpen"], false, "{inspect}");
    assert_eq!(r.call("app.open", json!({"path": "/x.vansoncraft"})).unwrap()["launch"], "second", "the agent goes on");
}
