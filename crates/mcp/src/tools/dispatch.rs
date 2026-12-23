use super::definitions::{INSPECT_KEYS, SAVE_FILE_OPTIONS, tool_definitions};
use super::handlers::{
    Args, absolute_path, add_text, answer_dialog, apply_paint, draw_path, draw_shape, exec, image_result, max_side, need_ui, req_str, screenshot,
    select_ids, transform,
};
use super::{ARTBOARD_PARAMS, Backend, Map, ToolResult, Value, json, writable_format};
use crate::backend::Pinned;

/// The `menu` argument of the command listings.
pub(super) const MENU_FILTER: &str =
    "Case-insensitive substring of the menu path, its levels joined with \" > \" (e.g. \"Object\", \"Object > Path\")";

/// The `brief` argument of the command listings.
pub(super) const BRIEF: &str = "Leave out each command's params description and its schema and inputSchema (the bulk of the catalogue); run command_list with the id as filter to read them";

/// The `max_side` argument of the window captures.
pub(super) const MAX_SIDE_WINDOW: &str =
    "Window capture only: longest side of the returned image in pixels; a larger capture is scaled down to it (default: the full capture)";

/// The `traceViews` argument of the artboard renders.
pub(super) const TRACE_VIEWS: &str = "Draw Image Trace objects in the view set with imageTrace.setView (outlines, the source image…), as the app's window does; by default they draw their tracing result, as exports do";

/// `traceViews`: false when absent.
pub(super) fn trace_views(a: &Args) -> Result<bool, String> {
    match a.get("traceViews") {
        None => Ok(false),
        Some(v) => v.as_bool().ok_or_else(|| "`traceViews` must be a boolean".into()),
    }
}

/// The command catalogue narrowed by the listing tools' arguments: `filter` (or `query`) on the
/// id, label and menu path, `menu` on the menu path, `enabledOnly`, and `brief` (no `params`
/// text, `schema` or `inputSchema`: the full catalogue is too large for many clients, #2173).
fn filter_commands(all: Value, a: &Args) -> Value {
    let text = |k: &str| a.get(k).and_then(Value::as_str).map(str::to_lowercase).filter(|s| !s.is_empty());
    let needle = text("filter").or_else(|| text("query"));
    let in_menu = text("menu");
    let enabled_only = a.get("enabledOnly").and_then(Value::as_bool).unwrap_or(false);
    let brief = a.get("brief").and_then(Value::as_bool).unwrap_or(false);
    let Value::Array(list) = all else { return all };
    let menu_path = |c: &Value, sep: &str| {
        c.get("menu")
            .and_then(Value::as_array)
            .map(|m| m.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(sep))
            .unwrap_or_default()
            .to_lowercase()
    };
    let hit = |c: &Value| {
        if enabled_only && c.get("enabled").and_then(Value::as_bool) == Some(false) {
            return false;
        }
        if let Some(m) = &in_menu
            && !menu_path(c, " > ").contains(m.as_str())
        {
            return false;
        }
        let Some(n) = &needle else { return true };
        let field = |k: &str| c.get(k).and_then(Value::as_str).unwrap_or("").to_lowercase();
        field("id").contains(n.as_str()) || field("label").contains(n.as_str()) || menu_path(c, " ").contains(n.as_str())
    };
    Value::Array(
        list.into_iter()
            .filter(hit)
            .map(|mut c| {
                if brief && let Some(o) = c.as_object_mut() {
                    for key in ["params", "schema", "inputSchema"] {
                        o.remove(key);
                    }
                }
                c
            })
            .collect(),
    )
}

/// `{kind: "headless"|"remote", describe}`: where the tools act.
pub(super) fn backend_info(b: &dyn Backend) -> Value {
    let describe = b.describe();
    let kind = if describe.starts_with("remote") { "remote" } else { "headless" };
    let mut info = json!({"kind": kind, "describe": describe, "desktopWindow": kind == "remote"});
    if let Some(app) = b.app() {
        info["app"] = app;
    }
    info
}

/// A command's reply. A picture in it (`study.render`, `art.look`, `study.values {image}`) goes back
/// as an image the model can look at, not as base64 text it can't read.
fn with_picture(mut reply: Value) -> Result<ToolResult, String> {
    match reply.as_object_mut().and_then(|o| o.remove("pngBase64")) {
        Some(Value::String(encoded)) => {
            let png = vansoncraft_format::base64_decode(&encoded).ok_or("the command returned bad base64")?;
            Ok(image_result(&png, reply))
        }
        _ => Ok(ToolResult::json(&reply)),
    }
}

/// The `art.*` query that `scene_help`'s arguments ask for.
fn scene_help(a: &Args) -> Result<(&'static str, Value), String> {
    const ASKS: [(&str, &str, &str); 7] = [
        ("problem", "art.advise", "problem"),
        ("critique", "art.critique", ""),
        ("status", "art.status", ""),
        ("explore", "art.explore", "vary"),
        ("stage", "art.look", "stage"),
        ("kind", "art.capabilities", "kind"),
        ("part", "art.capabilities", "part"),
    ];
    let said = |k: &str| a.get(k).filter(|v| !v.is_null() && **v != Value::Bool(false));
    let asked: Vec<_> = ASKS.iter().filter(|q| said(q.0).is_some()).collect();
    let mut p = Map::new();
    let command = match asked.as_slice() {
        [] if said("of").is_some() => "art.look",
        [] => "art.capabilities",
        [(key, command, param)] => {
            if let (Some(v), false) = (said(key), param.is_empty()) {
                p.insert((*param).into(), v.clone());
            }
            command
        }
        many => return Err(format!("ask one thing at a time: {}", many.iter().map(|q| q.0).collect::<Vec<_>>().join(" or "))),
    };
    for k in ["of", "name"] {
        let takes = if k == "of" { matches!(command, "art.advise" | "art.look") } else { command != "art.capabilities" };
        if let Some(v) = said(k).filter(|_| takes) {
            p.insert(k.into(), v.clone());
        }
    }
    Ok((command, Value::Object(p)))
}

