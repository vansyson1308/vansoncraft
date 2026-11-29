//! `hint` and `related` in a failed call: a JSON block after the error's own text, which stays as
//! it was.

use serde_json::{Value, json};

use std::sync::{Arc, Mutex};

use super::{call, server};
use crate::backend::Backend;
use crate::{Headless, Server};

/// The headless backend, with every request it gets written down.
struct Recording {
    inner: Headless,
    seen: Arc<Mutex<Vec<(String, Value)>>>,
}

impl Backend for Recording {
    fn call(&mut self, method: &str, params: Value) -> Result<Value, String> {
        self.seen.lock().unwrap().push((method.to_string(), params.clone()));
        self.inner.call(method, params)
    }
    fn has_ui(&self) -> bool {
        self.inner.has_ui()
    }
    fn describe(&self) -> String {
        self.inner.describe()
    }
}

/// The error's own text and its help block.
fn failed(s: &mut Server, tool: &str, args: Value) -> (String, Value) {
    let r = call(s, 1, tool, args);
    assert_eq!(r["isError"], true, "{r}");
    let blocks = r["content"].as_array().unwrap();
    let text = blocks[0]["text"].as_str().unwrap().to_string();
    let help = blocks.iter().skip(1).filter_map(|b| b["text"].as_str()).find_map(|t| serde_json::from_str::<Value>(t).ok()).unwrap_or(Value::Null);
    (text, help)
}

fn related_ids(help: &Value) -> Vec<String> {
    help["related"].as_array().map(|r| r.iter().filter_map(|e| e["id"].as_str().map(str::to_string)).collect()).unwrap_or_default()
}

#[test]
fn an_unknown_command_names_the_nearest_ones() {
    let mut s = server();
    let (text, help) = failed(&mut s, "run_command", json!({"command": "shape.rect", "params": {}}));
    // The error reads as it did.
    assert!(text.starts_with("run_command: unknown command `shape.rect`"), "{text}");
    assert!(help["hint"].as_str().unwrap().contains("find_command"), "{help}");
    let ids = related_ids(&help);
    assert!(ids.iter().any(|id| id == "shape.rectangle"), "{help}");
    assert!(ids.len() <= 3, "{help}");
    // Each related command carries its label, and its Vietnamese one where the app has it.
    let rect = help["related"].as_array().unwrap().iter().find(|e| e["id"] == "shape.rectangle").unwrap();
    assert_eq!(rect["label"], "Rectangle", "{rect}");
    assert!(rect["labelVi"].is_string(), "{rect}");
    // An id made of the words of what it does finds the command that does it.
    let (_, help) = failed(&mut s, "run_command", json!({"command": "object.flipHorizontal"}));
    assert!(related_ids(&help).iter().any(|id| id == "object.reflect"), "{help}");
    // Each id once.
    let mut ids = related_ids(&help);
    let before = ids.len();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), before, "{help}");
}

#[test]
fn a_command_given_as_a_tool_says_how_to_run_it() {
    let mut s = server();
    let (text, help) = failed(&mut s, "shape.rectangle", json!({"x": 0, "y": 0, "width": 10, "height": 10}));
    assert!(text.contains("unknown tool `shape.rectangle`"), "{text}");
    assert!(help["hint"].as_str().unwrap().contains("run_command {command: \"shape.rectangle\""), "{help}");
    assert_eq!(help["related"], json!([{"tool": "run_command"}]));
    // A misspelt tool: the nearest tools.
    let (_, help) = failed(&mut s, "doc_inspekt", json!({}));
    assert_eq!(help["related"][0], json!({"tool": "doc_inspect"}), "{help}");
    let (_, help) = failed(&mut s, "draw_rect", json!({}));
    assert!(help["related"].as_array().unwrap().contains(&json!({"tool": "draw_shape"})), "{help}");
}

#[test]
fn bad_params_point_to_the_command_s_params() {
    let mut s = server();
    let (text, help) = failed(&mut s, "run_command", json!({"command": "shape.rectangle", "params": {"x": 0, "y": 0, "widht": 10, "height": 10}}));
    assert!(text.contains("invalid parameters for `shape.rectangle`"), "{text}");
    assert!(help["hint"].as_str().unwrap().contains("vansoncraft://command/shape.rectangle"), "{help}");
    assert!(help.get("related").is_none(), "{help}");
}

#[test]
fn a_command_that_cannot_run_now_says_where_to_look() {
    // Nothing is selected: Group can't run.
    let mut s = server();
    let (text, help) = failed(&mut s, "run_command", json!({"command": "object.group"}));
    assert!(text.contains("is not available right now"), "{text}");
    let hint = help["hint"].as_str().unwrap();
    assert!(hint.contains("doc_inspect") && hint.contains("enabled_only"), "{help}");
}

#[test]
fn no_document_and_a_stale_id_say_what_to_do() {
    let mut s = Server::new(Box::new(Headless::new()));
    let (text, help) = failed(&mut s, "run_command", json!({"command": "shape.rectangle", "params": {"x": 0, "y": 0, "width": 10, "height": 10}}));
    assert!(text.contains("no document open"), "{text}");
    assert!(help["hint"].as_str().unwrap().contains("file.new"), "{help}");
    let mut s = server();
    let (text, help) = failed(&mut s, "run_command", json!({"command": "select.set", "params": {"ids": [987_654]}}));
    assert!(text.contains("no such object"), "{text}");
    assert!(help["hint"].as_str().unwrap().contains("doc_inspect"), "{help}");
}

