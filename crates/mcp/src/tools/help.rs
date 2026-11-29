//! `hint` and `related` in a failed call (`PLAN.md`, batch B): what an agent can do next, and the
//! commands or tools it may have meant. They come in a JSON text block after the error's own text,
//! which stays as it was, so a client that reads only the first block sees no change.

use serde_json::{Value, json};

use crate::backend::Backend;

/// The most commands or tools `related` names.
const MAX_RELATED: usize = 3;

/// The longest name an error's help looks at: a name is an id or a tool's name, not a text.
const MAX_NAME_CHARS: usize = 120;

/// `{hint, related?}` for the error `error` of the MCP tool `tool`, or `None` when there is
/// nothing to add to the error. `related` lists commands as `{id, label, labelVi?}` and tools as
/// `{tool}`.
pub(super) fn error_help(b: &mut dyn Backend, tool: &str, error: &str) -> Option<Value> {
    if let Some(id) = quoted_after(error, "unknown command `") {
        let mut related = vec![];
        // The engine's own guess at a misspelt id comes first.
        if let Some(near) = quoted_after(error, "did you mean `") {
            related.push(json!({"id": near}));
        }
        let catalogue = b.call("engine.commands", json!({})).ok();
        if let Some(catalogue) = &catalogue {
            fill_labels(&mut related, catalogue);
            related.extend(nearest_commands(catalogue, id));
        }
        dedupe(&mut related);
        return Some(with_related(
            format!(
                "`{id}` is not a command id. `related` names the commands nearest to it; find_command {{intent}} finds one by what it does, in plain English or Vietnamese."
            ),
            related,
        ));
    }
    // An MCP tool that doesn't exist: the dispatcher's error names the tool called. A drawing tool
    // that doesn't exist (`select_tool {tool}`, `tool.select`) says "unknown tool" too, and points
    // to `ui.tool.list` itself: that error gets no help of this kind.
    if let Some(name) = quoted_after(error, "unknown tool `").filter(|name| *name == tool && !is_mcp_tool(name)) {
        let is_command = b
            .call("engine.commands", json!({}))
            .ok()
            .and_then(|c| c.as_array().map(|list| list.iter().any(|c| c.get("id").and_then(Value::as_str) == Some(name))))
            .unwrap_or(false);
        if is_command {
            return Some(with_related(
                format!("`{name}` is a command, not a tool: run it with run_command {{command: \"{name}\", params}}."),
                vec![json!({"tool": "run_command"})],
            ));
        }
        let related = nearest_tools(name).into_iter().map(|t| json!({"tool": t})).collect();
        return Some(with_related(format!("`{name}` is not a tool. tools/list lists the tools; run_command runs any command."), related));
    }
    // Before bad params: an id that names no object is often what made the params bad.
    if error.contains("no such object") {
        return Some(json!({
            "hint": "That id names no object of the active document: ids go when objects are deleted or undone, and may name others after the app restarts. doc_inspect {mode: \"summary\"}, or doc_inspect {ids}, gives the ids there are now."
        }));
    }
    if let Some(id) = quoted_after(error, "invalid parameters for `") {
        return Some(json!({
            "hint": format!("vansoncraft://command/{id} lists the params `{id}` takes and their types; command_list {{filter: \"{id}\"}} gives them too.")
        }));
    }
    // Before "not available right now": a command with no document open says so, and the way out
    // is a document.
    if error.contains("no active document") || error.contains("no document open") {
        return Some(json!({"hint": "Open a document with open_file {path}, or make one with run_command {command: \"file.new\"}."}));
    }
    if error.contains("is not available right now")
        && let Some(id) = quoted_after(error, "command `")
    {
        return Some(json!({
            "hint": format!(
                "`{id}` can't run on the document as it is now (the error says why). doc_inspect {{mode: \"summary\"}} shows the active document and the selection; find_command {{intent, enabled_only: true}} lists only what can run now."
            )
        }));
    }
    None
}

