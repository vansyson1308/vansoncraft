//! MCP tool definitions (names, descriptions, JSON Schemas) and their implementations on top of a
//! [`Backend`].

use serde_json::{Map, Value, json};
use vansoncraft_engine::cmd::fileio::{ARTBOARD_PARAMS, FORMATS, OPEN_EXTS, SAVE_FORMATS, format, writable_format};

use crate::backend::Backend;

mod definitions;
mod dispatch;
mod handlers;
mod help;

#[cfg(test)]
pub(crate) use definitions::PINNED_TOOLS;
pub use definitions::tool_definitions;
#[cfg(test)]
pub(crate) use dispatch::MAX_COMMAND_BATCH_STEPS;
pub use dispatch::call_tool;
pub(crate) use dispatch::check_tool_arguments;

/// The result of `tools/call`: MCP content blocks plus the `isError` flag.
#[derive(Clone, Debug, PartialEq)]
pub struct ToolResult {
    pub content: Vec<Value>,
    pub is_error: bool,
    /// The result's `_meta` (MCP), apart from the content an agent reads as data: how long the call
    /// took (`elapsedMs`) and, for `command_batch`, each step's (`steps`) (VC-13).
    pub meta: Map<String, Value>,
}

impl ToolResult {
    pub fn text(t: impl Into<String>) -> Self {
        Self { content: vec![json!({"type": "text", "text": t.into()})], is_error: false, meta: Map::new() }
    }
    pub fn json(v: &Value) -> Self {
        Self::text(serde_json::to_string_pretty(v).unwrap_or_default())
    }
    pub fn error(t: impl Into<String>) -> Self {
        Self { content: vec![json!({"type": "text", "text": t.into()})], is_error: true, meta: Map::new() }
    }
    pub fn to_value(&self) -> Value {
        let mut v = json!({"content": self.content, "isError": self.is_error});
        if !self.meta.is_empty() {
            v["_meta"] = Value::Object(self.meta.clone());
        }
        v
    }
    /// Mark the result as the reply of a call that ran before (VC-15): `replayed: true` in its JSON
    /// text, or a text block saying so when the reply isn't a JSON object.
    pub(crate) fn mark_replayed(&mut self) {
        let mut marked = false;
        for block in &mut self.content {
            let Some(text) = block.get("text").and_then(Value::as_str) else { continue };
            if let Ok(Value::Object(mut o)) = serde_json::from_str::<Value>(text) {
                o.insert("replayed".into(), json!(true));
                block["text"] = json!(serde_json::to_string_pretty(&Value::Object(o)).unwrap_or_default());
                marked = true;
                break;
            }
        }
        if !marked {
            self.content.push(json!({"type": "text", "text": "replayed: this call ran before (same request_id); its first reply is above"}));
        }
    }

    /// The error's text, when the engine refused the call because a script is running.
    pub(crate) fn script_busy(&self) -> Option<String> {
        let text = self.content.first()?.get("text")?.as_str()?;
        (self.is_error && text.ends_with(vansoncraft_engine::SCRIPT_BUSY)).then(|| text.to_string())
    }
}
