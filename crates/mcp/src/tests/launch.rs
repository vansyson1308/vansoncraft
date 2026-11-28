//! `mcp --launch` (VC-17) and why a connect failed (VC-03): the server starts without the app, the
//! first call starts it and waits a bounded time, and an app that may reach beyond the agent's
//! folder is refused.

use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::{Backend, ConnectErrorKind, Launch, Launching, Remote};

/// A port nothing listens on, for now.
fn free_port() -> u16 {
    TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port()
}

/// A one-connection VansonCraft on `listener` that says it is `identity` and echoes the rest.
fn app_on(listener: TcpListener, identity: Value) {
    std::thread::spawn(move || {
        let Ok((stream, _)) = listener.accept() else { return };
        let mut out = stream.try_clone().unwrap();
        for line in BufReader::new(stream).lines() {
            let Ok(line) = line else { return };
            let msg: Value = serde_json::from_str(&line).unwrap();
            let reply = match msg["method"].as_str() {
                Some("app.identity") => json!({"id": msg["id"], "ok": true, "result": identity}),
                _ => json!({"id": msg["id"], "ok": true, "result": {"echo": msg["method"]}}),
            };
            if writeln!(out, "{reply}").is_err() {
                return;
            }
        }
    });
}

fn me(roots: Value) -> Value {
    json!({"name": "VansonCraft", "version": "9.9.9", "pid": 7, "instance": "a", "features": ["automationRoots"], "automationRoots": roots})
}

fn folder(name: &str) -> std::path::PathBuf {
    let d = super::tmp(name);
    std::fs::create_dir_all(&d).unwrap();
    std::fs::canonicalize(d).unwrap()
}

/// A launch whose "app" is started by `start` on `port`; `started` counts the starts.
fn launch(port: u16, root: &std::path::Path, wait: Duration, started: Arc<AtomicUsize>, identity: Option<Value>) -> Launch {
    Launch {
        addr: format!("127.0.0.1:{port}"),
        root: root.to_path_buf(),
        wait,
        start: Box::new(move || {
            started.fetch_add(1, Ordering::SeqCst);
            if let Some(identity) = identity.clone() {
                // The app takes a moment to open its port, as a real one does.
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_millis(300));
                    app_on(TcpListener::bind(("127.0.0.1", port)).unwrap(), identity);
                });
            }
            Ok(())
        }),
    }
}

#[test]
fn nothing_listening_is_told_apart_and_said_at_once() {
    let held = socket2::Socket::new(socket2::Domain::IPV4, socket2::Type::STREAM, None).unwrap();
    held.bind(&std::net::SocketAddr::from(([127, 0, 0, 1], 0)).into()).unwrap();
    let port = held.local_addr().unwrap().as_socket().unwrap().port();
    let t = Instant::now();
    let Err(e) = Remote::connect_checked(&format!("127.0.0.1:{port}")) else { panic!("nothing listens there") };
    assert!(t.elapsed() < Duration::from_secs(1), "{:?}", t.elapsed());
    assert_eq!(e.kind, ConnectErrorKind::NothingListens);
    assert!(e.message.contains(&format!("isn't running with `--control {port}`")), "{e}");
    assert!(e.message.contains("--launch"), "{e}");
}

#[test]
fn the_server_starts_without_the_app_and_its_first_call_starts_it() {
    let root = folder("launch-root");
    let port = free_port();
    let started = Arc::new(AtomicUsize::new(0));
    let me = me(json!({"read": [root], "write": [root]}));
    let mut s = crate::Server::new(Box::new(Launching::new(launch(port, &root, Duration::from_secs(10), started.clone(), Some(me)))));
    // The client starts the server and lists its tools before any app runs.
    let init = super::rpc(
        &mut s,
        1,
        "initialize",
        json!({"protocolVersion": crate::PROTOCOL_VERSION, "capabilities": {}, "clientInfo": {"name": "t", "version": "1"}}),
    );
    assert!(init.get("result").is_some(), "{init}");
    assert!(super::rpc(&mut s, 2, "tools/list", json!({}))["result"]["tools"].as_array().is_some_and(|t| !t.is_empty()));
    assert_eq!(started.load(Ordering::SeqCst), 0, "nothing started for that");
    let r = super::call(&mut s, 3, "run_command", json!({"command": "shape.rectangle", "params": {"x": 1, "y": 1, "width": 5, "height": 5}}));
    assert_ne!(r["isError"], true, "{r}");
    assert!(super::text_of(&r).contains("engine.execute"), "the started app answered: {r}");
    assert_eq!(started.load(Ordering::SeqCst), 1, "started once, by the first call");
}

#[test]
fn an_app_that_may_reach_beyond_the_folder_is_refused() {
    let root = folder("launch-narrow");
    let elsewhere = folder("launch-elsewhere");
    for (roots, says) in [
        (Value::Null, "may read and write files anywhere"),
        (json!({"read": [root], "write": [elsewhere]}), "outside"),
        (json!({"read": [], "write": [root]}), "may read and write files anywhere"),
    ] {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        app_on(listener, me(roots));
        let started = Arc::new(AtomicUsize::new(0));
        let mut b = Launching::new(launch(port, &root, Duration::from_secs(2), started.clone(), None));
        let err = b.prepare().unwrap_err();
        assert!(err.contains(says), "{err}");
        assert_eq!(started.load(Ordering::SeqCst), 0, "an app was there: nothing started");
    }
    // An app too old to say which folders it uses.
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    app_on(listener, json!({"name": "VansonCraft", "version": "0.25.0", "pid": 1, "instance": "b"}));
    let mut b = Launching::new(launch(port, &root, Duration::from_secs(2), Arc::new(AtomicUsize::new(0)), None));
    assert!(b.prepare().unwrap_err().contains("doesn't say which folders"));
}

#[test]
fn a_started_app_that_never_answers_is_given_up_on_with_what_to_do() {
    let root = folder("launch-silent");
    let port = free_port();
    let started = Arc::new(AtomicUsize::new(0));
    let mut b = Launching::new(launch(port, &root, Duration::from_secs(1), started.clone(), None));
    let t = Instant::now();
    let err = b.prepare().unwrap_err();
    let took = t.elapsed();
    assert!(took >= Duration::from_secs(1) && took < Duration::from_secs(5), "{took:?}");
    assert_eq!(started.load(Ordering::SeqCst), 1);
    assert!(err.contains("doesn't answer") && err.contains("Let an AI agent control VansonCraft?"), "{err}");
    assert!(err.contains(&format!("--control {port}")), "{err}");
}
