//! Edit Codex's `config.toml` as text: the `[mcp_servers.<name>]` table, and nothing else.
//!
//! As with JSON ([`crate::jsonedit`]), the file is the user's: comments, order and layout stay as
//! they were. [`set`] replaces the table's lines (its header to its last key, with its subtables
//! such as `[mcp_servers.<name>.env]`) or adds the table at the end of the file; [`remove`] takes
//! those lines out. Both check what they made: read as TOML, it is the file as it was with only
//! that server changed, or they return an error and nothing is written. A server written in
//! another form (an inline table, dotted keys) is left for the user to change by hand.

use toml::{Table, Value};

/// A server's table, as `[mcp_servers.<name>]` gives it.
pub struct Server<'a> {
    pub command: &'a str,
    pub args: &'a [String],
}

/// `text` read as TOML, as Codex reads it.
pub fn parse(text: &str) -> Result<Table, String> {
    text.strip_prefix('\u{feff}').unwrap_or(text).parse::<Table>().map_err(|e| format!("it is not valid TOML ({})", e.message()))
}

/// The table of server `name` in `t`, if it has one.
pub fn get<'t>(t: &'t Table, name: &str) -> Option<&'t Value> {
    t.get("mcp_servers")?.get(name)
}

/// `text` with server `name` set to `server`; `Ok(None)` when it already is.
pub fn set(text: &str, name: &str, server: &Server<'_>) -> Result<Option<String>, String> {
    let before = parse(text)?;
    let value = server_value(server);
    if get(&before, name) == Some(&value) {
        return Ok(None);
    }
    let newline = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let block = block_text(name, server, newline);
    let edited = match find_block(text, name)? {
        Some(range) => format!("{}{block}{}", text.get(..range.start).unwrap_or_default(), text.get(range.end..).unwrap_or_default()),
        None if get(&before, name).is_some() => return Err(not_a_table(name)),
        None => {
            let mut out = text.to_string();
            if !out.is_empty() && !out.ends_with('\n') {
                out.push_str(newline);
            }
            if !out.trim().is_empty() {
                out.push_str(newline);
            }
            out.push_str(&block);
            out
        }
    };
    checked(&before, edited, name, Some(value))
}

/// `text` without server `name`; `Ok(None)` when it has none.
pub fn remove(text: &str, name: &str) -> Result<Option<String>, String> {
    let before = parse(text)?;
    if get(&before, name).is_none() {
        return Ok(None);
    }
    let Some(range) = find_block(text, name)? else { return Err(not_a_table(name)) };
    let (head, tail) = (text.get(..range.start).unwrap_or_default(), text.get(range.end..).unwrap_or_default());
    // At the end of the file, the blank line [`set`] put before the table goes with it.
    let head = if tail.trim().is_empty() {
        head.strip_suffix("\r\n").or_else(|| head.strip_suffix('\n')).filter(|h| h.ends_with('\n')).unwrap_or(head)
    } else {
        head
    };
    checked(&before, format!("{head}{tail}"), name, None)
}

fn not_a_table(name: &str) -> String {
    format!("its `mcp_servers.{name}` is not written as a `[mcp_servers.{name}]` table: change it by hand (nothing was changed)")
}

fn server_value(server: &Server<'_>) -> Value {
    let mut t = Table::new();
    t.insert("command".into(), Value::String(server.command.to_string()));
    t.insert("args".into(), Value::Array(server.args.iter().cloned().map(Value::String).collect()));
    Value::Table(t)
}

/// The lines of `[mcp_servers.<name>]`, each ending in `newline`.
pub fn block_text(name: &str, server: &Server<'_>, newline: &str) -> String {
    let args: Vec<String> = server.args.iter().map(|a| Value::String(a.clone()).to_string()).collect();
    format!(
        "[mcp_servers.{}]{newline}command = {}{newline}args = [{}]{newline}",
        key_text(name),
        Value::String(server.command.to_string()),
        args.join(", ")
    )
}

/// `name` as a TOML key: bare when it can be, else quoted.
fn key_text(name: &str) -> String {
    if !name.is_empty() && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_') {
        name.to_string()
    } else {
        Value::String(name.to_string()).to_string()
    }
}

/// `edited` once it reads as `before` with server `name` set to `value` (removed for `None`).
fn checked(before: &Table, edited: String, name: &str, value: Option<Value>) -> Result<Option<String>, String> {
    let mut expected = before.clone();
    let servers = expected.entry("mcp_servers").or_insert_with(|| Value::Table(Table::new()));
    if let Some(servers) = servers.as_table_mut() {
        match value {
            Some(v) => {
                servers.insert(name.to_string(), v);
            }
            None => {
                servers.remove(name);
            }
        }
    }
    let after = parse(&edited).map_err(|e| format!("the edited settings would not be valid TOML ({e}): nothing was changed"))?;
    if without_empty_servers(after) != without_empty_servers(expected) {
        return Err("the edited settings would not be the settings as they were with only VansonCraft's server changed: nothing was changed".into());
    }
    Ok(Some(edited))
}