fn dispatch(b: &mut dyn Backend, name: &str, a: &Args) -> Result<ToolResult, String> {
    let j = |v: Value| Ok(ToolResult::json(&v));
    match name {
        "command_list" => {
            let all = b.call("engine.commands", json!({}))?;
            let mut filters = a.clone();
            if let Some(v) = filters.remove("enabled_only") {
                filters.insert("enabledOnly".into(), v);
            }
            j(filter_commands(all, &filters))
        }
        "find_command" => {
            // The arguments first: a bad one costs no catalogue.
            let (intent, limit, enabled_only) = crate::find::arguments(a)?;
            let all = b.call("engine.commands", json!({}))?;
            j(crate::find::search(&all, &intent, limit, enabled_only)?)
        }
        "command_batch" => command_batch(b, a),
        "render_preview" => render_preview(b, a),
        "ui_screenshot" => {
            let mut args = a.clone();
            args.insert("window".into(), json!(true));
            screenshot(b, &args)
        }
        "list_commands" => {
            let all = b.call("engine.commands", json!({}))?;
            let list = filter_commands(all, a);
            j(json!({"count": list.as_array().map_or(0, Vec::len), "commands": list}))
        }
        "command_run" | "run_command" | "invoke_menu" => {
            let pin = expected_document(a)?;
            let cmd = req_str(a, if name == "command_run" { "id" } else { "command" })?;
            let params = match a.get("params") {
                None | Some(Value::Null) => json!({}),
                Some(v @ Value::Object(_)) => v.clone(),
                Some(_) => return Err("`params` must be an object".into()),
            };
            let method = if name == "invoke_menu" && b.has_ui() { "ui.menu.invoke" } else { "engine.execute" };
            let request = json!({"command": cmd, "params": params});
            with_picture(match pin {
                Some(uid) => Pinned { inner: b, uid }.call(method, request)?,
                None => b.call(method, request)?,
            })
        }
        "draw_scene" => with_picture(exec(b, "art.draw", Value::Object(a.clone()))?),
        "revise_scene" => with_picture(exec(b, "art.revise", Value::Object(a.clone()))?),
        "scene_help" => {
            let (command, params) = scene_help(a)?;
            with_picture(exec(b, command, params)?)
        }
        "doc_inspect" | "inspect_document" => j(doc_inspect(b, a)?),
        "ui_inspect" | "inspect_ui" => {
            need_ui(b, name)?;
            j(b.call("ui.inspect", json!({}))?)
        }
        "select_tool" => j(b.call("ui.tool.select", json!({"tool": req_str(a, "tool")?}))?),
        "pointer_gesture" => {
            let events = a.get("events").and_then(Value::as_array).filter(|e| !e.is_empty()).ok_or("`events` must be a non-empty array")?;
            for (i, e) in events.iter().enumerate() {
                let kind = e.get("kind").and_then(Value::as_str).unwrap_or("");
                if crate::headless::pointer_kind(kind).is_none() {
                    return Err(format!("event {i}: unknown kind `{kind}` (down, drag, up, move, doubleclick)"));
                }
                if !e.get("x").is_some_and(Value::is_number) || !e.get("y").is_some_and(Value::is_number) {
                    return Err(format!("event {i}: numeric `x` and `y` required"));
                }
                if e.get("backquote").is_some_and(|v| !v.is_boolean()) {
                    return Err(format!("event {i}: `backquote` must be a boolean"));
                }
            }
            if a.get("backquote").is_some_and(|v| !v.is_boolean()) {
                return Err("`backquote` must be a boolean".into());
            }
            if let Some(t) = a.get("tool").and_then(Value::as_str) {
                b.call("ui.tool.select", json!({"tool": t}))?;
            }
            let events: Vec<Value> = events
                .iter()
                .map(|e| {
                    let mut e = e.clone();
                    e["space"] = json!("doc");
                    e
                })
                .collect();
            let mut p = json!({"events": events});
            if let Some(m) = a.get("mods") {
                p["mods"] = m.clone();
            }
            if let Some(backquote) = a.get("backquote") {
                p["backquote"] = backquote.clone();
            }
            j(b.call("ui.pointer", p)?)
        }
        "draw_path" => j(draw_path(b, a)?),
        "draw_shape" => j(draw_shape(b, a)?),
        "set_paint" => {
            if !["fill", "stroke", "strokeWidth"].iter().any(|k| a.contains_key(*k)) {
                return Err("give at least one of `fill`, `stroke`, `strokeWidth`".into());
            }
            let (applied, objects) = apply_paint(b, a, a.get("ids").cloned())?;
            let mut reply = json!({"applied": applied, "objects": objects});
            if objects == 0 {
                reply["note"] = json!(
                    "no object was painted (nothing selected, or `ids` is empty or holds no object this paint applies to): only the paint for new art changed"
                );
            }
            j(reply)
        }
        "press_key" => {
            let mut p = json!({"key": req_str(a, "key")?});
            if let Some(Value::Object(m)) = a.get("mods") {
                for (k, v) in m {
                    p[k.as_str()] = v.clone();
                }
            }
            j(b.call("ui.key", p)?)
        }
        "type_text" => {
            need_ui(b, name)?;
            j(b.call("ui.text", json!({"text": req_str(a, "text")?}))?)
        }
        "answer_dialog" => {
            need_ui(b, name)?;
            j(answer_dialog(b, a)?)
        }
        "open_panel" => {
            need_ui(b, name)?;
            j(b.call("ui.set", json!({"panel": req_str(a, "panel")?}))?)
        }
        "screenshot" => screenshot(b, a),
        "open_file" => j(open_file(b, a)?),
        "save_file" => {
            let mut p = json!({"path": a.get("path").and_then(Value::as_str).map(|p| absolute_path(b, p)).transpose()?});
            for k in SAVE_FILE_OPTIONS {
                if let Some(v) = a.get(k).filter(|v| !v.is_null()) {
                    p[k] = v.clone();
                }
            }
            // The app writes the file before it replies, even with Background Save on, so a failed
            // save is this call's error.
            if b.has_ui() {
                p["wait"] = json!(true);
            }
            j(b.call("app.save", p)?)
        }
        "export" => {
            // One params object for every backend; the named arguments win over `options` (a named
            // artboard or range replaces every artboard choice in `options`).
            let mut params = a.get("options").and_then(Value::as_object).cloned().unwrap_or_default();
            if ["artboard", "range"].iter().any(|k| a.get(*k).is_some_and(|v| !v.is_null())) {
                for k in ARTBOARD_PARAMS {
                    params.remove(k);
                }
            }
            for k in named_export_params(a) {
                if let Some(v) = a.get(*k).filter(|v| !v.is_null()) {
                    params.insert((*k).into(), v.clone());
                }
            }
            if let Some(path) = params.get("path").and_then(Value::as_str) {
                let path = absolute_path(b, path)?;
                params.insert("path".into(), json!(path));
            }
            let cmd = if a.get("selection").and_then(Value::as_bool) == Some(true) { "document.exportSelection" } else { "document.export" };
            j(exec(b, cmd, Value::Object(params))?)
        }
        "add_text" => j(add_text(b, a)?),
        "apply_effect" => {
            let Some(effect) = a.get("effect").and_then(Value::as_str) else {
                let all = exec(b, "effect.list", json!({}))?;
                return j(json!({"catalog": all.get("catalog")}));
            };
            let mut p = json!({"effect": effect, "params": a.get("params").cloned().unwrap_or(json!({}))});
            if let Some(ids) = a.get("ids") {
                p["ids"] = ids.clone();
            }
            j(exec(b, "effect.apply", p)?)
        }
        "pathfinder" => {
            select_ids(b, a)?;
            j(exec(b, &format!("object.pathfinder.{}", req_str(a, "operation")?), json!({}))?)
        }
        "transform" => j(transform(b, a)?),
        "create_graph" => {
            let mut p = Value::Object(a.clone());
            if p.get("type").is_none() {
                p["type"] = json!("column");
            }
            j(exec(b, "graph.create", p)?)
        }
        "text_wrap" => {
            select_ids(b, a)?;
            if a.get("release").and_then(Value::as_bool) == Some(true) {
                return j(exec(b, "object.textWrap.release", json!({}))?);
            }
            let mut p = json!({});
            for k in ["offset", "invert"] {
                if let Some(v) = a.get(k) {
                    p[k] = v.clone();
                }
            }
            j(exec(b, "object.textWrap.make", p)?)
        }
        "checkpoint" => {
            let action = req_str(a, "action")?;
            if !matches!(action, "create" | "list" | "restore" | "delete") {
                return Err(format!("unknown action `{action}` (create, list, restore, delete)"));
            }
            let mut p = json!({});
            if let Some(n) = a.get("name").filter(|v| !v.is_null()) {
                p["name"] = n.clone();
            }
            j(exec(b, &format!("checkpoint.{action}"), p)?)
        }
        "doc_diff" => {
            let mut p = json!({"from": req_str(a, "from")?});
            if let Some(to) = a.get("to").filter(|v| !v.is_null()) {
                p["to"] = to.clone();
            }
            j(exec(b, "document.diff", p)?)
        }
        "doc_lint" => j(exec(b, "document.lint", json!({}))?),
        "howto" => {
            let topic = match a.get("topic") {
                None | Some(Value::Null) => None,
                Some(Value::String(t)) => Some(t.as_str()),
                Some(_) => return Err("`topic` must be a topic name (howto without arguments lists them)".into()),
            };
            j(crate::howto::howto(topic)?)
        }
        "undo" => j(exec(b, "edit.undo", json!({}))?),
        "redo" => j(exec(b, "edit.redo", json!({}))?),
        other => Err(format!("unknown tool `{other}` (see tools/list)")),
    }
}

