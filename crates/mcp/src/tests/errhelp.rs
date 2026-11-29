//! `hint` and `related` in a failed call: a JSON block after the error's own text, which stays as
//! it was.

use serde_json::{Value, json};

use super::{call, server};
use crate::{Headless, Server};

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