/// `t` without an empty `mcp_servers` table (a file whose only server was removed has none).
fn without_empty_servers(mut t: Table) -> Table {
    if t.get("mcp_servers").and_then(Value::as_table).is_some_and(Table::is_empty) {
        t.remove("mcp_servers");
    }
    t
}

/// The bytes of `[mcp_servers.<name>]` and its subtables in `text`: from its header line to the
/// end of its last line that isn't blank or a comment. An error when it is given twice.
fn find_block(text: &str, name: &str) -> Result<Option<std::ops::Range<usize>>, String> {
    let mut found: Option<std::ops::Range<usize>> = None;
    let mut inside = false;
    let mut open: Option<Multi> = None;
    let mut pos = 0;
    for line in text.split_inclusive('\n') {
        let (start, end) = (pos, pos + line.len());
        pos = end;
        let trimmed = line.trim();
        let continued = open.is_some();
        open = open_after(line, open);
        // A line that goes on a multi-line string is never a header, nor a comment.
        if continued {
            if let (true, Some(r)) = (inside, &mut found) {
                r.end = end;
            }
            continue;
        }
        if trimmed.starts_with('[') {
            let ours = header_path(trimmed)
                .is_some_and(|p| p.first().map(String::as_str) == Some("mcp_servers") && p.get(1).map(String::as_str) == Some(name));
            let exactly = header_path(trimmed).is_some_and(|p| p.len() == 2);
            if ours && exactly && !trimmed.starts_with("[[") {
                if found.is_some() {
                    return Err(format!("it gives `[mcp_servers.{name}]` twice: remove one by hand (nothing was changed)"));
                }
                found = Some(start..end);
                inside = true;
                continue;
            }
            if !ours {
                inside = false;
            }
            if let (true, Some(r)) = (inside, &mut found) {
                r.end = end;
            }
            continue;
        }
        if let (true, Some(r)) = (inside && !trimmed.is_empty() && !trimmed.starts_with('#'), &mut found) {
            r.end = end;
        }
    }
    Ok(found)
}

/// A multi-line string: `"""…"""` or `'''…'''`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Multi {
    Basic,
    Literal,
}

/// The multi-line string `line` leaves open, given the one open at its start, read as TOML reads
/// it: a `"""` in a comment or inside a one-line string opens nothing.
fn open_after(line: &str, mut open: Option<Multi>) -> Option<Multi> {
    let b = line.as_bytes();
    let at = |i: usize, s: &[u8]| b.get(i..i + s.len()) == Some(s);
    let mut i = 0;
    while let Some(&c) = b.get(i) {
        match open {
            Some(Multi::Basic) if c == b'\\' => i += 2,
            // A closing run may be up to five quotes: the first two belong to the string.
            Some(Multi::Basic) if at(i, b"\"\"\"") => {
                open = None;
                i += 3;
                i += b.get(i..).map_or(0, |r| r.iter().take(2).take_while(|q| **q == b'"').count());
            }
            Some(Multi::Literal) if at(i, b"'''") => {
                open = None;
                i += 3;
                i += b.get(i..).map_or(0, |r| r.iter().take(2).take_while(|q| **q == b'\'').count());
            }
            Some(_) => i += 1,
            None if c == b'#' => return None,
            None if at(i, b"\"\"\"") => {
                open = Some(Multi::Basic);
                i += 3;
            }
            None if at(i, b"'''") => {
                open = Some(Multi::Literal);
                i += 3;
            }
            None if c == b'"' || c == b'\'' => {
                // A one-line string, to its closing quote (a basic string's escapes skipped).
                i += 1;
                while let Some(&d) = b.get(i) {
                    if d == c {
                        break;
                    }
                    i += if c == b'"' && d == b'\\' { 2 } else { 1 };
                }
                i += 1;
            }
            None => i += 1,
        }
    }
    open
}