/// The named `export` arguments passed on to `document.export`. `scale` is raster pixels per
/// point, so only a raster format gets it: DXF's own (drawing units per unit, given in `options`)
/// would resize the drawing and leave its units unset.
fn named_export_params(a: &Args) -> &'static [&'static str] {
    let format = writable_format(a.get("format").and_then(Value::as_str), a.get("path").and_then(Value::as_str));
    if format.is_ok_and(|f| f.raster) {
        &["path", "format", "scale", "artboard", "range", "outlineText"]
    } else {
        &["path", "format", "artboard", "range", "outlineText"]
    }
}

/// Run one tool. Failures (unknown tool, bad arguments, command errors) come back as an
/// `isError` result so the model can read and correct them.
pub fn call_tool(b: &mut dyn Backend, name: &str, args: &Value) -> ToolResult {
    // A backend that starts the app when needed connects first, so the call is shaped for it. A
    // tool that never reaches the backend (`howto`) doesn't start the app or ask its window.
    if name != "howto"
        && let Err(e) = b.prepare()
    {
        return ToolResult::error(format!("{name}: {e}"));
    }
    let empty = Map::new();
    let a = match args {
        Value::Object(o) => o,
        Value::Null => &empty,
        _ => return ToolResult::error("tool arguments must be a JSON object"),
    };
    // The defaults the tools give agents (VC-08), then the keys of `request_id` (VC-15) around them.
    let mut defaults = crate::backend::AgentDefaults { inner: b };
    // The backend without the pin and the key: what an error's help asks of it ([`help`]) is a
    // read, made after the call.
    let base: &mut dyn Backend = &mut defaults;
    let b: &mut dyn Backend = &mut *base;
    // `request_id` (VC-15) is the server's, never the command's: taken out before the tool reads
    // its arguments, and used to key the requests a tool that changes something makes.
    let mut a = a.clone();
    let request_id = match a.remove("request_id") {
        None | Some(Value::Null) => None,
        Some(Value::String(id)) if !id.is_empty() && id.chars().count() <= MAX_REQUEST_ID_CHARS && !id.contains('#') => Some(id),
        Some(_) => {
            return ToolResult::error(format!("{name}: `request_id` must be a string of 1 to {MAX_REQUEST_ID_CHARS} characters without `#`"));
        }
    };
    // `expect_document` of a tool that changes a document or writes it (VC-12): taken out here,
    // and every request the tool makes is pinned to that document ([`Pinned`]).
    let pin = if super::definitions::PINNED_TOOLS.contains(&name) {
        match a.remove("expect_document") {
            None | Some(Value::Null) => None,
            Some(v) => match v.as_u64() {
                Some(uid) => Some(uid),
                None => return ToolResult::error(format!("{name}: `expect_document` must be a document uid (a whole number from doc_inspect)")),
            },
        }
    } else {
        None
    };
    let a = &a;
    let mut pinned;
    let b: &mut dyn Backend = match pin {
        Some(uid) => {
            pinned = Pinned { inner: b, uid };
            &mut pinned
        }
        None => b,
    };
    let mut keyed: Option<crate::backend::Keyed> = None;
    let b: &mut dyn Backend = match request_id {
        // A dry run changes nothing: it isn't keyed, so it is never replayed or listed as ran.
        Some(id) if !is_read_only(name) && !is_dry_run(name, a) && crate::backend::supports(b, "idempotencyKey") => {
            keyed = Some(crate::backend::Keyed { inner: b, id, next: 0, replayed: false, mismatched: false });
            match keyed.as_mut() {
                Some(k) => k,
                None => return ToolResult::error("internal error: no keyed backend"),
            }
        }
        _ => b,
    };
    let started = std::time::Instant::now();
    let mut failure = None;
    let mut result = match vansoncraft_engine::guard::catch_panic(|| dispatch(b, name, a)) {
        Ok(Ok(r)) => r,
        Ok(Err(e)) => {
            let r = ToolResult::error(format!("{name}: {e}"));
            failure = Some(e);
            r
        }
        Err(e) => ToolResult::error(format!("internal error in `{name}`: {e} (please report this bug)")),
    };
    note_elapsed(&mut result, name, started.elapsed());
    // A call that ran before: the agent learns it got the first reply.
    if keyed.as_ref().is_some_and(|k| k.replayed) {
        result.mark_replayed();
    }
    // What the agent can do about a failure, and what it may have meant: the last block, after the
    // error and the notes above, so it never changes them (`mark_replayed` marks the first JSON
    // block it finds). Asked of the backend without the call's key or pin, and not timed with it.
    if let Some(help) = failure.and_then(|e| vansoncraft_engine::guard::catch_panic(|| super::help::error_help(base, name, &e)).ok().flatten()) {
        result.content.push(json!({"type": "text", "text": help.to_string()}));
    }
    result
}

