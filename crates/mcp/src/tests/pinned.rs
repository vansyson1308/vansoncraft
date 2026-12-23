//! `expect_document` on every tool that changes a document or writes it (VC-12): sent to a
//! document that isn't active, the call is refused with nothing changed or written; to the active
//! one it runs.

use serde_json::{Value, json};

use super::{call, server, text_of};
use crate::Backend;
use crate::tools::tool_definitions;

/// The pinned tools that act through the desktop window.
const UI_TOOLS: [&str; 4] = ["answer_dialog", "pointer_gesture", "press_key", "type_text"];

/// Arguments that reach the backend for each tool (a call a document change follows).
fn args(name: &str, dir: &std::path::Path) -> Value {
    match name {
        "add_text" => json!({"text": "Hi", "x": 10, "y": 10}),
        "answer_dialog" => json!({"action": "cancel"}),
        "apply_effect" => json!({"effect": "stylize.dropShadow"}),
        "checkpoint" => json!({"action": "create", "name": "pinned"}),
        "create_graph" => json!({"x": 10, "y": 10, "width": 100, "height": 80, "rows": [[1, 2]]}),
        "draw_path" => json!({"d": "M0 0 L10 10"}),
        "draw_shape" => json!({"shape": "rectangle", "x": 0, "y": 0, "width": 10, "height": 10}),
        "draw_scene" => json!({"things": ["table", "vase"]}),
        "revise_scene" => json!({"changes": {"vase.height": 30}}),
        "export" => json!({"path": dir.join("out.svg").to_string_lossy()}),
        "pathfinder" => json!({"operation": "unite"}),
        "pointer_gesture" => json!({"events": [{"kind": "down", "x": 1, "y": 1}, {"kind": "up", "x": 2, "y": 2}]}),
        "press_key" => json!({"key": "Delete"}),
        "save_file" => json!({"path": dir.join("saved.vansoncraft").to_string_lossy()}),
        "set_paint" => json!({"fill": "#ff0000"}),
        "text_wrap" => json!({}),
        "transform" => json!({"dx": 5}),
        "type_text" => json!({"text": "x"}),
        "undo" | "redo" => json!({}),
        other => panic!("no arguments for `{other}`: add them"),
    }
}

#[test]
fn every_tool_that_changes_a_document_is_refused_for_another_one() {
    let dir = super::tmp("pinned");
    std::fs::create_dir_all(&dir).unwrap();
    let mut s = server();
    // Two documents; the second, made last, is active.
    let first = serde_json::from_str::<Value>(&text_of(&call(&mut s, 1, "doc_inspect", json!({})))).unwrap()["uid"].as_u64().unwrap();
    call(&mut s, 2, "run_command", json!({"command": "file.new", "params": {"width": 200, "height": 200}}));
    call(&mut s, 3, "draw_shape", json!({"shape": "rectangle", "x": 10, "y": 10, "width": 50, "height": 50}));
    call(&mut s, 4, "run_command", json!({"command": "select.all", "params": {}}));
    let revision = |s: &mut crate::Server| {
        serde_json::from_str::<Value>(&text_of(&call(s, 99, "doc_inspect", json!({"depth": 0})))).unwrap()["revision"].clone()
    };
    let before = revision(&mut s);
    let tools: Vec<String> = tool_definitions()
        .iter()
        .filter(|t| t["inputSchema"]["properties"].get("expect_document").is_some())
        .map(|t| t["name"].as_str().unwrap().to_string())
        .collect();
    for name in crate::tools::PINNED_TOOLS {
        assert!(tools.iter().any(|t| t == name), "{name} lists expect_document");
    }
    for (n, name) in crate::tools::PINNED_TOOLS.iter().enumerate() {
        let mut a = args(name, &dir);
        a["expect_document"] = json!(first);
        let r = call(&mut s, 10 + n as u64, name, a);
        assert_eq!(r["isError"], true, "{name}: {r}");
        // The tools of the desktop window refuse a headless session anyway (`ui_tools_are_pinned`
        // shows them pinned against a window).
        let text = text_of(&r);
        let refused = text.contains(&format!("not {first}")) && text.contains("nothing was run")
            || UI_TOOLS.contains(name) && text.contains("needs the desktop app");
        assert!(refused, "{name}: {r}");
        assert_eq!(revision(&mut s), before, "{name} changed nothing");
    }
    assert!(!dir.join("out.svg").exists() && !dir.join("saved.vansoncraft").exists(), "nothing was written");
    // To the active document they run.
    let active = serde_json::from_str::<Value>(&text_of(&call(&mut s, 50, "doc_inspect", json!({"depth": 0})))).unwrap()["uid"].clone();
    for name in ["draw_shape", "set_paint", "transform", "export", "save_file", "undo"] {
        let mut a = args(name, &dir);
        a["expect_document"] = active.clone();
        let r = call(&mut s, 60, name, a);
        assert_ne!(r["isError"], true, "{name}: {r}");
    }
    assert!(dir.join("out.svg").exists() && dir.join("saved.vansoncraft").exists());
    // A uid that isn't a number is an error of its own.
    let r = call(&mut s, 70, "draw_shape", json!({"shape": "rectangle", "x": 0, "y": 0, "width": 1, "height": 1, "expect_document": "two"}));
    assert!(r["isError"] == true && text_of(&r).contains("must be a document uid"), "{r}");
}

