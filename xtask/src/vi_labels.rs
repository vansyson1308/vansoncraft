//! The Vietnamese labels of the commands, for the MCP server's `find_command` (VC-14).
//!
//! Source: `crates/ui-egui/src/i18n/vi.tsv` (`context<TAB>english<TAB>vietnamese`; an empty
//! context is a plain UI string, the way the desktop app translates command labels and menu
//! names). Output: `crates/mcp/src/vi_labels.tsv` (mcp must not depend on ui-egui), the plain rows
//! whose English is a command label or menu name, as `english<TAB>vietnamese`, sorted.
//!
//! The labels come from the sources that define commands: the desktop `UI_COMMANDS` table (parsed
//! by [`super::ui_commands`]), the `cmd!` definitions and other command specs of
//! `crates/engine/src/cmd*` (a string that follows a command id, and the menu path array after
//! it; `concat!` of literals and macro variables is expanded) and the MCP server's host commands.
//! The MCP test `every_label_the_app_translates_has_its_vietnamese` checks the result against
//! the live catalogue.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};

pub const SOURCE: &str = "crates/ui-egui/src/i18n/vi.tsv";
pub const OUTPUT: &str = "crates/mcp/src/vi_labels.tsv";

/// The files that define engine and host commands.
const ENGINE_FILE: &str = "crates/engine/src/cmd.rs";
const ENGINE_DIR: &str = "crates/engine/src/cmd";
const HOST_FILE: &str = "crates/mcp/src/headless.rs";

/// Most strings one `concat!` may stand for (its macro variables each stand for any string of
/// the file).
const MAX_EXPANSION: usize = 100_000;

/// The output file, given the UI command labels.
pub fn generate(root: &Path, ui_labels: &[String]) -> Result<String, String> {
    let mut labels: BTreeSet<String> = ui_labels.iter().cloned().collect();
    let mut files = vec![root.join(ENGINE_FILE), root.join(HOST_FILE)];
    rust_files(&root.join(ENGINE_DIR), &mut files)?;
    for f in &files {
        let src = std::fs::read_to_string(f).map_err(|e| format!("{}: {e}", f.display()))?;
        let tokens = lex(&src).map_err(|e| format!("{}: {e}", f.display()))?;
        labels.extend(command_labels(&tokens));
    }
    let catalog = std::fs::read_to_string(root.join(SOURCE)).map_err(|e| format!("{SOURCE}: {e}"))?;
    let plain = plain_rows(&catalog);
    let rows: BTreeMap<&str, &str> = labels.iter().filter_map(|en| plain.get(en.as_str()).map(|vi| (en.as_str(), vi.as_str()))).collect();
    if rows.is_empty() {
        return Err(format!("{SOURCE}: no command label has a translation"));
    }
    let mut out = String::new();
    out.push_str("# Vietnamese labels of the commands and menus, for the MCP server's find_command (VC-14).\n");
    out.push_str("# Generated from crates/ui-egui/src/i18n/vi.tsv by `cargo xtask ui-commands`: do not edit by hand.\n");
    out.push_str("# English<TAB>Vietnamese, sorted by English.\n");
    for (en, vi) in rows {
        out.push_str(en);
        out.push('\t');
        out.push_str(vi);
        out.push('\n');
    }
    Ok(out)
}

/// Every `.rs` file below `dir`, sorted.
fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
    let mut entries: Vec<PathBuf> =
        std::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?.filter_map(|e| e.ok().map(|e| e.path())).collect();
    entries.sort();
    for p in entries {
        if p.is_dir() {
            rust_files(&p, out)?;
        } else if p.extension().is_some_and(|e| e == "rs") {
            out.push(p);
        }
    }
    Ok(())
}