/// A call that takes longer than this is slow: it is logged, and its reply says how long it took.
const SLOW_CALL: std::time::Duration = std::time::Duration::from_secs(5);

/// How long the call took (VC-13): `elapsedMs` in the result's `_meta`, never in the data an agent
/// reads (`document.json`, an inspect it sends back). A slow call ([`SLOW_CALL`]) is logged, and
/// its reply gets a text block of its own saying so, after the data, so the agent sees it.
fn note_elapsed(result: &mut ToolResult, name: &str, took: std::time::Duration) {
    let ms = u64::try_from(took.as_millis()).unwrap_or(u64::MAX);
    result.meta.insert("elapsedMs".into(), json!(ms));
    if took >= SLOW_CALL {
        log::warn!("`{name}` took {ms} ms");
        result.content.push(json!({"type": "text", "text": format!("elapsedMs: {ms} (`{name}` took over {} s)", SLOW_CALL.as_secs())}));
    }
}

/// `doc_inspect`: the document summary, where the tools act (`backend`) and, when the app keeps
/// them, the request ids that ran (VC-15).
fn doc_inspect(b: &mut dyn Backend, a: &Args) -> Result<Value, String> {
    // Only the slicing and scope options reach the command, which validates them.
    let slice: Map<String, Value> = a.iter().filter(|(k, _)| INSPECT_KEYS.contains(&k.as_str())).map(|(k, v)| (k.clone(), v.clone())).collect();
    let summary = match a.get("mode").map(|m| m.as_str()) {
        None | Some(Some("full")) => false,
        Some(Some("summary")) if slice.is_empty() => true,
        Some(Some("summary")) => {
            return Err(format!(
                "doc_inspect: mode \"summary\" takes none of {}: they choose what a full inspect lists",
                slice.keys().map(|k| format!("`{k}`")).collect::<Vec<_>>().join(", ")
            ));
        }
        Some(_) => return Err("doc_inspect: `mode` must be \"full\" or \"summary\"".into()),
    };
    let mut v =
        if summary { inspect_summary(&b.call("document.inspect", json!({"depth": 0}))?) } else { b.call("document.inspect", Value::Object(slice))? };
    // Which backend the document lives in, so an agent can tell a desktop window from an
    // in-process session (F1 in docs/speed/audit.md).
    if let Some(o) = v.as_object_mut() {
        o.insert("backend".into(), backend_info(b));
    }
    // The request ids the app kept (VC-15): after a lost reply, the agent sees whether its
    // call ran, and sends the same `request_id` again to get its reply.
    if crate::backend::supports(b, "idempotencyKey")
        && let Ok(r) = b.call("app.requests", json!({}))
        && let Some(o) = v.as_object_mut()
    {
        let recent = r.get("recent").cloned().unwrap_or(json!([]));
        o.insert("lastRequestId".into(), recent.get(0).and_then(|e| e.get("requestId")).cloned().unwrap_or(Value::Null));
        if summary {
            // A summary stays small (VC-19): the newest few, and how many there are.
            let all = recent.as_array().cloned().unwrap_or_default();
            o.insert("recentRequestCount".into(), json!(all.len()));
            o.insert("recentRequests".into(), Value::Array(all.into_iter().take(SUMMARY_STEPS).collect()));
        } else {
            o.insert("recentRequests".into(), recent);
        }
    }
    Ok(v)
}

