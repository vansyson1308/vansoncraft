//! Edit a client's JSON settings file as text (VC-04).
//!
//! Read into a map and written back, a settings file comes out in `serde_json`'s own layout: keys
//! in another order, no byte-order mark, `\n` line ends and two-space indents. The file is the
//! user's and the client's, so VansonCraft changes only its own member. [`set`] replaces the value
//! of one member, or adds the member after the last one of its object; [`remove`] takes one member
//! out with the comma that joined it. Every other byte stays as it was: a member added to an object
//! that has others, then removed, leaves the file as it was. An object that held only that member
//! is left empty, written `{}`, and one made to hold it stays. Both check what
//! they made: read as JSON, it is the file as it was with only that member changed, or they return
//! an error and nothing is written.

use serde_json::{Map, Value};

/// The deepest nesting read (`serde_json`'s own limit; the file is untrusted).
const MAX_DEPTH: usize = 128;

/// A value's place in the text (`start..end`, in bytes), with an object's members.
struct Span {
    start: usize,
    end: usize,
    members: Option<Vec<Member>>,
}

/// One member of an object: its key, where the key's opening quote is, and its value.
struct Member {
    key: String,
    start: usize,
    value: Span,
}

/// The layout of a settings file: what [`set`] writes new text in.
struct Layout {
    newline: &'static str,
    /// One level of indentation (`"  "`, four spaces, a tab).
    unit: String,
}

/// A JSON file split into its byte-order mark (kept as it was) and its text.
struct File<'a> {
    bom: &'a str,
    body: &'a str,
}

fn split(text: &str) -> File<'_> {
    match text.strip_prefix('\u{feff}') {
        Some(body) => File { bom: "\u{feff}", body },
        None => File { bom: "", body: text },
    }
}

/// `text` read as a JSON object, the way a client reads it (an empty file is an empty object).
pub fn parse(text: &str) -> Result<Value, String> {
    let body = split(text).body;
    if body.trim().is_empty() {
        return Ok(Value::Object(Map::new()));
    }
    let v: Value = serde_json::from_str(body).map_err(|e| format!("it is not valid JSON ({e})"))?;
    if !v.is_object() {
        return Err("it does not hold a JSON object".into());
    }
    Ok(v)
}

/// The value at `path` (object keys) in `v`.
pub fn get<'v>(v: &'v Value, path: &[&str]) -> Option<&'v Value> {
    path.iter().try_fold(v, |v, k| v.get(*k))
}

/// `text` with the member at `path` (object keys, outermost first) set to `value`, objects on the
/// way made where missing; `Ok(None)` when it already has that value. An error, and nothing to
/// write, when `text` isn't a JSON object, an object on the way isn't one, or a key on the way is
/// given twice (which member a client reads is then unclear).
pub fn set(text: &str, path: &[&str], value: &Value) -> Result<Option<String>, String> {
    let Some((last, outer)) = path.split_last() else { return Err("no key to set".into()) };
    let file = split(text);
    if file.body.trim().is_empty() {
        // A blank file is an empty object: write one to put the member in.
        return set(&format!("{}{{\n}}\n", file.bom), path, value);
    }
    let before = parse(text)?;
    if get(&before, path) == Some(value) {
        return Ok(None);
    }
    let layout = layout(file.body);
    let root = scan_root(file.body)?;
    let mut obj = &root;
    let mut place = vec![];
    for (n, key) in outer.iter().enumerate() {
        place.push(*key);
        match member(obj, key, &place)? {
            Some(m) if m.value.members.is_some() => obj = &m.value,
            Some(_) => return Err(format!("its `{}` is not a JSON object", place.join("."))),
            None => {
                // The rest of the path is made as one new member holding `value`.
                let nested = path.get(n + 1..).unwrap_or_default().iter().rev().fold(value.clone(), |v, k| {
                    let mut m = Map::new();
                    m.insert((*k).to_string(), v);
                    Value::Object(m)
                });
                let edited = insert(file.body, obj, key, &nested, &layout)?;
                return checked(&before, file.bom, edited, path, Some(value));
            }
        }
    }
    let edited = match member(obj, last, path)? {
        Some(m) => {
            let indent = line_indent(file.body, m.start);
            let mut out = String::with_capacity(file.body.len() + 256);
            out.push_str(file.body.get(..m.value.start).unwrap_or_default());
            out.push_str(&format_value(value, &layout, indent, multi_line(file.body, obj)));
            out.push_str(file.body.get(m.value.end..).unwrap_or_default());
            out
        }
        None => insert(file.body, obj, last, value, &layout)?,
    };
    checked(&before, file.bom, edited, path, Some(value))
}