/// The plain (context-free) rows of a catalogue, as the app reads them: unescaped, the last of
/// equal sources winning. Rows whose text holds a tab or a line break are left out (the output
/// is one row a line).
fn plain_rows(catalog: &str) -> HashMap<String, String> {
    let mut out = HashMap::new();
    for line in catalog.lines() {
        if line.trim().is_empty() || line.starts_with('#') {
            continue;
        }
        let mut cols = line.split('\t');
        if let (Some(""), Some(en), Some(vi), None) = (cols.next(), cols.next(), cols.next(), cols.next())
            && !en.is_empty()
            && !vi.is_empty()
        {
            let (en, vi) = (unescape(en), unescape(vi));
            if !en.contains(['\t', '\n', '\r']) && !vi.contains(['\t', '\n', '\r']) {
                out.insert(en, vi);
            }
        }
    }
    out
}

/// A catalogue cell's escapes (`\n`, `\t`, `\\`), as `crates/ui-egui/src/i18n/catalog.rs` reads them.
fn unescape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut it = s.chars();
    while let Some(c) = it.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match it.next() {
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some('\\') => out.push('\\'),
            Some(o) => {
                out.push('\\');
                out.push(o);
            }
            None => out.push('\\'),
        }
    }
    out
}

// ---------- Rust tokens ----------

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    /// A string literal, its escapes decoded.
    Str(String),
    /// An identifier, keyword or number.
    Word(String),
    /// `$name` in a macro.
    Var,
    Punct(char),
}

/// The tokens of Rust source, comments left out; character literals and lifetimes are skipped.
fn lex(src: &str) -> Result<Vec<Tok>, String> {
    let chars: Vec<char> = src.chars().collect();
    let mut out = vec![];
    let mut i = 0;
    while let Some(&c) = chars.get(i) {
        let next = chars.get(i + 1).copied();
        if c.is_whitespace() {
            i += 1;
        } else if c == '/' && next == Some('/') {
            while chars.get(i).is_some_and(|&c| c != '\n') {
                i += 1;
            }
        } else if c == '/' && next == Some('*') {
            i = skip_block_comment(&chars, i)?;
        } else if c == '"' {
            let (s, end) = string(&chars, i + 1)?;
            out.push(Tok::Str(s));
            i = end;
        } else if let Some((s, end)) = raw_string(&chars, i) {
            out.push(Tok::Str(s));
            i = end;
        } else if c == 'b' && next == Some('"') {
            // A byte string: no label.
            let (_, end) = string(&chars, i + 2)?;
            i = end;
        } else if c == '\'' {
            i = skip_char_or_lifetime(&chars, i);
        } else if c == '$' && next.is_some_and(|n| n.is_alphabetic() || n == '_') {
            i += 1;
            while chars.get(i).is_some_and(|&c| c.is_alphanumeric() || c == '_') {
                i += 1;
            }
            out.push(Tok::Var);
        } else if c.is_alphanumeric() || c == '_' {
            let start = i;
            while chars.get(i).is_some_and(|&c| c.is_alphanumeric() || c == '_') {
                i += 1;
            }
            out.push(Tok::Word(chars[start..i].iter().collect()));
        } else {
            out.push(Tok::Punct(c));
            i += 1;
        }
    }
    Ok(out)
}

fn skip_block_comment(chars: &[char], mut i: usize) -> Result<usize, String> {
    let mut depth = 0usize;
    while i < chars.len() {
        match (chars[i], chars.get(i + 1).copied()) {
            ('/', Some('*')) => {
                depth += 1;
                i += 2;
            }
            ('*', Some('/')) => {
                depth -= 1;
                i += 2;
                if depth == 0 {
                    return Ok(i);
                }
            }
            _ => i += 1,
        }
    }
    Err("unclosed block comment".into())
}

