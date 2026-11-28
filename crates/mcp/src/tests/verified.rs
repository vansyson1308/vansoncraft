//! Connecting to the desktop app with [`Remote::connect_verified`]: the program on the port must
//! say it is VansonCraft (`app.identity`) before any call reaches it, and commands pinned to a
//! document ([`crate::backend::Pinned`]) carry `expectDocument` for the app to check.

use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::sync::mpsc;

use serde_json::{Value, json};

use crate::backend::Pinned;
use crate::{Backend, Remote};

/// A one-connection stand-in for a program on a control port: `identity` answers `app.identity`
/// (an `ok: false` error when it is a string), everything else is echoed. The requests it got
/// come back on the channel.
fn program(identity: Result<Value, &'static str>) -> (String, mpsc::Receiver<Value>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap().to_string();
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let Ok((stream, _)) = listener.accept() else { return };
        let mut out = stream.try_clone().unwrap();
        for line in BufReader::new(stream).lines() {
            let Ok(line) = line else { return };
            let msg: Value = serde_json::from_str(&line).unwrap();
            let reply = match (msg["method"].as_str(), &identity) {
                (Some("app.identity"), Ok(me)) => json!({"id": msg["id"], "ok": true, "result": me}),
                (Some("app.identity"), Err(why)) => json!({"id": msg["id"], "ok": false, "error": why}),
                _ => json!({"id": msg["id"], "ok": true, "result": {"echo": msg["params"]}}),
            };
            let _ = tx.send(msg);
            if writeln!(out, "{reply}").is_err() {
                return;
            }
        }
    });
    (addr, rx)
}

#[test]
fn vansoncraft_is_accepted_and_named() {
    let me = json!({"name": "VansonCraft", "appId": "io.github.vansyson1308.vansoncraft", "version": "9.9.9", "pid": 42});
    let (addr, seen) = program(Ok(me.clone()));
    let mut r = Remote::connect_verified(&addr).unwrap();
    assert_eq!(r.identity(), Some(&me));
    assert_eq!(r.app(), Some(me));
    assert_eq!(r.describe(), format!("remote {addr} (VansonCraft 9.9.9)"));
    assert_eq!(seen.recv().unwrap()["method"], "app.identity", "asked before anything else");
    let echoed = r.call("engine.execute", json!({"command": "shape.rectangle", "params": {}})).unwrap();
    assert_eq!(echoed["echo"]["command"], "shape.rectangle");
}

#[test]
fn another_program_on_the_port_is_refused() {
    // An app too old to know `app.identity` (VectorCraft answers this way), and one that names
    // itself otherwise: neither gets a call.
    for (identity, says) in [
        (Err("unknown method `app.identity`"), "unknown method `app.identity`"),
        (Ok(json!({"name": "VectorCraft", "version": "0.24.1"})), "it says it is VectorCraft"),
        (Ok(json!({"version": "1.0"})), "it gave no name"),
    ] {
        let (addr, seen) = program(identity);
        let e = Remote::connect_verified(&addr).err().unwrap();
        assert!(e.contains(&format!("the program listening on {addr} is not VansonCraft")) && e.contains(says), "{e}");
        assert!(e.contains("--control <port>"), "says what to do: {e}");
        let asked: Vec<Value> = seen.try_iter().collect();
        assert_eq!(asked.len(), 1, "only app.identity was sent: {asked:?}");
    }
    // Nothing listening at all.
    let free = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().to_string();
    assert!(Remote::connect_verified(&free).is_err());
}

#[test]
fn pinned_commands_carry_the_document_for_the_app_to_check() {
    let (addr, seen) = program(Ok(json!({"name": "VansonCraft", "version": "9.9.9"})));
    let mut r = Remote::connect_verified(&addr).unwrap();
    let _ = seen.recv().unwrap();
    let mut pinned = Pinned { inner: &mut r, uid: 7 };
    for method in ["engine.execute", "ui.menu.invoke"] {
        pinned.call(method, json!({"command": "shape.rectangle", "params": {}})).unwrap();
        assert_eq!(seen.recv().unwrap()["params"]["expectDocument"], 7, "{method}");
    }
    // Reading the document is not pinned, and closing an undo group never is.
    pinned.call("document.inspect", json!({"depth": 0})).unwrap();
    assert!(seen.recv().unwrap()["params"].get("expectDocument").is_none());
    pinned.call("engine.execute", json!({"command": "edit.undoGroup.end", "params": {"cancel": true}})).unwrap();
    assert!(seen.recv().unwrap()["params"].get("expectDocument").is_none());
}