/// `text` without the member at `path`; `Ok(None)` when it has none. The same errors as [`set`].
pub fn remove(text: &str, path: &[&str]) -> Result<Option<String>, String> {
    let Some((last, outer)) = path.split_last() else { return Err("no key to remove".into()) };
    let before = parse(text)?;
    if get(&before, path).is_none() {
        return Ok(None);
    }
    let file = split(text);
    let root = scan_root(file.body)?;
    let mut obj = &root;
    let mut place = vec![];
    for key in outer {
        place.push(*key);
        match member(obj, key, &place)? {
            Some(m) if m.value.members.is_some() => obj = &m.value,
            _ => return Ok(None),
        }
    }
    let members = obj.members.as_deref().unwrap_or_default();
    let Some(i) = index_of(members, last, path)? else { return Ok(None) };
    let range = match (members.get(i), members.get(i + 1), i.checked_sub(1).and_then(|p| members.get(p))) {
        // Up to the next member's key: the next member takes this one's place and leading space.
        (Some(m), Some(next), _) => m.start..next.start,
        // The last of several: from the end of the one before, with the comma that joined them.
        (Some(m), None, Some(prev)) => prev.value.end..m.value.end,
        // The only member: the object is left empty.
        (Some(_), None, None) => obj.start + 1..obj.end.saturating_sub(1),
        (None, ..) => return Ok(None),
    };
    let mut out = String::with_capacity(file.body.len());
    out.push_str(file.body.get(..range.start).unwrap_or_default());
    out.push_str(file.body.get(range.end..).unwrap_or_default());
    checked(&before, file.bom, out, path, None)
}

/// `edited` (the text after the byte-order mark) with the mark put back, once it reads as `before`
/// with `path` set to `value` (or removed, for `None`) and nothing else changed.
fn checked(before: &Value, bom: &str, edited: String, path: &[&str], value: Option<&Value>) -> Result<Option<String>, String> {
    let mut expected = before.clone();
    apply(&mut expected, path, value);
    let after: Value =
        serde_json::from_str(&edited).map_err(|e| format!("the edited settings would not be valid JSON ({e}): nothing was changed"))?;
    if after != expected {
        return Err("the edited settings would not be the settings as they were with only VansonCraft's entry changed: nothing was changed".into());
    }
    Ok(Some(format!("{bom}{edited}")))
}

/// `v` with `path` set to `value`, or removed for `None`.
fn apply(v: &mut Value, path: &[&str], value: Option<&Value>) {
    let Some((last, outer)) = path.split_last() else { return };
    let mut at = v;
    for key in outer {
        let Some(obj) = at.as_object_mut() else { return };
        at = obj.entry((*key).to_string()).or_insert_with(|| Value::Object(Map::new()));
    }
    let Some(obj) = at.as_object_mut() else { return };
    match value {
        Some(v) => {
            obj.insert((*last).to_string(), v.clone());
        }
        None => {
            obj.remove(*last);
        }
    }
}

/// The member `key` of object `obj`, if it has one; an error when it has two.
fn member<'s>(obj: &'s Span, key: &str, place: &[&str]) -> Result<Option<&'s Member>, String> {
    let members = obj.members.as_deref().unwrap_or_default();
    Ok(index_of(members, key, place)?.and_then(|i| members.get(i)))
}

fn index_of(members: &[Member], key: &str, place: &[&str]) -> Result<Option<usize>, String> {
    let mut found = members.iter().enumerate().filter(|(_, m)| m.key == key).map(|(i, _)| i);
    let first = found.next();
    if found.next().is_some() {
        return Err(format!("it gives `{}` twice: remove one by hand, then try again (nothing was changed)", place.join(".")));
    }
    Ok(first)
}

