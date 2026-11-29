//! The tools of batch B part 3: `checkpoint`, `doc_diff` and `doc_lint`, and `command_batch
//! {dry_run}`, which checks steps without running any.

use serde_json::{Value, json};

use super::{call, server, text_of};

fn reply(r: &Value) -> Value {
    let text = r["content"].as_array().unwrap().iter().find(|c| c["type"] == "text").unwrap()["text"].as_str().unwrap();
    serde_json::from_str(text).unwrap()
}

fn revision(s: &mut crate::Server) -> Value {
    reply(&call(s, 90, "doc_inspect", json!({"depth": 0})))["revision"].clone()
}

#[test]
fn an_agent_checkpoints_compares_and_goes_back() {
    let mut s = server();
    call(&mut s, 1, "run_command", json!({"command": "file.new", "params": {"width": 300, "height": 200}}));
    let r = call(&mut s, 2, "checkpoint", json!({"action": "create", "name": "empty"}));
    assert_ne!(r["isError"], true, "{r}");
    let made = reply(&call(&mut s, 3, "draw_shape", json!({"shape": "rectangle", "x": 10, "y": 10, "width": 50, "height": 40})))["id"].clone();
    let d = reply(&call(&mut s, 4, "doc_diff", json!({"from": "empty"})));
    assert_eq!(d["added"][0]["id"], made, "{d}");
    assert_eq!(d["counts"]["added"], 1);
    let listed = reply(&call(&mut s, 5, "checkpoint", json!({"action": "list"})));
    assert_eq!(listed["checkpoints"][0]["name"], "empty");
    let r = call(&mut s, 6, "checkpoint", json!({"action": "restore", "name": "empty"}));
    assert_ne!(r["isError"], true, "{r}");
    assert_eq!(reply(&call(&mut s, 7, "doc_inspect", json!({"depth": 0})))["objects"], 1, "only the layer is left");
    call(&mut s, 8, "undo", json!({}));
    assert_eq!(reply(&call(&mut s, 9, "doc_inspect", json!({"depth": 0})))["objects"], 2, "the restore undoes");
    let r = call(&mut s, 10, "checkpoint", json!({"action": "rename"}));
    assert!(r["isError"] == true && text_of(&r).contains("unknown action"), "{r}");
    // The lint says what prints nothing.
    call(&mut s, 11, "run_command", json!({"command": "paint.setFill", "params": {"ids": [made], "none": true}}));
    call(&mut s, 12, "run_command", json!({"command": "paint.setStroke", "params": {"ids": [made], "none": true}}));
    let l = reply(&call(&mut s, 13, "doc_lint", json!({})));
    assert_eq!(l["findings"][0]["rule"], "unpainted", "{l}");
    assert_eq!(l["findings"][0]["ids"], json!([made]));
    assert!(l["findings"][0]["hint"].as_str().unwrap().contains("addon.cleanup.fix"), "{l}");
    // The checkpoint tools are listed; doc_diff and doc_lint change nothing.
    let tools = super::rpc(&mut s, 14, "tools/list", json!({}))["result"]["tools"].clone();
    let hint = |n: &str| tools.as_array().unwrap().iter().find(|t| t["name"] == n).map(|t| t["annotations"]["readOnlyHint"].clone());
    assert_eq!(hint("doc_diff"), Some(json!(true)));
    assert_eq!(hint("doc_lint"), Some(json!(true)));
    assert_eq!(hint("checkpoint"), Some(json!(false)));
}