/// Entries a summary lists of each list it shortens ([`inspect_summary`]).
const SUMMARY_ENTRIES: usize = 20;
/// The last history steps a summary names.
const SUMMARY_STEPS: usize = 5;

/// `doc_inspect {mode: "summary"}` (VC-19): `document.inspect` at depth 0 made small whatever the
/// document holds, so an agent can look before it decides what to list in full (a full inspect of
/// a few hundred objects is hundreds of KB). It keeps what says what the document is (its uid,
/// title, file, size, mode, units, tool, revision, paint) and shortens every list:
/// - `artboards`, `documents` and `layers` (each layer with its `childCount`): the first
///   [`SUMMARY_ENTRIES`], with `artboardCount`, `documentCount` and `layerCount`;
/// - `selection`: `{count, ids}` with the first ids, and `selectionBounds`;
/// - `history`: `{count, last}` with the last [`SUMMARY_STEPS`] steps, and `redoCount`.
fn inspect_summary(full: &Value) -> Value {
    let mut out = Map::new();
    for k in [
        "documentOpen",
        "uid",
        "title",
        "path",
        "dirty",
        "colorMode",
        "units",
        "tool",
        "revision",
        "objects",
        "currentLayer",
        "isolation",
        "selectionBounds",
        "paint",
    ] {
        if let Some(v) = full.get(k) {
            out.insert(k.into(), v.clone());
        }
    }
    let first = |k: &str, keep: &[&str]| -> Option<(Value, usize)> {
        let list = full.get(k)?.as_array()?;
        let shown = list
            .iter()
            .take(SUMMARY_ENTRIES)
            .map(|e| match e.as_object() {
                Some(o) if !keep.is_empty() => {
                    Value::Object(o.iter().filter(|(k, _)| keep.contains(&k.as_str())).map(|(k, v)| (k.clone(), v.clone())).collect())
                }
                _ => e.clone(),
            })
            .collect();
        Some((Value::Array(shown), list.len()))
    };
    for (k, count, keep) in [
        ("artboards", "artboardCount", &[][..]),
        ("documents", "documentCount", &[][..]),
        ("layers", "layerCount", &["id", "name", "kind", "childCount", "visible", "locked"][..]),
    ] {
        if let Some((shown, n)) = first(k, keep) {
            out.insert(k.into(), shown);
            out.insert(count.into(), json!(n));
        }
    }
    if let Some(sel) = full.get("selection").and_then(Value::as_array) {
        out.insert("selection".into(), json!({"count": sel.len(), "ids": sel.iter().take(SUMMARY_ENTRIES).collect::<Vec<_>>()}));
    }
    if let Some(steps) = full.get("history").and_then(Value::as_array) {
        let last: Vec<&Value> = steps.iter().skip(steps.len().saturating_sub(SUMMARY_STEPS)).collect();
        out.insert("history".into(), json!({"count": steps.len(), "last": last}));
    }
    if let Some(redo) = full.get("redo").and_then(Value::as_array) {
        out.insert("redoCount".into(), json!(redo.len()));
    }
    out.insert("mode".into(), json!("summary: lists shortened, no objects; doc_inspect with depth, ids, kind or limit/offset lists them"));
    Value::Object(out)
}

/// `open_file`: `app.open`, a file already open said to be (`alreadyOpen`) or read again with
/// `reload` (VC-10).
fn open_file(b: &mut dyn Backend, a: &Args) -> Result<Value, String> {
    let path = absolute_path(b, req_str(a, "path")?)?;
    let mut p = json!({"path": path});
    for k in ["importer", "params", "reload", "discardChanges"] {
        if let Some(v) = a.get(k).filter(|v| !v.is_null()) {
            p[k] = v.clone();
        }
    }
    if (a.contains_key("reload") || a.contains_key("discardChanges")) && !crate::backend::supports(b, "openReload") {
        return Err("this VansonCraft app is older than the server and can't reload an open file: update it".into());
    }
    let mut r = b.call("app.open", p)?;
    // A file opened afresh: say so, as a file already open says it is (VC-10). An older app says
    // only `activated` for a file that was already open.
    if let Some(o) = r.as_object_mut()
        && !o.contains_key("alreadyOpen")
    {
        let activated = o.get("activated").and_then(Value::as_bool) == Some(true);
        o.insert("alreadyOpen".into(), json!(activated));
    }
    Ok(r)
}

/// The longest `request_id` taken.
pub(crate) const MAX_REQUEST_ID_CHARS: usize = 128;

/// Is tool `name` one that changes nothing (its `readOnlyHint`)?
fn is_read_only(name: &str) -> bool {
    static READ_ONLY: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
    READ_ONLY
        .get_or_init(|| {
            tool_definitions()
                .iter()
                .filter(|t| t["annotations"]["readOnlyHint"] == true)
                .filter_map(|t| t.get("name").and_then(Value::as_str).map(str::to_string))
                .collect()
        })
        .iter()
        .any(|n| n == name)
}

/// Most steps one `command_batch` may hold, and most bytes its kept step results may total.
/// Batches run sequentially and every result is kept for later steps' `"$N.path"` references, so
/// without caps one batch could do unbounded work and pile up an unbounded reply (#1727).
pub(crate) const MAX_COMMAND_BATCH_STEPS: usize = 256;

pub(crate) const MAX_COMMAND_BATCH_BYTES: usize = 8 * 1024 * 1024;

/// Refuses an argument the tool's schema doesn't list, as `tools/call` does (#713).
pub(crate) fn check_tool_arguments(name: &str, args: &Args) -> Result<(), String> {
    let defs = tool_definitions();
    let props =
        defs.iter().find(|t| t.get("name").and_then(Value::as_str) == Some(name)).and_then(|t| t.get("inputSchema")?.get("properties")?.as_object());
    match props.and_then(|p| args.keys().find(|k| !p.contains_key(*k))) {
        Some(key) => Err(format!("unknown argument `{key}` for `{name}`")),
        None => Ok(()),
    }
}

