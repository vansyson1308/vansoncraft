//! `document.inspect` with no document open (VC-06).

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