#[test]
fn a_dry_run_checks_every_step_and_runs_none() {
    let mut s = server();
    call(&mut s, 1, "run_command", json!({"command": "file.new", "params": {"width": 300, "height": 200}}));
    let before = revision(&mut s);
    let r = call(
        &mut s,
        2,
        "command_batch",
        json!({"dry_run": true, "steps": [
            {"id": "shape.rectangle", "params": {"x": 0, "y": 0, "width": 10, "height": 10}},
            {"id": "paint.setFill", "params": {"ids": ["$0.id"], "color": "#ff0000"}},
            {"id": "draw_shape", "params": {"shape": "ellipse", "x": 0, "y": 0, "width": 5, "height": 5}},
            {"id": "object.group", "params": {}}
        ]}),
    );
    assert_ne!(r["isError"], true, "{r}");
    let v = reply(&r);
    assert_eq!((v["dryRun"].clone(), v["refused"].clone(), v["steps"].clone()), (json!(true), json!(0), json!(4)), "{v}");
    assert!(v["results"][1]["note"].as_str().unwrap().contains("earlier results"), "{v}");
    assert_eq!(revision(&mut s), before, "nothing ran");
    // Each kind of mistake is named, and still nothing runs.
    let r = call(
        &mut s,
        3,
        "command_batch",
        json!({"dry_run": true, "steps": [
            {"id": "shape.rectangle", "params": {"x": 0, "y": 0, "wdth": 10, "height": 10}},
            {"id": "shape.rectangel", "params": {}},
            {"id": "paint.setFill", "params": {"ids": ["$5.id"], "color": "#ff0000"}},
            {"id": "draw_shape", "params": {"shape": "ellipse", "colour": "red"}},
            {"id": "shape.ellipse", "params": {"x": 0, "y": 0, "width": 5, "height": 5}}
        ]}),
    );
    assert_eq!(r["isError"], true, "{r}");
    let v = reply(&r);
    assert_eq!(v["refused"], 4, "{v}");
    let error = |i: usize| v["results"][i]["error"].as_str().unwrap_or("").to_string();
    assert!(error(0).contains("wdth"), "{v}");
    assert!(error(1).contains("unknown command"), "{v}");
    assert!(error(2).contains("earlier step"), "{v}");
    assert!(error(3).contains("colour"), "{v}");
    assert_eq!(v["results"][4]["ok"], true);
    assert_eq!(revision(&mut s), before, "nothing ran");
    let r = call(&mut s, 4, "command_batch", json!({"dry_run": "yes", "steps": []}));
    assert!(r["isError"] == true && text_of(&r).contains("`dry_run` must be a boolean"), "{r}");
}

/// What the run refuses at once, the dry run refuses too: a misspelt key beside a reference, a
/// drawing step's `request_id`, options that need `atomic`, a desktop UI command headless.
#[test]
fn a_dry_run_refuses_what_the_run_would_refuse() {
    let mut s = server();
    call(&mut s, 1, "run_command", json!({"command": "file.new", "params": {"width": 300, "height": 200}}));
    let r = call(
        &mut s,
        2,
        "command_batch",
        json!({"dry_run": true, "steps": [
            {"id": "shape.rectangle", "params": {"x": 0, "y": 0, "width": 10, "height": 10}},
            {"id": "paint.setFill", "params": {"ids": ["$0.id"], "colour": "#ff0000"}},
            {"id": "draw_shape", "params": {"shape": "ellipse", "x": 0, "y": 0, "width": 5, "height": 5, "request_id": "a"}}
        ]}),
    );
    let v = reply(&r);
    assert_eq!(v["refused"], 2, "{v}");
    assert!(v["results"][1]["error"].as_str().unwrap().contains("colour"), "{v}");
    assert!(v["results"][2]["error"].as_str().unwrap().contains("request_id"), "{v}");
    for (args, says) in [
        (json!({"dry_run": true, "label": "x", "steps": []}), "`label`"),
        (json!({"dry_run": true, "keep_on_error": true, "steps": []}), "`keep_on_error`"),
        (json!({"dry_run": true, "atomic": "yes", "steps": []}), "`atomic` must be a boolean"),
    ] {
        let r = call(&mut s, 3, "command_batch", args.clone());
        assert!(r["isError"] == true && text_of(&r).contains(says), "{args}: {r}");
    }
    // A command only the desktop app runs (none of the engine's).
    let ui = crate::ui_catalog::UI_COMMANDS.iter().map(|c| c.0).find(|id| vansoncraft_engine::find_command(id).is_none()).unwrap();
    let r = call(&mut s, 4, "command_batch", json!({"dry_run": true, "steps": [{"id": ui}]}));
    assert!(reply(&r)["results"][0]["error"].as_str().unwrap().contains("desktop UI command"), "{r}");
    // A dry run with a request_id isn't keyed: the real run with the same id runs.
    let before = revision(&mut s);
    let steps = json!([{"id": "shape.rectangle", "params": {"x": 0, "y": 0, "width": 10, "height": 10}}]);
    call(&mut s, 5, "command_batch", json!({"dry_run": true, "steps": steps, "request_id": "r1"}));
    let r = call(&mut s, 6, "command_batch", json!({"steps": steps, "request_id": "r1"}));
    assert_ne!(r["isError"], true, "{r}");
    assert_ne!(revision(&mut s), before, "the run ran");
}
