//! Codex's `[mcp_servers.vansoncraft]` table is set and removed in config files of any layout,
//! comments and multi-line strings included, without changing any other byte; any text is
//! refused or edited without a panic.
// Integration tests: unwrapping and panicking on failure is fine here, unlike in shipped code (AGENTS.md › Robustness).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use proptest::prelude::*;
use vansoncraft_agents::tomledit::{self, Server};

/// A string value with what trips line-based readers: quotes, `#`, brackets, line breaks.
fn tricky() -> impl Strategy<Value = String> {
    prop_oneof![
        "[a-z ]{0,8}",
        Just("don't use '''".to_string()),
        Just("a \"\"\" b".to_string()),
        Just("# not a comment".to_string()),
        Just("[mcp_servers.vansoncraft]".to_string()),
        Just("line one\n[mcp_servers.vansoncraft]\nline three".to_string()),
    ]
}

/// A config: top-level keys, then tables, each line maybe followed by a comment line.
fn config() -> impl Strategy<Value = String> {
    (
        prop::collection::vec(("[a-z]{1,6}", tricky()), 0..4),
        prop::collection::vec(("[a-z]{1,6}", prop::collection::vec(("[a-z]{1,6}", tricky()), 0..3)), 0..3),
        prop::collection::vec(any::<bool>(), 16),
        any::<bool>(),
    )
        .prop_map(|(top, tables, comments, other_server)| {
            let mut t = toml::Table::new();
            for (k, v) in top {
                t.insert(k, toml::Value::String(v));
            }
            let mut tables_t = toml::Table::new();
            for (name, keys) in tables {
                let mut tt = toml::Table::new();
                for (k, v) in keys {
                    tt.insert(k, toml::Value::String(v));
                }
                tables_t.insert(format!("t{name}"), toml::Value::Table(tt));
            }
            t.extend(tables_t);
            if other_server {
                let mut files = toml::Table::new();
                files.insert("command".into(), toml::Value::String("npx".into()));
                let mut servers = toml::Table::new();
                servers.insert("files".into(), toml::Value::Table(files));
                t.insert("mcp_servers".into(), toml::Value::Table(servers));
            }
            let text = toml::to_string(&t).unwrap();
            // Comment lines between lines, where the file still reads the same with one (not inside
            // a multi-line string).
            let lines: Vec<&str> = text.lines().collect();
            let mut out = String::new();
            for (i, line) in lines.iter().enumerate() {
                out.push_str(line);
                out.push('\n');
                if comments.get(i % 16).copied().unwrap_or(false) {
                    let rest: String = lines.iter().skip(i + 1).map(|l| format!("{l}\n")).collect();
                    let with = format!("{out}# note \"\"\" \'\'\' [x]\n{rest}");
                    if with.parse::<toml::Table>().ok().as_ref() == Some(&t) {
                        out.push_str("# note \"\"\" \'\'\' [x]\n");
                    }
                }
            }
            out
        })
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 256, ..ProptestConfig::default() })]

    #[test]
    fn only_vansoncraft_s_table_changes(text in config()) {
        let args = vec!["mcp".to_string(), "--connect".to_string(), "127.0.0.1:7979".to_string()];
        let server = Server { command: "C:\\Programs\\VansonCraft\\vansoncraft-cli.exe", args: &args };
        let before = tomledit::parse(&text).unwrap();
        let set = tomledit::set(&text, "vansoncraft", &server).unwrap().unwrap();
        prop_assert!(set.starts_with(&text), "added at the end: {:?}", set);
        let after = tomledit::parse(&set).unwrap();
        prop_assert!(tomledit::get(&after, "vansoncraft").is_some());
        for (k, v) in &before {
            if k != "mcp_servers" {
                prop_assert_eq!(after.get(k), Some(v));
            }
        }
        prop_assert_eq!(tomledit::set(&set, "vansoncraft", &server).unwrap(), None);
        prop_assert_eq!(tomledit::remove(&set, "vansoncraft").unwrap().unwrap(), text, "added then removed: the file as it was");
    }

    #[test]
    fn any_text_is_refused_or_edited_without_a_panic(text in "\\PC{0,80}") {
        let args = vec!["mcp".to_string()];
        let _ = tomledit::set(&text, "vansoncraft", &Server { command: "x", args: &args });
        let _ = tomledit::remove(&text, "vansoncraft");
    }
}