/// `body` with member `key: value` added to object `obj`, after its last member.
fn insert(body: &str, obj: &Span, key: &str, value: &Value, layout: &Layout) -> Result<String, String> {
    let key_text = serde_json::to_string(key).map_err(|e| e.to_string())?;
    let members = obj.members.as_deref().unwrap_or_default();
    let many_lines = multi_line(body, obj);
    let (at, until, text) = match members.last() {
        Some(last) => {
            let indent = line_indent(body, last.start);
            let sep = separator(body, last);
            let gap = if many_lines {
                format!("{}{indent}", layout.newline)
            } else {
                // On one line: the space the file puts after a comma, if any.
                members
                    .get(1)
                    .and_then(|second| body.get(members.first().map_or(0, |f| f.value.end)..second.start))
                    .map_or(String::new(), |between| between.trim_start_matches(|c: char| c != ',').trim_start_matches(',').to_string())
            };
            (last.value.end, last.value.end, format!(",{gap}{key_text}{sep}{}", format_value(value, layout, indent, many_lines)))
        }
        None if many_lines || layout_is_multi_line(body) => {
            let outer = line_indent(body, obj.start);
            let indent = format!("{outer}{}", layout.unit);
            let nl = layout.newline;
            (obj.start + 1, obj.end.saturating_sub(1), format!("{nl}{indent}{key_text}: {}{nl}{outer}", format_value(value, layout, &indent, true)))
        }
        None => (obj.start + 1, obj.end.saturating_sub(1), format!("{key_text}:{}", format_value(value, layout, "", false))),
    };
    let mut out = String::with_capacity(body.len() + text.len());
    out.push_str(body.get(..at).ok_or("the settings changed while being read")?);
    out.push_str(&text);
    out.push_str(body.get(until..).ok_or("the settings changed while being read")?);
    Ok(out)
}

/// What the file writes between member `m`'s key and its value (`": "`, `":"`).
fn separator<'b>(body: &'b str, m: &Member) -> &'b str {
    let key_end = m.start + serde_json::to_string(&m.key).map_or(0, |k| k.len());
    // The key may be written with escapes, so look for its closing quote instead.
    let after_key = body.get(m.start + 1..m.value.start).and_then(|s| closing_quote(s).map(|q| m.start + 1 + q + 1)).unwrap_or(key_end);
    body.get(after_key..m.value.start).filter(|s| s.trim() == ":").unwrap_or(": ")
}

/// The index of the quote that ends the string `s` starts inside of.
fn closing_quote(s: &str) -> Option<usize> {
    let b = s.as_bytes();
    let mut i = 0;
    while let Some(c) = b.get(i) {
        match c {
            b'\\' => i += 2,
            b'"' => return Some(i),
            _ => i += 1,
        }
    }
    None
}

/// `value` as JSON text for a member whose line starts with `indent`: pretty, in the file's
/// indentation and line ends, or on one line.
fn format_value(value: &Value, layout: &Layout, indent: &str, many_lines: bool) -> String {
    if !many_lines {
        return serde_json::to_string(value).unwrap_or_default();
    }
    let mut buf = Vec::new();
    let mut ser = serde_json::Serializer::with_formatter(&mut buf, serde_json::ser::PrettyFormatter::with_indent(layout.unit.as_bytes()));
    if serde::Serialize::serialize(value, &mut ser).is_err() {
        return serde_json::to_string(value).unwrap_or_default();
    }
    String::from_utf8(buf).unwrap_or_default().replace('\n', &format!("{}{indent}", layout.newline))
}

/// Whether object `obj` has its members on lines of their own.
fn multi_line(body: &str, obj: &Span) -> bool {
    let first = obj.members.as_deref().and_then(<[Member]>::first).map_or(obj.end, |m| m.start);
    body.get(obj.start..first).is_some_and(|s| s.contains('\n'))
}

/// Whether the file is laid out over several lines (not minified).
fn layout_is_multi_line(body: &str) -> bool {
    body.trim().contains('\n')
}

/// The spaces and tabs that start the line `pos` is on.
fn line_indent(body: &str, pos: usize) -> &str {
    let start = body.get(..pos).and_then(|s| s.rfind('\n')).map_or(0, |n| n + 1);
    let line = body.get(start..pos).unwrap_or_default();
    let n = line.len() - line.trim_start_matches([' ', '\t']).len();
    line.get(..n).unwrap_or_default()
}

/// The file's line ends and indentation: those of its first indented line.
fn layout(body: &str) -> Layout {
    let newline = if body.contains("\r\n") { "\r\n" } else { "\n" };
    let unit = body
        .lines()
        .skip(1)
        .map(|l| l.get(..l.len() - l.trim_start_matches([' ', '\t']).len()).unwrap_or_default())
        .find(|indent| !indent.is_empty())
        .map_or_else(|| "  ".to_string(), str::to_string);
    Layout { newline, unit }
}