/// A string literal's text from `i` (after its `"`) and the index after its closing `"`.
fn string(chars: &[char], mut i: usize) -> Result<(String, usize), String> {
    let mut out = String::new();
    while let Some(&c) = chars.get(i) {
        i += 1;
        match c {
            '"' => return Ok((out, i)),
            '\\' => {
                let e = chars.get(i).copied().ok_or("trailing escape")?;
                i += 1;
                match e {
                    'n' => out.push('\n'),
                    'r' => out.push('\r'),
                    't' => out.push('\t'),
                    '0' => out.push('\0'),
                    '\\' | '"' | '\'' => out.push(e),
                    'x' => {
                        let hex: String = chars.get(i..i + 2).ok_or("short \\x escape")?.iter().collect();
                        out.push(char::from(u8::from_str_radix(&hex, 16).map_err(|e| format!("\\x{hex}: {e}"))?));
                        i += 2;
                    }
                    'u' => {
                        let close = (i..chars.len()).find(|&j| chars[j] == '}').ok_or("unclosed \\u escape")?;
                        let hex: String = chars.get(i + 1..close).ok_or("bad \\u escape")?.iter().collect();
                        let code = u32::from_str_radix(&hex, 16).map_err(|e| format!("\\u{{{hex}}}: {e}"))?;
                        out.push(char::from_u32(code).ok_or_else(|| format!("\\u{{{hex}}} is no character"))?);
                        i = close + 1;
                    }
                    // A line continuation: the line break and the next line's indent are no text.
                    '\n' | '\r' => {
                        while chars.get(i).is_some_and(|c| c.is_whitespace()) {
                            i += 1;
                        }
                    }
                    other => return Err(format!("unknown escape \\{other}")),
                }
            }
            c => out.push(c),
        }
    }
    Err("unclosed string".into())
}

/// `r"…"`, `r#"…"#`, `br"…"` from `i`: its text and the index after it.
fn raw_string(chars: &[char], i: usize) -> Option<(String, usize)> {
    // Not the end of a longer identifier (`for` is no raw string).
    if i > 0 && chars.get(i - 1).is_some_and(|&p| p.is_alphanumeric() || p == '_') {
        return None;
    }
    let mut j = i;
    if chars.get(j) == Some(&'b') {
        j += 1;
    }
    if chars.get(j) != Some(&'r') {
        return None;
    }
    j += 1;
    let hashes = chars[j.min(chars.len())..].iter().take_while(|&&c| c == '#').count();
    j += hashes;
    if chars.get(j) != Some(&'"') {
        return None;
    }
    j += 1;
    let start = j;
    while j < chars.len() {
        if chars[j] == '"' && chars.get(j + 1..j + 1 + hashes).is_some_and(|h| h.iter().all(|&c| c == '#')) {
            return Some((chars[start..j].iter().collect(), j + 1 + hashes));
        }
        j += 1;
    }
    None
}

/// Past a character literal (`'a'`, `'\''`, `'\u{2026}'`), or past the `'` of a lifetime.
fn skip_char_or_lifetime(chars: &[char], i: usize) -> usize {
    match (chars.get(i + 1), chars.get(i + 2)) {
        (Some('\\'), _) => (i + 2..chars.len()).find(|&j| chars[j] == '\'' && j > i + 2).map_or(chars.len(), |j| j + 1),
        (Some(_), Some('\'')) => i + 3,
        _ => i + 1,
    }
}

// ---------- command labels ----------

/// Does `s` look like a command id (`object.group`, `addon.pathtools.cornerSet`)?
fn is_command_id(s: &str) -> bool {
    let mut parts = s.split('.');
    let first_ok = parts.next().is_some_and(|p| p.starts_with(|c: char| c.is_ascii_lowercase()) && p.chars().all(|c| c.is_ascii_alphanumeric()));
    let mut rest = 0;
    let rest_ok = parts.all(|p| {
        rest += 1;
        !p.is_empty() && p.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    });
    first_ok && rest_ok && rest > 0
}

/// The strings an expression at `i` may be: a literal, or a `concat!` of literals and macro
/// variables (each variable any string literal of the file). With the index after it.
fn strings_at(tokens: &[Tok], i: usize, literals: &[String]) -> Option<(Vec<String>, usize)> {
    match tokens.get(i)? {
        Tok::Str(s) => Some((vec![s.clone()], i + 1)),
        Tok::Word(w) if w == "concat" && tokens.get(i + 1) == Some(&Tok::Punct('!')) && tokens.get(i + 2) == Some(&Tok::Punct('(')) => {
            let mut values = vec![String::new()];
            let mut j = i + 3;
            loop {
                let piece: Vec<String> = match tokens.get(j)? {
                    Tok::Punct(')') => return Some((values, j + 1)),
                    Tok::Punct(',') => {
                        j += 1;
                        continue;
                    }
                    Tok::Str(s) => vec![s.clone()],
                    Tok::Var => literals.to_vec(),
                    _ => return None,
                };
                if values.len().saturating_mul(piece.len()) > MAX_EXPANSION {
                    return None;
                }
                values = values.iter().flat_map(|v| piece.iter().map(move |p| format!("{v}{p}"))).collect();
                j += 1;
            }
        }
        _ => None,
    }
}

