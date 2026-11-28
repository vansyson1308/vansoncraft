//! VC-04: VansonCraft's entry is set and removed in settings files of any layout without changing
//! any other byte, and the result always reads as the settings with only that entry changed.
// Integration tests: unwrapping and panicking on failure is fine here, unlike in shipped code (AGENTS.md › Robustness).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use proptest::prelude::*;
use serde_json::{Map, Value, json};
use vansoncraft_agents::jsonedit;

const PATH: [&str; 2] = ["mcpServers", "vansoncraft"];

fn leaf() -> impl Strategy<Value = Value> {
    prop_oneof![
        Just(Value::Null),
        any::<bool>().prop_map(Value::Bool),
        (-1_000_000i64..1_000_000).prop_map(|n| json!(n)),
        "[a-zA-Z0-9 _\\-\\\\\"é/]{0,12}".prop_map(Value::String),
    ]
}

fn value() -> impl Strategy<Value = Value> {
    leaf().prop_recursive(3, 24, 4, |inner| {
        prop_oneof![
            prop::collection::vec(inner.clone(), 0..4).prop_map(Value::Array),
            prop::collection::vec(("[a-z]{1,6}", inner), 0..4).prop_map(|kv| Value::Object(kv.into_iter().collect::<Map<_, _>>())),
        ]
    })
}

/// A settings object: other keys around an optional `mcpServers` with other servers.
fn settings() -> impl Strategy<Value = (Value, bool)> {
    (prop::collection::vec(("[a-z]{1,8}", value()), 0..5), prop::option::of(prop::collection::vec(("[a-z]{1,8}", value()), 0..3)), any::<bool>())
        .prop_map(|(others, servers, servers_first)| {
            let mut root = Map::new();
            let servers = servers.map(|s| Value::Object(s.into_iter().filter(|(k, _)| k != "vansoncraft").collect()));
            if let (true, Some(s)) = (servers_first, &servers) {
                root.insert("mcpServers".into(), s.clone());
            }
            for (k, v) in others {
                if k != "mcpServers" {
                    root.insert(k, v);
                }
            }
            if let (false, Some(s)) = (servers_first, &servers) {
                root.insert("mcpServers".into(), s.clone());
            }
            let has_others = servers.as_ref().and_then(Value::as_object).is_some_and(|m| !m.is_empty());
            (Value::Object(root), has_others)
        })
}

/// `v` written in a layout: minified, or indented by `unit` with `\n` or `\r\n`, with or without
/// a byte-order mark and a final newline.
fn write(v: &Value, layout: u8, bom: bool, crlf: bool, final_newline: bool) -> String {
    let body = match layout % 4 {
        0 => serde_json::to_string(v).unwrap(),
        n => {
            let unit: &[u8] = match n {
                1 => b"  ",
                2 => b"    ",
                _ => b"\t",
            };
            let mut buf = Vec::new();
            let mut ser = serde_json::Serializer::with_formatter(&mut buf, serde_json::ser::PrettyFormatter::with_indent(unit));
            serde::Serialize::serialize(v, &mut ser).unwrap();
            String::from_utf8(buf).unwrap()
        }
    };
    let nl = if crlf { "\r\n" } else { "\n" };
    let mut text = body.replace('\n', nl);
    if final_newline {
        text.push_str(nl);
    }
    if bom { format!("\u{feff}{text}") } else { text }
}

fn entry() -> Value {
    json!({"command": "C:\\Programs\\VansonCraft\\vansoncraft-cli.exe", "args": ["mcp", "--connect", "127.0.0.1:7979"]})
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 256, ..ProptestConfig::default() })]

    #[test]
    fn only_vansoncraft_s_entry_changes(
        (settings, has_other_servers) in settings(),
        layout in any::<u8>(),
        bom in any::<bool>(),
        crlf in any::<bool>(),
        final_newline in any::<bool>(),
    ) {
        let text = write(&settings, layout, bom, crlf, final_newline);
        let set = jsonedit::set(&text, &PATH, &entry()).unwrap().unwrap();
        let mut expected = settings.clone();
        expected.as_object_mut().unwrap().entry("mcpServers").or_insert_with(|| json!({})).as_object_mut().unwrap().insert("vansoncraft".into(), entry());
        prop_assert_eq!(jsonedit::parse(&set).unwrap(), expected);
        prop_assert_eq!(set.starts_with('\u{feff}'), bom);
        if crlf && layout % 4 != 0 {
            prop_assert!(!set.replace("\r\n", "").contains('\n'), "only CRLF line ends: {:?}", set);
        }
        // The same entry again changes nothing.
        prop_assert_eq!(jsonedit::set(&set, &PATH, &entry()).unwrap(), None);
        let removed = jsonedit::remove(&set, &PATH).unwrap().unwrap();
        let mut back = jsonedit::parse(&set).unwrap();
        back["mcpServers"].as_object_mut().unwrap().remove("vansoncraft");
        prop_assert_eq!(jsonedit::parse(&removed).unwrap(), back);
        if has_other_servers {
            prop_assert_eq!(removed, text, "added then removed: the file as it was, byte for byte");
        }
    }

    #[test]
    fn any_text_is_refused_or_edited_without_a_panic(text in "\\PC{0,64}") {
        // Whatever the file holds, the editor answers.
        if let Ok(Some(edited)) = jsonedit::set(&text, &PATH, &entry()) {
            prop_assert!(jsonedit::get(&jsonedit::parse(&edited).unwrap(), &PATH).is_some());
        }
        let _ = jsonedit::remove(&text, &PATH);
    }
}
