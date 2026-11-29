//! `doc_inspect {mode: "summary"}` (VC-19): a few KB whatever the document holds, saying how to
//! list more; and the paints it reports go straight back into the paint tools (VC-09).

use serde_json::{Value, json};

use super::{call, server, text_of};

/// The reply's data: its first text block.
fn reply(r: &Value) -> Value {
    let text = r["content"].as_array().unwrap().iter().find(|c| c["type"] == "text").unwrap()["text"].as_str().unwrap();
    serde_json::from_str(text).unwrap()
}

#[test]
fn a_summary_stays_small_whatever_the_document_holds() {
    let mut s = server();
    call(&mut s, 1, "run_command", json!({"command": "file.new", "params": {"width": 800, "height": 600}}));
    let steps: Vec<Value> =
        (0..500).map(|i| json!({"id": "shape.rectangle", "params": {"x": (i % 25) * 30, "y": (i / 25) * 30, "width": 20, "height": 20}})).collect();
    for (n, chunk) in steps.chunks(250).enumerate() {
        let r = call(&mut s, 2 + n as u64, "command_batch", json!({"steps": chunk}));
        assert_ne!(r["isError"], true, "{r}");
    }
    let full = text_of(&call(&mut s, 10, "doc_inspect", json!({})));
    let r = call(&mut s, 11, "doc_inspect", json!({"mode": "summary"}));
    assert_ne!(r["isError"], true, "{r}");
    let text = text_of(&r);
    assert!(text.len() < 4096, "{} bytes (full: {}): {text}", text.len(), full.len());
    let v = reply(&r);
    assert_eq!(v["objects"], 501, "the layer and its 500 objects: {v}");
    assert_eq!(v["layerCount"], 1);
    assert_eq!(v["layers"][0]["childCount"], 500);
    assert_eq!(v["history"]["count"], 500);
    assert_eq!(v["history"]["last"].as_array().unwrap().len(), 5);
    assert_eq!(v["selection"]["count"], 1);
    assert!(v["uid"].is_u64() && v["backend"]["kind"] == "headless", "{v}");
    assert!(v["mode"].as_str().unwrap().contains("depth, ids, kind"), "it says how to list more: {v}");
    // The summary takes none of the options that choose what a full inspect lists.
    let r = call(&mut s, 12, "doc_inspect", json!({"mode": "summary", "depth": 1}));
    assert_eq!(r["isError"], true, "{r}");
    assert!(text_of(&r).contains("`depth`"), "{r}");
    let r = call(&mut s, 13, "doc_inspect", json!({"mode": "brief"}));
    assert_eq!(r["isError"], true, "{r}");
}

#[test]
fn a_summary_with_no_document_open_says_so() {
    let mut s = crate::Server::new(Box::new(crate::Headless::new()));
    let v = reply(&call(&mut s, 1, "doc_inspect", json!({"mode": "summary"})));
    assert_eq!(v["documentOpen"], false, "{v}");
}

/// VC-09: the paint `doc_inspect` reports is what `apply_paint` and `run_command` take back.
#[test]
fn an_inspected_paint_goes_back_through_the_paint_tools() {
    let mut s = server();
    call(&mut s, 1, "run_command", json!({"command": "file.new", "params": {"width": 400, "height": 300}}));
    let a = reply(&call(&mut s, 2, "draw_shape", json!({"shape": "rectangle", "x": 10, "y": 10, "width": 100, "height": 60})));
    let b = reply(&call(&mut s, 3, "draw_shape", json!({"shape": "rectangle", "x": 150, "y": 10, "width": 100, "height": 60})));
    let (a, b) = (a["id"].as_u64().unwrap(), b["id"].as_u64().unwrap());
    let set = call(
        &mut s,
        4,
        "run_command",
        json!({"command": "paint.setFill", "params": {"ids": [a], "gradient": {"kind": "radial", "stops": [{"offset": 0, "color": "#ff8800"}, {"offset": 1, "color": "#0000ff", "opacity": 0}]}}}),
    );
    assert_ne!(set["isError"], true, "{set}");
    let node = |s: &mut crate::Server, id: u64, n: u64| reply(&call(s, n, "doc_inspect", json!({"ids": [id]})))["nodes"][0].clone();
    let paint = node(&mut s, a, 5)["fillPaint"].clone();
    let mut params = paint.clone();
    params["ids"] = json!([b]);
    let r = call(&mut s, 6, "run_command", json!({"command": "paint.setFill", "params": params}));
    assert_ne!(r["isError"], true, "{r}");
    let got = node(&mut s, b, 7)["fillPaint"].clone();
    // The same gradient; its placement is the object's own (each was placed on its object).
    assert_eq!(got["gradient"]["stops"], paint["gradient"]["stops"], "{got} vs {paint}");
    assert_eq!(got["gradient"]["kind"], "radial");
}

/// VC-13: every reply says how long the call took in its `_meta`, and a batch each step's time;
/// the data a reply carries is the same as without it.
#[test]
fn every_reply_says_how_long_it_took_apart_from_its_data() {
    let mut s = server();
    for (n, (name, args)) in [
        ("doc_inspect", json!({})),
        ("draw_shape", json!({"shape": "rectangle", "x": 10, "y": 10, "width": 10, "height": 10})),
        ("command_list", json!({"query": "rectangle"})),
    ]
    .into_iter()
    .enumerate()
    {
        let r = call(&mut s, n as u64 + 1, name, args);
        assert!(r["_meta"]["elapsedMs"].is_u64(), "{name}: {r}");
        assert!(serde_json::from_str::<Value>(r["content"][0]["text"].as_str().unwrap()).is_ok(), "{name}: the data stays JSON");
    }
    let r = call(
        &mut s,
        9,
        "command_batch",
        json!({"steps": [{"id": "shape.rectangle", "params": {"x": 0, "y": 0, "width": 5, "height": 5}}, {"id": "shape.ellipse", "params": {"x": 0, "y": 0, "width": 5, "height": 5}}]}),
    );
    assert_eq!(r["_meta"]["steps"].as_array().map(Vec::len), Some(2), "{r}");
    assert!(reply(&r).get("elapsedMs").is_none(), "not in the data");
}

/// With request ids in use (VC-15), the summary keeps the newest few and their count: it stays
/// small after many calls (review of VC-19).
#[test]
fn a_summary_stays_small_with_request_ids_in_use() {
    let mut s = server();
    for i in 0..50 {
        let r = call(
            &mut s,
            100 + i,
            "draw_shape",
            json!({"shape": "rectangle", "x": i, "y": 0, "width": 5, "height": 5, "request_id": format!("call-{i}")}),
        );
        assert_ne!(r["isError"], true, "{r}");
    }
    let text = text_of(&call(&mut s, 200, "doc_inspect", json!({"mode": "summary"})));
    assert!(text.len() < 4096, "{} bytes: {text}", text.len());
    let v: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(v["recentRequestCount"], 50, "{v}");
    assert_eq!(v["recentRequests"].as_array().map(Vec::len), Some(5));
    assert_eq!(v["lastRequestId"], "call-49");
}