/// `expect_document`: the uid (from `doc_inspect`) of the document the caller means to change.
/// Every command the call runs is then pinned to it ([`Pinned`]): the app, or the headless
/// session, checks it in the same step that runs the command, so a command finds another document
/// active (a person switched tabs in the desktop app, or a step opened another file) and refuses,
/// with nothing run, instead of changing that document (F2b in docs/speed/audit.md).
fn expected_document(a: &Args) -> Result<Option<u64>, String> {
    match a.get("expect_document").filter(|v| !v.is_null()) {
        None => Ok(None),
        Some(v) => v.as_u64().map(Some).ok_or_else(|| "`expect_document` must be a document uid (a whole number from doc_inspect)".to_string()),
    }
}

fn command_batch(b: &mut dyn Backend, a: &Args) -> Result<ToolResult, String> {
    let expected = expected_document(a)?;
    match a.get("dry_run") {
        None | Some(Value::Bool(false)) => {}
        Some(Value::Bool(true)) => return dry_run(b, a),
        Some(_) => return Err("`dry_run` must be a boolean".into()),
    }
    match expected {
        Some(uid) => batch_steps(&mut Pinned { inner: b, uid }, a),
        None => batch_steps(b, a),
    }
}

/// Is this call a `command_batch {dry_run: true}`?
fn is_dry_run(name: &str, a: &Args) -> bool {
    name == "command_batch" && a.get("dry_run") == Some(&Value::Bool(true))
}

/// `command_batch {dry_run: true}`: the batch's options and each step checked as the real run
/// checks them, none run. A command step: the command exists, and its params are keys it takes
/// (`engine.check`; an app without that feature checks only that the command exists). A drawing
/// step: its arguments are the tool's. The values of params are checked when the step runs, and so
/// are those that refer to an earlier step's result: those references must name earlier steps.
fn dry_run(b: &mut dyn Backend, a: &Args) -> Result<ToolResult, String> {
    let steps = a.get("steps").and_then(Value::as_array).ok_or("`steps` must be an array")?;
    if steps.len() > MAX_COMMAND_BATCH_STEPS {
        return Err(format!("`steps` holds {} steps; at most {MAX_COMMAND_BATCH_STEPS}", steps.len()));
    }
    batch_options(a)?;
    let checks = crate::backend::supports(b, "engineCheck");
    let known: Vec<String> = if checks {
        Vec::new()
    } else {
        b.call("engine.commands", json!({}))?
            .as_array()
            .map(|l| l.iter().filter_map(|c| c.get("id").and_then(Value::as_str).map(str::to_string)).collect())
            .unwrap_or_default()
    };
    let mut results = Vec::new();
    let mut refused = 0;
    for (i, step) in steps.iter().enumerate() {
        let checked = dry_step(b, step, i, checks, &known);
        let mut entry = json!({"step": i});
        match checked {
            Ok(note) => {
                entry["ok"] = json!(true);
                if let Some(n) = note {
                    entry["note"] = json!(n);
                }
            }
            Err(e) => {
                refused += 1;
                entry["ok"] = json!(false);
                entry["error"] = json!(e);
            }
        }
        results.push(entry);
    }
    let mut reply = json!({"dryRun": true, "steps": steps.len(), "refused": refused, "results": results, "note": "nothing was run"});
    if !checks {
        reply["warning"] = json!("this app checks only that each command exists (it is older than the server: update it to check params too)");
    }
    let mut r = ToolResult::json(&reply);
    r.is_error = refused > 0;
    Ok(r)
}

/// One step of [`dry_run`]: `Ok` with a note when only part of it could be checked.
fn dry_step(b: &mut dyn Backend, step: &Value, index: usize, checks: bool, known: &[String]) -> Result<Option<String>, String> {
    let args = step.as_object().ok_or("each step must be an object")?;
    if args.keys().any(|k| k != "id" && k != "params") {
        return Err("unknown step argument (expected id, params)".into());
    }
    let id = req_str(args, "id")?;
    let params = match args.get("params") {
        None | Some(Value::Null) => json!({}),
        Some(v @ Value::Object(_)) => v.clone(),
        Some(_) => return Err("`params` must be an object".into()),
    };
    // References to earlier steps' results: each must name a step before this one.
    let mut refs = Vec::new();
    collect_refs(&params, &mut refs);
    for r in &refs {
        match vansoncraft_engine::steps::referenced_step(r) {
            Some(Some(n)) if n < index => {}
            Some(None) if index > 0 => {}
            _ => return Err(format!("`{r}` must refer to an earlier step (`$N` from 0, or `$last`)")),
        }
    }
    if matches!(id, "draw_path" | "draw_shape") {
        let args = params.as_object().cloned().unwrap_or_default();
        check_drawing_step(id, &args)?;
        return Ok(Some("the tool's arguments are its own; the drawing is checked when it runs".into()));
    }
    if checks {
        // Only the keys of the params are checked, so a reference stands where its value will.
        b.call("engine.check", json!({"command": id, "params": params}))?;
        return Ok((!refs.is_empty()).then(|| "its params refer to earlier results: their values are checked when it runs".into()));
    }
    if known.iter().any(|k| k == id) {
        Ok(Some("the command exists; its params are checked when it runs".into()))
    } else {
        Err(format!("unknown command `{id}` (see command_list)"))
    }
}

/// The strings in `v` that refer to earlier steps' results (`$N…`, `$last…`).
fn collect_refs(v: &Value, out: &mut Vec<String>) {
    match v {
        Value::String(s) if vansoncraft_engine::steps::referenced_step(s).is_some() => out.push(s.clone()),
        Value::Array(a) => a.iter().for_each(|x| collect_refs(x, out)),
        Value::Object(o) => o.values().for_each(|x| collect_refs(x, out)),
        _ => {}
    }
}

/// The options of a batch, which [`batch_steps`] and [`dry_run`] check before any step.
struct BatchOptions {
    /// Stop at the first step that fails (`stop_on_error`, default true).
    stop: bool,
    /// One undo step, taken back when a step fails (`atomic`).
    atomic: bool,
    /// An atomic batch that fails keeps what ran (`keep_on_error`, F3).
    keep: bool,
}