#[test]
fn a_keyed_call_gets_its_help_and_no_other_change() {
    let mut s = server();
    let (text, help) = failed(&mut s, "run_command", json!({"command": "shape.rect", "request_id": "help-1"}));
    assert!(text.contains("unknown command `shape.rect`"), "{text}");
    assert!(related_ids(&help).iter().any(|id| id == "shape.rectangle"), "{help}");
    // An error with nothing to add has no block.
    let r = call(&mut s, 1, "run_command", json!({"command": "shape.rectangle", "params": "x"}));
    assert_eq!(r["isError"], true, "{r}");
    assert_eq!(r["content"].as_array().unwrap().iter().filter(|b| !b["text"].as_str().unwrap_or("").starts_with("elapsedMs: ")).count(), 1, "{r}");
    // A call that works has no help.
    let r = call(&mut s, 1, "run_command", json!({"command": "shape.rectangle", "params": {"x": 0, "y": 0, "width": 10, "height": 10}}));
    assert_eq!(r["isError"], false, "{r}");
    assert!(!r["content"].to_string().contains("\\\"hint\\\""), "{r}");
}

#[test]
fn a_drawing_tool_s_unknown_tool_gets_no_tool_help() {
    // `select` is not a drawing tool's id (it is `selection`); the error points to ui.tool.list.
    let mut s = server();
    let r = call(&mut s, 1, "select_tool", json!({"tool": "select"}));
    assert_eq!(r["isError"], true, "{r}");
    let text = r["content"][0]["text"].as_str().unwrap();
    assert!(text.contains("unknown tool `select`"), "{r}");
    assert!(!r["content"].to_string().contains("tools/list lists the tools"), "{r}");
    assert!(!r["content"].to_string().contains("\\\"related\\\""), "{r}");
}

/// A call sent again with its `request_id` whose first request replays and whose next fails again:
/// it says it was replayed as before, and the help comes last, unmarked.
#[test]
fn a_replayed_call_that_fails_keeps_its_replayed_note() {
    let mut s = server();
    let r = call(&mut s, 1, "draw_shape", json!({"shape": "rectangle", "x": 0, "y": 0, "width": 40, "height": 40}));
    let id: Value = serde_json::from_str(&super::text_of(&r)).unwrap();
    let id = id["id"].clone();
    // The fill is set (and replays); the stroke's unknown key fails each time.
    let args = json!({"ids": [id], "fill": "#ff0000", "stroke": {"color": "#000000", "wobble": 1}, "request_id": "replay-help"});
    let first = call(&mut s, 2, "set_paint", args.clone());
    assert_eq!(first["isError"], true, "{first}");
    let again = call(&mut s, 3, "set_paint", args);
    assert_eq!(again["isError"], true, "{again}");
    let blocks: Vec<&str> = again["content"].as_array().unwrap().iter().filter_map(|b| b["text"].as_str()).collect();
    assert!(blocks.iter().any(|t| t.starts_with("replayed: this call ran before")), "{again}");
    let help: Value = serde_json::from_str(blocks.last().unwrap()).unwrap();
    assert!(help["hint"].is_string(), "{again}");
    assert!(help.get("replayed").is_none(), "{again}");
}

/// The help's own request (the catalogue) carries no key of the call's `request_id`, so the
/// session counts only the call's own request under it. (`run_command` pins its own requests
/// inside the tool, and a pin never reaches `engine.commands`.)
#[test]
fn the_help_asks_without_the_call_s_key() {
    let seen = Arc::new(Mutex::new(vec![]));
    let mut s = Server::new(Box::new(Recording { inner: Headless::with_document(), seen: seen.clone() }));
    let r = call(&mut s, 1, "doc_inspect", json!({"mode": "summary"}));
    let uid = serde_json::from_str::<Value>(&super::text_of(&r)).unwrap()["uid"].clone();
    seen.lock().unwrap().clear();
    let (_, help) = failed(&mut s, "run_command", json!({"command": "shape.rect", "request_id": "help-key", "expect_document": uid}));
    assert!(related_ids(&help).iter().any(|id| id == "shape.rectangle"), "{help}");
    let seen = seen.lock().unwrap();
    let catalogue: Vec<&Value> = seen.iter().filter(|(m, _)| m == "engine.commands").map(|(_, p)| p).collect();
    assert!(!catalogue.is_empty(), "{seen:?}");
    for p in catalogue {
        assert!(p.get(vansoncraft_engine::replies::KEY).is_none(), "keyed: {p}");
        assert!(p.get("expectDocument").is_none(), "pinned: {p}");
    }
    drop(seen);
    let r = call(&mut s, 2, "doc_inspect", json!({"mode": "summary"}));
    let recent = serde_json::from_str::<Value>(&super::text_of(&r)).unwrap()["recentRequests"].clone();
    let ours = recent.as_array().unwrap().iter().find(|e| e["requestId"] == "help-key").cloned().unwrap_or(Value::Null);
    // The command's own `engine.execute`, which failed, and nothing the help asked.
    assert_eq!(ours["calls"], 1, "{recent}");
}