/// The spans of the object `body` holds (an empty file is an empty object at its end).
fn scan_root(body: &str) -> Result<Span, String> {
    if body.trim().is_empty() {
        return Err("the settings file is empty".into());
    }
    let mut s = Scanner { b: body.as_bytes(), i: 0 };
    let root = s.value(0)?;
    if root.members.is_none() {
        return Err("it does not hold a JSON object".into());
    }
    Ok(root)
}

/// Reads the spans of text that `serde_json` has already read as JSON: anything else is an error,
/// never a panic.
struct Scanner<'a> {
    b: &'a [u8],
    i: usize,
}

const BAD: &str = "it is not valid JSON";

impl Scanner<'_> {
    fn peek(&self) -> Option<u8> {
        self.b.get(self.i).copied()
    }

    fn space(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\t' | b'\n' | b'\r')) {
            self.i += 1;
        }
    }

    fn expect(&mut self, c: u8) -> Result<(), String> {
        self.space();
        if self.peek() != Some(c) {
            return Err(BAD.into());
        }
        self.i += 1;
        Ok(())
    }

    fn value(&mut self, depth: usize) -> Result<Span, String> {
        if depth > MAX_DEPTH {
            return Err("it is nested too deeply".into());
        }
        self.space();
        let start = self.i;
        match self.peek() {
            Some(b'{') => {
                self.i += 1;
                let mut members = vec![];
                self.space();
                if self.peek() == Some(b'}') {
                    self.i += 1;
                    return Ok(Span { start, end: self.i, members: Some(members) });
                }
                loop {
                    self.space();
                    let key_start = self.i;
                    let key = self.string()?;
                    self.expect(b':')?;
                    let value = self.value(depth + 1)?;
                    members.push(Member { key, start: key_start, value });
                    self.space();
                    match self.peek() {
                        Some(b',') => self.i += 1,
                        Some(b'}') => {
                            self.i += 1;
                            break;
                        }
                        _ => return Err(BAD.into()),
                    }
                }
                Ok(Span { start, end: self.i, members: Some(members) })
            }
            Some(b'[') => {
                self.i += 1;
                self.space();
                if self.peek() == Some(b']') {
                    self.i += 1;
                    return Ok(Span { start, end: self.i, members: None });
                }
                loop {
                    self.value(depth + 1)?;
                    self.space();
                    match self.peek() {
                        Some(b',') => self.i += 1,
                        Some(b']') => {
                            self.i += 1;
                            break;
                        }
                        _ => return Err(BAD.into()),
                    }
                }
                Ok(Span { start, end: self.i, members: None })
            }
            Some(b'"') => {
                self.string()?;
                Ok(Span { start, end: self.i, members: None })
            }
            Some(_) => {
                while self.peek().is_some_and(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'+' | b'.')) {
                    self.i += 1;
                }
                if self.i == start {
                    return Err(BAD.into());
                }
                Ok(Span { start, end: self.i, members: None })
            }
            None => Err(BAD.into()),
        }
    }

    /// A string, decoded.
    fn string(&mut self) -> Result<String, String> {
        let start = self.i;
        if self.peek() != Some(b'"') {
            return Err(BAD.into());
        }
        self.i += 1;
        loop {
            match self.peek() {
                Some(b'\\') => self.i += 2,
                Some(b'"') => {
                    self.i += 1;
                    break;
                }
                Some(_) => self.i += 1,
                None => return Err(BAD.into()),
            }
        }
        let raw = self.b.get(start..self.i).ok_or(BAD)?;
        serde_json::from_slice(raw).map_err(|_| BAD.into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const PATH: [&str; 2] = ["mcpServers", "vansoncraft"];

    fn entry() -> Value {
        json!({"command": "C:\\Programs\\VansonCraft\\vansoncraft-cli.exe", "args": ["mcp", "--connect", "127.0.0.1:7979"]})
    }

    #[test]
    fn a_file_keeps_its_byte_order_mark_line_ends_indent_and_key_order() {
        let before = "\u{feff}{\r\n    \"zeta\": 1,\r\n    \"mcpServers\": {\r\n        \"files\": {\"command\": \"npx\"}\r\n    },\r\n    \"alpha\": [1, 2]\r\n}\r\n";
        let after = set(before, &PATH, &entry()).unwrap().unwrap();
        assert!(after.starts_with('\u{feff}'));
        assert!(!after.replace("\r\n", "").contains('\n'), "CRLF only: {after:?}");
        // Everything before VansonCraft's member is as it was, and so is everything after it.
        let at = after.find(",\r\n        \"vansoncraft\"").unwrap();
        assert_eq!(&after[..at], &before[..at]);
        assert!(after.ends_with("\r\n    },\r\n    \"alpha\": [1, 2]\r\n}\r\n"));
        assert!(after.contains("\r\n        \"vansoncraft\": {\r\n            \"args\": [\r\n                \"mcp\","), "{after}");
        // zeta before mcpServers before alpha, as the file had them.
        let (z, m, a) = (after.find("zeta").unwrap(), after.find("mcpServers").unwrap(), after.find("alpha").unwrap());
        assert!(z < m && m < a);
        assert_eq!(remove(&after, &PATH).unwrap().unwrap(), before, "removed again: the file as it was, byte for byte");
    }

    #[test]
    fn an_entry_already_there_is_replaced_in_place_and_the_same_entry_changes_nothing() {
        let before = "{\n  \"mcpServers\": {\n    \"vansoncraft\": {\"command\": \"old\"},\n    \"files\": {}\n  }\n}";
        let after = set(before, &PATH, &entry()).unwrap().unwrap();
        assert!(after.find("vansoncraft").unwrap() < after.find("files").unwrap(), "kept its place: {after}");
        assert!(after.ends_with("\"files\": {}\n  }\n}"));
        assert_eq!(set(&after, &PATH, &entry()).unwrap(), None);
        let removed = remove(&after, &PATH).unwrap().unwrap();
        assert_eq!(removed, "{\n  \"mcpServers\": {\n    \"files\": {}\n  }\n}");
        assert_eq!(remove(&removed, &PATH).unwrap(), None);
    }

    #[test]
    fn missing_objects_are_made_and_empty_ones_filled() {
        let made = set("{\n  \"theme\": \"dark\"\n}\n", &PATH, &entry()).unwrap().unwrap();
        assert_eq!(parse(&made).unwrap(), json!({"theme": "dark", "mcpServers": {"vansoncraft": entry()}}));
        assert!(
            made.starts_with("{\n  \"theme\": \"dark\",\n  \"mcpServers\": {\n    \"vansoncraft\": {\n      \"args\": [\n        \"mcp\","),
            "{made}"
        );
        let filled = set("{\n  \"mcpServers\": {}\n}", &PATH, &entry()).unwrap().unwrap();
        assert!(filled.starts_with("{\n  \"mcpServers\": {\n    \"vansoncraft\": {"), "{filled}");
        assert_eq!(remove(&filled, &PATH).unwrap().unwrap(), "{\n  \"mcpServers\": {}\n}");
        let minified = set(r#"{"a":1,"mcpServers":{"x":{}}}"#, &PATH, &entry()).unwrap().unwrap();
        assert!(!minified.contains('\n'), "a minified file stays on one line: {minified}");
        assert_eq!(remove(&minified, &PATH).unwrap().unwrap(), r#"{"a":1,"mcpServers":{"x":{}}}"#);
        assert_eq!(parse(&set("{}", &PATH, &entry()).unwrap().unwrap()).unwrap(), json!({"mcpServers": {"vansoncraft": entry()}}));
    }

    #[test]
    fn a_file_it_cannot_edit_safely_is_refused() {
        assert!(set("{ not json", &PATH, &entry()).unwrap_err().contains("not valid JSON"));
        assert!(set("[1]", &PATH, &entry()).is_err());
        assert!(set(r#"{"mcpServers": []}"#, &PATH, &entry()).unwrap_err().contains("not a JSON object"));
        let twice = r#"{"mcpServers": {"vansoncraft": {}, "vansoncraft": {"command": "x"}}}"#;
        assert!(set(twice, &PATH, &entry()).unwrap_err().contains("twice"));
        assert!(remove(twice, &PATH).unwrap_err().contains("twice"));
        let deep = format!("{}{}", "[".repeat(200), "]".repeat(200));
        assert!(set(&format!("{{\"a\": {deep}}}"), &PATH, &entry()).is_err());
    }

    #[test]
    fn keys_written_with_escapes_are_found() {
        let before = "{\"mcpServers\": {\"vanson\\u0063raft\": {\"command\": \"old\"}}}";
        let after = set(before, &PATH, &entry()).unwrap().unwrap();
        assert_eq!(get(&parse(&after).unwrap(), &PATH), Some(&entry()));
        assert!(after.contains("\"vanson\\u0063raft\""), "the key is left as written: {after}");
    }
}