/// The app was restarted between two calls (the connection closed, and the program on the port is
/// a new launch): every call that could change something is refused with nothing sent, since the
/// uids and ids the client holds name nothing in the new launch, until it inspects the documents.
#[test]
fn a_restarted_app_is_reported_before_anything_reaches_it() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap().to_string();
    let (tx, seen) = mpsc::channel();
    std::thread::spawn(move || {
        // The first launch answers one call after its identity, then goes away; the second stays.
        for (launch, calls) in [("first", 1), ("second", usize::MAX)] {
            let Ok((stream, _)) = listener.accept() else { return };
            let mut out = stream.try_clone().unwrap();
            let mut answered = 0;
            for line in BufReader::new(stream).lines() {
                let Ok(line) = line else { break };
                let msg: Value = serde_json::from_str(&line).unwrap();
                let reply = if msg["method"] == "app.identity" {
                    json!({"id": msg["id"], "ok": true, "result": {"name": "VansonCraft", "version": "9.9.9", "pid": 1, "instance": launch}})
                } else {
                    answered += 1;
                    json!({"id": msg["id"], "ok": true, "result": {"launch": launch}})
                };
                let _ = tx.send((launch, msg["method"].as_str().unwrap_or_default().to_string()));
                if writeln!(out, "{reply}").is_err() || answered >= calls {
                    break;
                }
            }
        }
    });
    let mut r = Remote::connect_verified(&addr).unwrap();
    assert_eq!(r.call("document.inspect", json!({})).unwrap()["launch"], "first");
    // Let the first launch's connection close.
    std::thread::sleep(std::time::Duration::from_millis(200));
    // Every call that could change something is refused, not only the first (a batch that goes on
    // after a failed step, a retry), until the client inspects the new launch.
    for method in ["engine.execute", "engine.execute", "ui.menu.invoke", "ui.pointer", "app.save"] {
        let e = r.call(method, json!({"command": "shape.rectangle", "params": {}, "expectDocument": 1})).unwrap_err();
        assert!(e.contains("was restarted") && e.contains("nothing was sent") && e.contains("doc_inspect"), "{method}: {e}");
    }
    let sent: Vec<(&str, String)> = seen.try_iter().collect();
    assert!(
        !sent.iter().any(|(launch, m)| *launch == "second" && m != "app.identity"),
        "nothing but the identity check reached the new launch: {sent:?}"
    );
    // Reading goes through; once the documents were inspected, so does the rest.
    assert_eq!(r.call("engine.commands", json!({})).unwrap()["launch"], "second");
    assert!(r.call("engine.execute", json!({"command": "shape.rectangle", "params": {}})).is_err(), "reading the commands is not inspecting");
    assert_eq!(r.call("document.inspect", json!({})).unwrap()["launch"], "second");
    assert_eq!(r.call("engine.execute", json!({"command": "shape.rectangle", "params": {}})).unwrap()["launch"], "second");
    assert_eq!(r.identity().unwrap()["instance"], "second");
}

/// A tool pinned to a document (`expect_document`, VC-12) looks at which document is in front
/// before a key, a gesture or typed text: that look must not count as the agent's. After a
/// restart, the new launch's documents count uids from 1 again, so uid 1 may be another file:
/// the key is refused as any call is until the agent inspects (review of VC-12).
#[test]
fn a_pinned_tool_s_own_look_leaves_a_restarted_app_refused() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap().to_string();
    let (tx, seen) = mpsc::channel();
    std::thread::spawn(move || {
        for (launch, calls) in [("first", 1), ("second", usize::MAX)] {
            let Ok((stream, _)) = listener.accept() else { return };
            let mut out = stream.try_clone().unwrap();
            let mut answered = 0;
            for line in BufReader::new(stream).lines() {
                let Ok(line) = line else { break };
                let msg: Value = serde_json::from_str(&line).unwrap();
                let reply = match msg["method"].as_str() {
                    Some("app.identity") => {
                        json!({"id": msg["id"], "ok": true, "result": {"name": "VansonCraft", "version": "9.9.9", "pid": 1, "instance": launch}})
                    }
                    // Each launch's first document is uid 1.
                    Some("document.inspect") => json!({"id": msg["id"], "ok": true, "result": {"uid": 1, "title": launch, "documentOpen": true}}),
                    _ => json!({"id": msg["id"], "ok": true, "result": {"launch": launch}}),
                };
                if msg["method"] != "app.identity" {
                    answered += 1;
                }
                let _ = tx.send((launch, msg["method"].as_str().unwrap_or_default().to_string()));
                if writeln!(out, "{reply}").is_err() || answered >= calls {
                    break;
                }
            }
        }
    });
    let mut r = Remote::connect_verified(&addr).unwrap();
    assert_eq!(r.call("document.inspect", json!({})).unwrap()["title"], "first");
    std::thread::sleep(std::time::Duration::from_millis(200));
    let res = crate::tools::call_tool(&mut r, "press_key", &json!({"key": "Delete", "expect_document": 1})).to_value();
    assert_eq!(res["isError"], true, "{res}");
    let text = res["content"][0]["text"].as_str().unwrap_or_default().to_string();
    assert!(text.contains("was restarted"), "{text}");
    let sent: Vec<(&str, String)> = seen.try_iter().collect();
    assert!(!sent.iter().any(|(launch, m)| *launch == "second" && m == "ui.key"), "the key never reached the new launch: {sent:?}");
    // The agent's own look lifts it, as before.
    assert_eq!(r.call("document.inspect", json!({})).unwrap()["title"], "second");
    let res = crate::tools::call_tool(&mut r, "press_key", &json!({"key": "Delete", "expect_document": 1})).to_value();
    assert_ne!(res["isError"], true, "{res}");
}