/// Is `name` one of the server's MCP tools?
fn is_mcp_tool(name: &str) -> bool {
    super::tool_definitions().iter().any(|t| t.get("name").and_then(Value::as_str) == Some(name))
}

fn with_related(hint: String, related: Vec<Value>) -> Value {
    let mut help = json!({"hint": hint});
    if !related.is_empty() {
        help["related"] = Value::Array(related);
    }
    help
}

/// The text between `` `{prefix}`` and the next backtick, when the error has it and it is a name.
fn quoted_after<'a>(error: &'a str, prefix: &str) -> Option<&'a str> {
    let start = error.find(prefix)? + prefix.len();
    let rest = error.get(start..)?;
    let name = rest.get(..rest.find('`')?)?;
    (!name.is_empty() && name.chars().count() <= MAX_NAME_CHARS).then_some(name)
}

/// The commands nearest to the id `id`, by its words (`object.flipHorizontal` → object, flip,
/// horizontal), as `find_command` finds them.
fn nearest_commands(catalogue: &Value, id: &str) -> Vec<Value> {
    let intent: String = id.chars().map(|c| if matches!(c, '.' | '_' | '-' | '/' | ':') { ' ' } else { c }).collect();
    let Ok(found) = crate::find::search(catalogue, &intent, MAX_RELATED, false) else { return vec![] };
    let Some(results) = found.get("results").and_then(Value::as_array) else { return vec![] };
    results.iter().map(command_entry).collect()
}

/// `{id, label, labelVi?}` of a command of the catalogue or of a `find_command` result.
fn command_entry(c: &Value) -> Value {
    let mut entry = json!({"id": c.get("id").cloned().unwrap_or(Value::Null)});
    if let Some(label) = c.get("label").and_then(Value::as_str).filter(|l| !l.is_empty()) {
        entry["label"] = json!(label);
        if let Some(vi) = c.get("labelVi").and_then(Value::as_str).or_else(|| crate::find::vietnamese(label)) {
            entry["labelVi"] = json!(vi);
        }
    }
    entry
}

/// The labels of the commands of `related` that the catalogue has.
fn fill_labels(related: &mut [Value], catalogue: &Value) {
    let Some(list) = catalogue.as_array() else { return };
    for r in related.iter_mut() {
        let Some(id) = r.get("id").and_then(Value::as_str) else { continue };
        if let Some(c) = list.iter().find(|c| c.get("id").and_then(Value::as_str) == Some(id)) {
            *r = command_entry(c);
        }
    }
}

/// Each command or tool once, at its first place, at most [`MAX_RELATED`].
fn dedupe(related: &mut Vec<Value>) {
    let mut seen = vec![];
    related.retain(|r| {
        let key = r.get("id").or_else(|| r.get("tool")).cloned();
        if seen.contains(&key) {
            return false;
        }
        seen.push(key);
        true
    });
    related.truncate(MAX_RELATED);
}

/// The tools nearest to `name`: those sharing a word with it (`draw_rect` → `draw_shape`), then
/// those a few letters from it (`doc_inspekt` → `doc_inspect`).
fn nearest_tools(name: &str) -> Vec<String> {
    let lower = name.to_lowercase();
    let words: Vec<&str> = lower.split(|c: char| !c.is_alphanumeric()).filter(|w| w.len() >= 3).collect();
    let tools: Vec<String> = super::tool_definitions().iter().filter_map(|t| t.get("name").and_then(Value::as_str).map(str::to_string)).collect();
    let mut scored: Vec<(usize, usize, &String)> = tools
        .iter()
        .filter_map(|t| {
            let shared = t.split('_').filter(|w| words.iter().any(|q| q.starts_with(*w) || w.starts_with(*q))).count();
            let distance = edit_distance(&lower, t);
            (shared > 0 || distance <= 2).then_some((shared, distance, t))
        })
        .collect();
    scored.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)).then(a.2.cmp(b.2)));
    scored.into_iter().take(MAX_RELATED).map(|(_, _, t)| t.clone()).collect()
}