fn batch_options(a: &Args) -> Result<BatchOptions, String> {
    let flag = |key: &str, default: bool| match a.get(key) {
        None => Ok(default),
        Some(v) => v.as_bool().ok_or(format!("`{key}` must be a boolean")),
    };
    let (stop, atomic, keep) = (flag("stop_on_error", true)?, flag("atomic", false)?, flag("keep_on_error", false)?);
    if keep && !atomic {
        return Err("`keep_on_error` is for an atomic batch: give atomic:true too".into());
    }
    if a.get("label").is_some() && !atomic {
        return Err("`label` names the undo step of an atomic batch: give atomic:true too".into());
    }
    Ok(BatchOptions { stop, atomic, keep })
}

/// A drawing step's arguments: the tool's own, without what goes on `command_batch` itself
/// (`request_id`, `expect_document`).
fn check_drawing_step(id: &str, args: &Args) -> Result<(), String> {
    check_tool_arguments(id, args)?;
    for key in ["request_id", "expect_document"] {
        if args.contains_key(key) {
            return Err(format!("`{key}` goes on command_batch itself, not on its steps"));
        }
    }
    Ok(())
}

/// [`command_batch`] on `b`, pinned to the expected document when there is one ([`Pinned`] lets
/// the atomic group's end through, so it closes, and rolls back, whichever document is active).
fn batch_steps(b: &mut dyn Backend, a: &Args) -> Result<ToolResult, String> {
    let steps = a.get("steps").and_then(Value::as_array).ok_or("`steps` must be an array")?;
    if steps.len() > MAX_COMMAND_BATCH_STEPS {
        return Err(format!("`steps` holds {} steps; at most {MAX_COMMAND_BATCH_STEPS}", steps.len()));
    }
    let BatchOptions { stop, atomic, keep } = batch_options(a)?;
    if atomic {
        let label = a.get("label").cloned().unwrap_or(Value::Null);
        b.call("engine.execute", json!({"command":"edit.undoGroup.begin","params":{"label":label}}))?;
    }
    let (mut completed, mut failed, mut results) = (0, 0, Vec::new());
    // Each step's result (null for a failed one), for later steps' `"$N.path"` references.
    let mut values: Vec<Value> = vec![];
    // The kept results all go back in the reply, so their total size is capped: one batch can't
    // pile up an unbounded answer (#1727).
    let mut kept_bytes = 0usize;
    // The objects the drawing steps made (#2113).
    let mut created: Vec<Value> = vec![];
    // Each step's time (VC-13), in the reply's `_meta`.
    let mut step_ms: Vec<u64> = Vec::new();
    for step in steps {
        let step_started = std::time::Instant::now();
        let result = vansoncraft_engine::guard::catch_panic(|| {
            let args = step.as_object().ok_or("each step must be an object")?;
            if args.keys().any(|k| k != "id" && k != "params") {
                return Err("unknown step argument (expected id, params)".into());
            }
            let id = req_str(args, "id")?;
            let params = match args.get("params") {
                None | Some(Value::Null) => json!({}),
                Some(v @ Value::Object(_)) => vansoncraft_engine::steps::resolve(v, &values)?,
                Some(_) => return Err("`params` must be an object".into()),
            };
            match id {
                // The drawing tools, with the arguments `tools/call` takes (#2113).
                "draw_path" | "draw_shape" => {
                    let args = params.as_object().cloned().unwrap_or_default();
                    check_drawing_step(id, &args)?;
                    let made = if id == "draw_path" { draw_path(b, &args)? } else { draw_shape(b, &args)? };
                    if let Some(new) = made.get("id").filter(|v| v.is_u64()) {
                        created.push(new.clone());
                    }
                    Ok(made)
                }
                _ => b.call("engine.execute", json!({"command":id,"params":params})),
            }
        })
        .unwrap_or_else(|e| Err(format!("internal error: {e}")));
        step_ms.push(u64::try_from(step_started.elapsed().as_millis()).unwrap_or(u64::MAX));
        match result {
            Ok(v) => {
                let entry = json!({"ok": true, "result": v});
                let size = entry.to_string().len();
                if kept_bytes.saturating_add(size) > MAX_COMMAND_BATCH_BYTES {
                    // The results already kept stay; this step ran, and its result is replaced by
                    // the reason the batch stops (saying it ran, so nobody runs it again). The loop breaks either way — carrying on would defeat the cap —
                    // and the atomic group below still closes, as for any stopped batch.
                    failed += 1;
                    values.push(Value::Null);
                    results.push(json!({"ok": false, "error": format!("this step ran, but the batch's results exceed {MAX_COMMAND_BATCH_BYTES} bytes: its result is dropped and the batch stops here")}));
                    break;
                }
                kept_bytes += size;
                completed += 1;
                values.push(entry["result"].clone());
                results.push(entry);
            }
            Err(e) => {
                failed += 1;
                values.push(Value::Null);
                results.push(json!({"ok":false,"error":e}));
                if stop {
                    break;
                }
            }
        }
    }
    // The steps that ran stay as one undo step; when one failed, the group is taken back instead
    // (its edits undone in every document it reached), unless `keep_on_error`. Files the steps
    // wrote stay written, and documents they opened stay open.
    let roll_back = atomic && failed > 0 && !keep;
    let mut reply = json!({"completed":completed,"failed":failed,"results":results,"created":created});
    if atomic {
        let end = b.call("engine.execute", json!({"command":"edit.undoGroup.end","params":{"cancel": roll_back}}));
        match end {
            Ok(_) if roll_back => {
                reply["rolledBack"] = json!(true);
                reply["created"] = json!([]);
                reply["note"] = json!(
                    "a step failed, so the edits the steps before it made in the active document and in documents they opened were undone; edits in a document open before the batch that a step switched to stay, as do files written and documents opened; their ids are void"
                );
            }
            Ok(_) => {}
            // The results still go back: the steps ran.
            Err(e) => reply["warning"] = json!(format!("the batch's undo group could not be closed: {e}")),
        }
    }
    let mut r = ToolResult::json(&reply);
    r.is_error = failed > 0;
    r.meta.insert("steps".into(), json!(step_ms));
    Ok(r)
}