/// A desktop window standing in: document `active` is in front, and every request is recorded.
struct Window {
    active: u64,
    sent: Vec<String>,
    /// What the window's `app.identity` names (`expectDocumentFiles` for a 0.26.0 app).
    features: Vec<&'static str>,
    /// The params of each `app.save` it got.
    saves: Vec<Value>,
}

impl Backend for Window {
    fn call(&mut self, method: &str, params: Value) -> Result<Value, String> {
        self.sent.push(method.to_string());
        if method == "app.save" {
            self.saves.push(params.clone());
        }
        match method {
            "document.inspect" => Ok(json!({"uid": self.active, "title": "In front", "documentOpen": true})),
            "app.identity" => Ok(json!({"name": "VansonCraft", "features": self.features})),
            "ui.inspect" => Ok(json!({"dialog": {"kind": "confirm"}})),
            _ => Ok(json!({"ok": true, "params": params})),
        }
    }
    fn has_ui(&self) -> bool {
        true
    }
    fn describe(&self) -> String {
        "window".into()
    }
    fn app(&self) -> Option<Value> {
        Some(json!({"name": "VansonCraft", "features": self.features}))
    }
}

/// The window's own tools (a gesture, a key, typed text, a dialog's answer) are pinned too: with
/// another document in front, nothing reaches the window but the look at which one it is.
#[test]
fn ui_tools_are_pinned() {
    let dir = super::tmp("pinned-ui");
    for name in UI_TOOLS {
        let mut w = Window { active: 2, sent: vec![], features: vec![], saves: vec![] };
        let mut a = args(name, &dir);
        a["expect_document"] = json!(1);
        let r = crate::tools::call_tool(&mut w, name, &a).to_value();
        assert_eq!(r["isError"], true, "{name}: {r}");
        assert!(text_of(&r).contains("not 1") && text_of(&r).contains("nothing was run"), "{name}: {r}");
        assert!(w.sent.iter().all(|m| m == "document.inspect" || m == "ui.inspect" || m == "app.identity"), "{name} sent {:?}", w.sent);
        let mut w = Window { active: 2, sent: vec![], features: vec![], saves: vec![] };
        let mut a = args(name, &dir);
        a["expect_document"] = json!(2);
        let r = crate::tools::call_tool(&mut w, name, &a).to_value();
        assert!(w.sent.iter().any(|m| m.starts_with("ui.") && m != "ui.inspect"), "{name} ran: {r} {:?}", w.sent);
    }
    // An app older than `expectDocumentFiles` gets a save checked just before.
    let mut w = Window { active: 2, sent: vec![], features: vec![], saves: vec![] };
    let r =
        crate::tools::call_tool(&mut w, "save_file", &json!({"path": dir.join("x.vansoncraft").to_string_lossy(), "expect_document": 1})).to_value();
    assert!(r["isError"] == true && !w.sent.iter().any(|m| m == "app.save"), "{r} {:?}", w.sent);
    // An app that checks saves itself gets the document with the save, and is asked nothing
    // first; an older one's accepted save carries none, which it would refuse as an unknown key.
    let mut w = Window { active: 2, sent: vec![], features: vec!["expectDocumentFiles"], saves: vec![] };
    crate::tools::call_tool(&mut w, "save_file", &json!({"path": dir.join("y.vansoncraft").to_string_lossy(), "expect_document": 1}));
    assert_eq!(w.saves.first().map(|p| p["expectDocument"].clone()), Some(json!(1)), "{:?}", w.saves);
    assert!(!w.sent.iter().any(|m| m == "document.inspect"), "{:?}", w.sent);
    let mut w = Window { active: 2, sent: vec![], features: vec![], saves: vec![] };
    crate::tools::call_tool(&mut w, "save_file", &json!({"path": dir.join("z.vansoncraft").to_string_lossy(), "expect_document": 2}));
    assert!(w.saves.first().is_some_and(|p| p.get("expectDocument").is_none()), "{:?}", w.saves);
}