/// The labels and menu names of the command specs in `tokens`: the string after a command id
/// (`"object.group", "Group"`), and the strings of a menu array right after it (`, ["Object"]`
/// or `, &["Window", "Type", $menu]`).
fn command_labels(tokens: &[Tok]) -> BTreeSet<String> {
    let literals: Vec<String> = tokens.iter().filter_map(|t| if let Tok::Str(s) = t { Some(s.clone()) } else { None }).collect();
    let mut out = BTreeSet::new();
    for i in 0..tokens.len() {
        let Some((ids, after_id)) = strings_at(tokens, i, &literals) else { continue };
        if !ids.iter().any(|id| is_command_id(id)) || tokens.get(after_id) != Some(&Tok::Punct(',')) {
            continue;
        }
        let Some((labels, after_label)) = strings_at(tokens, after_id + 1, &literals) else { continue };
        out.extend(labels);
        let mut j = after_label;
        if tokens.get(j) != Some(&Tok::Punct(',')) {
            continue;
        }
        j += 1;
        if tokens.get(j) == Some(&Tok::Punct('&')) {
            j += 1;
        }
        if tokens.get(j) != Some(&Tok::Punct('[')) {
            continue;
        }
        let mut menu = vec![];
        for t in tokens.iter().skip(j + 1) {
            match t {
                Tok::Punct(']') => {
                    out.extend(menu.drain(..));
                    break;
                }
                Tok::Punct(',') => {}
                Tok::Str(s) => menu.push(s.clone()),
                Tok::Var => menu.extend(literals.iter().cloned()),
                _ => break,
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_follow_command_ids() {
        let src = r##"
            cmd!("object.group", "Group", ["Object"], Some("Cmd+G"), "{}", has_doc, group),
            cmd!(query "effect.list", "Effects", [], None, r#"{ids?}"#, always, list),
            ("file.save", "Save\u{2026}", "{…}"),
            let c = '"'; let l: &'static str = "not.an id"; // "object.x", "Comment"
            /* "object.y", "Block" */
            json!({"id": "object.z"}), "x"
        "##;
        let got = command_labels(&lex(src).unwrap());
        let want: BTreeSet<String> = ["Group", "Object", "Effects", "Save…"].map(String::from).into();
        assert_eq!(got, want);
    }

    #[test]
    fn concat_and_macro_variables_are_expanded() {
        let src = r#"
            spec(concat!($p, ".new"), concat!("New ", $what, " Style"), &["Window", "Type", $menu], "{}", new, true),
            style_cmds!(Kind::Char, "text.charStyle", "Character Styles", "Character", ""),
        "#;
        let got = command_labels(&lex(src).unwrap());
        for want in ["New Character Style", "Window", "Type", "Character Styles"] {
            assert!(got.contains(want), "{want} in {got:?}");
        }
    }

    #[test]
    fn plain_rows_are_unescaped_and_contextual_rows_left_out() {
        let rows = plain_rows("# comment\n\tGroup\tNhóm\n@msg\tGroup\tx\n\tA\\tB\tC\nctx\tObject\tY\n\tGroup\tNhóm 2\n");
        assert_eq!(rows.get("Group").map(String::as_str), Some("Nhóm 2"));
        assert!(!rows.contains_key("A\tB") && !rows.contains_key("Object"));
    }

    #[test]
    fn command_ids_look_like_ids() {
        for id in ["object.group", "addon.pathtools.cornerSet", "text.charStyle.new", "file.export.png"] {
            assert!(is_command_id(id), "{id}");
        }
        for not in ["Object", "object", "not.an id", ".new", "a..b", "Object.Group"] {
            assert!(!is_command_id(not), "{not}");
        }
    }
}