/// `render_preview` with a `region`, a `mode` or `showTemplates`: the engine's `study.render`
/// draws it (a zoom into any rectangle, grey, or value groups), in both backends.
fn study_preview(b: &mut dyn Backend, a: &Args, max: u32) -> Result<ToolResult, String> {
    let mut p = json!({"maxSide": max.max(16)});
    for (from, to) in [
        ("artboard", "artboard"),
        ("region", "region"),
        ("mode", "mode"),
        ("levels", "levels"),
        ("thresholds", "thresholds"),
        ("showTemplates", "showTemplates"),
        ("flip", "flip"),
    ] {
        if let Some(v) = a.get(from).filter(|v| !v.is_null()) {
            p[to] = v.clone();
        }
    }
    let mut r = b.call("engine.execute", json!({"command": "study.render", "params": p}))?;
    let encoded = r.get("pngBase64").and_then(Value::as_str).ok_or("renderer returned no image")?.to_string();
    let png = vansoncraft_format::base64_decode(&encoded).ok_or("renderer returned bad base64")?;
    if let Some(o) = r.as_object_mut() {
        o.remove("pngBase64");
    }
    Ok(image_result(&png, r))
}

/// The longer side a default `render_preview` draws a small artboard at.
const PREVIEW_FLOOR: u32 = 512;

fn render_preview(b: &mut dyn Backend, a: &Args) -> Result<ToolResult, String> {
    let max = max_side(a)?.unwrap_or(1024);
    let study = ["region", "mode", "showTemplates", "levels", "thresholds", "flip"].iter().any(|k| a.get(*k).is_some_and(|v| !v.is_null()));
    // A zoomed region is drawn at max_side; a whole artboard at the size the plain preview gives
    // it, so its colour and value views compare pixel for pixel.
    if study && a.get("region").is_some_and(|v| !v.is_null()) {
        return study_preview(b, a, max);
    }
    let index = match a.get("artboard") {
        None => 0,
        Some(v) => v.as_u64().ok_or("`artboard` must be a 0-based artboard index")?,
    };
    let trace_views = trace_views(a)?;
    let doc = b.call("document.inspect", json!({"depth":0}))?;
    let board =
        doc.get("artboards").and_then(Value::as_array).and_then(|v| v.get(usize::try_from(index).ok()?)).ok_or(format!("no artboard {index}"))?;
    let width = board.get("width").and_then(Value::as_f64).ok_or("artboard has no width")?;
    let height = board.get("height").and_then(Value::as_f64).ok_or("artboard has no height")?;
    if !width.is_finite() || !height.is_finite() || width <= 0.0 || height <= 0.0 {
        return Err("invalid artboard dimensions".into());
    }
    // The headless renderer clamps scale at 0.01. Bound its allocation even for
    // a huge artboard, then downsize to the requested dimensions. A small artboard is drawn larger
    // (F6 in docs/speed/audit.md), up to 16 pixels a point: to max_side when it is given, else to
    // 512 pixels, so a 32 pt icon is not a 32 pixel preview while a page keeps its usual size
    // (image tokens grow with pixels).
    // max_side stays an upper bound: a page is never drawn past 1 pixel a point, and a small
    // artboard is drawn up to 512 pixels (or max_side when smaller).
    let longest = width.max(height);
    let fit = f64::from(max) / longest;
    let scale = fit.min((f64::from(max.min(PREVIEW_FLOOR)) / longest).max(1.0)).clamp(0.01, 16.0);
    if study {
        // The same size as the plain preview, drawn by study.render.
        let side = (longest * scale).round().clamp(16.0, 4096.0) as u32;
        return study_preview(b, a, side);
    }
    if width.max(height) * scale > 4096.0 {
        return Err("artboard is too large for a bounded preview".into());
    }
    let mut p = json!({"scale":scale, "artboard": index});
    if trace_views {
        p["traceViews"] = json!(true);
    }
    let r = b.call("ui.render", p)?;
    let encoded = r.get("pngBase64").and_then(Value::as_str).ok_or("renderer returned no image")?;
    let png = vansoncraft_format::base64_decode(encoded).ok_or("renderer returned bad base64")?;
    // The render was asked for at most 4096 a side.
    let img = super::handlers::decode_png(&png, 8192).map_err(|e| format!("read preview: {e}"))?;
    let img = if img.width() > max || img.height() > max { img.thumbnail(max, max) } else { img };
    let mut out = std::io::Cursor::new(Vec::new());
    img.write_to(&mut out, image::ImageFormat::Png).map_err(|e| format!("encode preview: {e}"))?;
    Ok(image_result(out.get_ref(), json!({"width":img.width(),"height":img.height()})))
}

#[cfg(test)]
mod timing_tests {
    use super::*;

    /// VC-13: the time is in `_meta`, apart from the data; a slow call also says so in a text block
    /// of its own, after the data.
    #[test]
    fn a_call_s_time_goes_in_its_meta_and_a_slow_one_says_so() {
        let data = json!({"objects": 3});
        let mut fast = ToolResult::json(&data);
        note_elapsed(&mut fast, "doc_inspect", std::time::Duration::from_millis(12));
        assert_eq!(fast.meta["elapsedMs"], 12);
        assert_eq!(fast.content.len(), 1, "the data alone");
        assert_eq!(fast.to_value()["_meta"]["elapsedMs"], 12);
        let mut slow = ToolResult::json(&data);
        note_elapsed(&mut slow, "export_file", SLOW_CALL + std::time::Duration::from_millis(250));
        assert_eq!(slow.content.len(), 2);
        assert_eq!(slow.content[0], fast.content[0], "the data is unchanged");
        assert!(slow.content[1]["text"].as_str().unwrap().starts_with("elapsedMs: 5250 (`export_file` took over 5 s)"), "{:?}", slow.content);
    }
}