/// The Levenshtein distance between `a` and `b` (at most [`MAX_NAME_CHARS`] letters each, so the
/// table stays small).
fn edit_distance(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().take(MAX_NAME_CHARS).collect();
    let b: Vec<char> = b.chars().take(MAX_NAME_CHARS).collect();
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.iter().enumerate() {
        let mut row = vec![i + 1; b.len() + 1];
        for (j, cb) in b.iter().enumerate() {
            let substitute = prev.get(j).copied().unwrap_or(usize::MAX).saturating_add(usize::from(ca != cb));
            let delete = prev.get(j + 1).copied().unwrap_or(usize::MAX).saturating_add(1);
            let insert = row.get(j).copied().unwrap_or(usize::MAX).saturating_add(1);
            if let Some(cell) = row.get_mut(j + 1) {
                *cell = substitute.min(delete).min(insert);
            }
        }
        prev = row;
    }
    prev.last().copied().unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_read_between_backticks() {
        assert_eq!(quoted_after("run_command: unknown command `shape.rect` (see command_list)", "unknown command `"), Some("shape.rect"));
        assert_eq!(quoted_after("unknown command `a`; did you mean `b`?", "did you mean `"), Some("b"));
        assert_eq!(quoted_after("unknown command `", "unknown command `"), None);
        assert_eq!(quoted_after("unknown command ``", "unknown command `"), None);
        assert_eq!(quoted_after(&format!("unknown command `{}`", "x".repeat(500)), "unknown command `"), None);
        assert_eq!(quoted_after("é unknown tool `ü`", "unknown tool `"), Some("ü"));
    }

    #[test]
    fn each_kind_of_error_gets_its_hint() {
        let mut b = crate::Headless::new();
        for (error, says) in [
            ("doc_inspect: no active document", "file.new"),
            ("run_command: command `shape.rectangle` is not available right now: no document open", "file.new"),
            ("run_command: command `object.group` is not available right now: nothing selected", "enabled_only"),
            ("set_paint: no such object 12", "doc_inspect"),
            ("run_command: invalid parameters for `select.set`: no such object 99", "doc_inspect"),
            ("run_command: invalid parameters for `shape.rectangle`: unknown key `widht`", "vansoncraft://command/shape.rectangle"),
            ("run_command: unknown command `shape.rect` (see command_list)", "find_command"),
        ] {
            let help = error_help(&mut b, "run_command", error).unwrap_or_else(|| panic!("no help for {error:?}"));
            assert!(help["hint"].as_str().unwrap().contains(says), "{error:?}: {help}");
        }
        let help = error_help(&mut b, "draw_rect", "unknown tool `draw_rect` (see tools/list)").unwrap();
        assert!(help["hint"].as_str().unwrap().contains("tools/list"), "{help}");
        for error in ["save_file: the disk is full", "unknown command ``", ""] {
            assert!(error_help(&mut b, "save_file", error).is_none(), "{error:?}");
        }
        // A drawing tool's own "unknown tool" is not an MCP tool's, even named as one.
        assert!(error_help(&mut b, "select_tool", "select_tool: unknown tool `select` (see ui.tool.list)").is_none());
        assert!(error_help(&mut b, "pointer_gesture", "pointer_gesture: unknown tool `pointer_gesture` (see ui.tool.list)").is_none());
    }

    #[test]
    fn edit_distance_counts_letters() {
        assert_eq!(edit_distance("doc_inspekt", "doc_inspect"), 1);
        assert_eq!(edit_distance("", "abc"), 3);
        assert_eq!(edit_distance("kitten", "sitting"), 3);
        assert_eq!(edit_distance("same", "same"), 0);
    }

    #[test]
    fn the_nearest_tools_share_a_word_or_a_spelling() {
        assert_eq!(nearest_tools("doc_inspekt").first().map(String::as_str), Some("doc_inspect"));
        assert!(nearest_tools("draw_rect").iter().any(|t| t == "draw_shape"), "{:?}", nearest_tools("draw_rect"));
        assert!(nearest_tools("zzzzzzzz").is_empty());
    }
}