/// The keys of a table header line (`[a."b c".d]` → `a`, `b c`, `d`), if it is one.
fn header_path(line: &str) -> Option<Vec<String>> {
    let inner = line.strip_prefix("[[").and_then(|l| l.split("]]").next()).or_else(|| line.strip_prefix('[').and_then(|l| l.split(']').next()))?;
    // A header is a dotted key: let TOML read it as one.
    let probe = format!("{inner} = 0");
    let t: Table = probe.parse().ok()?;
    let mut path = vec![];
    let mut at = &t;
    loop {
        let (k, v) = at.iter().next()?;
        path.push(k.clone());
        match v {
            Value::Table(next) => at = next,
            _ => return Some(path),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args() -> Vec<String> {
        ["mcp", "--connect", "127.0.0.1:7979"].iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn the_table_is_added_at_the_end_and_removed_again_byte_for_byte() {
        let a = args();
        let s = Server { command: "C:\\Programs\\VansonCraft\\vansoncraft-cli.exe", args: &a };
        let before = "# my settings\r\nmodel = \"o4\"\r\n\r\n[mcp_servers.files]\r\ncommand = \"npx\" # the files server\r\n";
        let after = set(before, "vansoncraft", &s).unwrap().unwrap();
        assert!(after.starts_with(before), "{after}");
        assert!(after[before.len()..].starts_with("\r\n[mcp_servers.vansoncraft]\r\ncommand = "), "{after:?}");
        assert!(after.ends_with("\r\nargs = [\"mcp\", \"--connect\", \"127.0.0.1:7979\"]\r\n"), "{after:?}");
        let t = parse(&after).unwrap();
        assert_eq!(get(&t, "vansoncraft").and_then(|v| v.get("command")).and_then(Value::as_str), Some(s.command));
        assert_eq!(set(&after, "vansoncraft", &s).unwrap(), None);
        assert_eq!(remove(&after, "vansoncraft").unwrap().unwrap(), before);
    }

    #[test]
    fn a_table_already_there_is_replaced_with_its_subtables_and_the_rest_kept() {
        let a = args();
        let s = Server { command: "/opt/vansoncraft/bin/vansoncraft-cli", args: &a };
        let before =
            "[mcp_servers.vansoncraft]\ncommand = \"old\"\n\n[mcp_servers.vansoncraft.env]\nX = \"1\"\n\n# next\n[profiles.fast]\nmodel = \"x\"\n";
        let after = set(before, "vansoncraft", &s).unwrap().unwrap();
        assert!(after.starts_with("[mcp_servers.vansoncraft]\ncommand = \"/opt/vansoncraft/bin/vansoncraft-cli\"\n"), "{after}");
        assert!(after.ends_with("\n\n# next\n[profiles.fast]\nmodel = \"x\"\n"), "{after}");
        assert!(!after.contains("X = "), "its env table went with it");
        let removed = remove(&after, "vansoncraft").unwrap().unwrap();
        assert_eq!(removed, "\n# next\n[profiles.fast]\nmodel = \"x\"\n");
    }

    #[test]
    fn quotes_in_comments_and_one_line_strings_open_no_string() {
        let a = args();
        let s = Server { command: "x", args: &a };
        let before = "[mcp_servers.vansoncraft]\ncommand = \"old\" # don't use '''\nargs = []\n# keep this note\n# and this\n";
        let after = set(before, "vansoncraft", &s).unwrap().unwrap();
        assert!(after.ends_with("]\n# keep this note\n# and this\n"), "{after}");
        let quoted = "title = \"a \\\" \\\"\\\"\\\" b\"\n[mcp_servers.vansoncraft]\ncommand = \"old\"\n";
        let runs = "a = [\"\"\"x\"\"\"\", '''y''''']\n[mcp_servers.vansoncraft]\ncommand = \"old\"\n";
        assert!(set(runs, "vansoncraft", &s).unwrap().unwrap().starts_with("a = ["), "a closing run of four or five quotes closes the string");
        assert!(set(quoted, "vansoncraft", &s).unwrap().unwrap().starts_with("title = "));
    }

    #[test]
    fn other_forms_and_broken_files_are_refused() {
        let a = args();
        let s = Server { command: "x", args: &a };
        assert!(set("mcp_servers = { vansoncraft = { command = \"x\" } }\n", "vansoncraft", &s).unwrap_err().contains("by hand"));
        assert!(set("[mcp_servers\n", "vansoncraft", &s).unwrap_err().contains("not valid TOML"));
        assert_eq!(remove("model = 1\n", "vansoncraft").unwrap(), None);
        assert!(set("", "vansoncraft", &s).unwrap().unwrap().starts_with("[mcp_servers.vansoncraft]\n"));
        // A header inside a multi-line string is text, not a table.
        let tricky = "note = \"\"\"\n[mcp_servers.vansoncraft]\n\"\"\"\n";
        let after = set(tricky, "vansoncraft", &s).unwrap().unwrap();
        assert!(after.starts_with(tricky));
    }
}
