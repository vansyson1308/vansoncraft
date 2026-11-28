//! The replies of control requests that carried an idempotency key (VC-15, ADR 0002): a request
//! sent again with the same key is answered with the reply the first one got, and doesn't run
//! again. The MCP tools derive the keys from the `request_id` an agent passes
//! (`<request_id>#<n>`, the n-th control call of the tool call), so a tool call retried after a
//! lost reply, even from a new server process, runs once.
//!
//! Hosts that answer control requests (the desktop app, the MCP server's headless session) keep
//! one [`Replies`] each, and the time is theirs to give, in milliseconds since any fixed point.

use std::collections::VecDeque;

use serde_json::{Value, json};

/// The param of a control request that carries its key.
pub const KEY: &str = "idempotencyKey";
/// Most keys kept, the oldest forgotten first.
pub const MAX_KEPT: usize = 256;
/// How long a key is kept, in milliseconds (10 minutes).
pub const KEEP_MS: f64 = 600_000.0;
/// The largest reply kept, as JSON bytes; a larger one is remembered as having run.
pub const MAX_REPLY_BYTES: usize = 1024 * 1024;
/// The longest key taken.
pub const MAX_KEY_CHARS: usize = 200;

/// What a key's first request left.
#[derive(Clone, Debug, PartialEq)]
pub enum Kept {
    /// Its reply, as the host sent it.
    Reply(Value),
    /// It ran, but its reply was sent later or was too large to keep: a request sent again
    /// with the key is refused, never run a second time.
    Ran,
}

#[derive(Clone, Debug)]
struct Entry {
    key: String,
    at_ms: f64,
    ok: bool,
    kept: Kept,
}

/// The keys of the last [`MAX_KEPT`] keyed requests of at most [`KEEP_MS`] ago, with what each
/// one left.
#[derive(Clone, Debug, Default)]
pub struct Replies {
    entries: VecDeque<Entry>,
}

/// The key `params` carries, taken out of them: None when there is none. An error when it isn't
/// a string of 1 to [`MAX_KEY_CHARS`] characters.
pub fn take_key(params: &mut Value) -> Result<Option<String>, String> {
    let Some(o) = params.as_object_mut() else { return Ok(None) };
    match o.remove(KEY) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(k)) if !k.is_empty() && k.chars().count() <= MAX_KEY_CHARS => Ok(Some(k)),
        Some(_) => Err(format!("`{KEY}` must be a string of 1 to {MAX_KEY_CHARS} characters")),
    }
}

/// The request id of key `key`: what comes before its last `#` (the MCP tools' `<request_id>#<n>`).
fn request_id(key: &str) -> &str {
    key.rsplit_once('#').map_or(key, |(id, _)| id)
}

impl Replies {
    /// What the request with `key` left, if it is still kept at `now_ms`.
    pub fn get(&mut self, key: &str, now_ms: f64) -> Option<Kept> {
        self.expire(now_ms);
        self.entries.iter().find(|e| e.key == key).map(|e| e.kept.clone())
    }

    /// Keep `reply`, the reply of the request with `key` (`{ok, result|error}` as the host sends
    /// it), at `now_ms`; one larger than [`MAX_REPLY_BYTES`] is kept as [`Kept::Ran`].
    pub fn keep_reply(&mut self, key: &str, now_ms: f64, reply: &Value) {
        let ok = reply.get("ok").and_then(Value::as_bool).unwrap_or(true);
        let small = serde_json::to_vec(reply).map(|b| b.len() <= MAX_REPLY_BYTES).unwrap_or(false);
        self.put(key, now_ms, ok, if small { Kept::Reply(reply.clone()) } else { Kept::Ran });
    }

    /// Note that the request with `key` ran and its reply comes later.
    pub fn keep_ran(&mut self, key: &str, now_ms: f64) {
        self.put(key, now_ms, true, Kept::Ran);
    }

    fn put(&mut self, key: &str, now_ms: f64, ok: bool, kept: Kept) {
        self.expire(now_ms);
        self.entries.retain(|e| e.key != key);
        if self.entries.len() >= MAX_KEPT {
            self.entries.pop_front();
        }
        self.entries.push_back(Entry { key: key.to_string(), at_ms: now_ms, ok, kept });
    }

    fn expire(&mut self, now_ms: f64) {
        // A clock that went back keeps everything (nothing is older than it says).
        while self.entries.front().is_some_and(|e| now_ms - e.at_ms > KEEP_MS) {
            self.entries.pop_front();
        }
    }

    /// The request ids of the keys kept, newest first: `{requestId, calls, ok, agoMs}` each, `calls`
    /// the control requests made under it and `ok` whether they all succeeded.
    pub fn recent(&self, now_ms: f64) -> Value {
        let mut out: Vec<(String, usize, bool, f64)> = Vec::new();
        for e in self.entries.iter().rev() {
            let id = request_id(&e.key);
            match out.iter_mut().find(|(r, ..)| r == id) {
                Some(row) => {
                    row.1 += 1;
                    row.2 &= e.ok;
                }
                None => out.push((id.to_string(), 1, e.ok, e.at_ms)),
            }
        }
        Value::Array(
            out.into_iter()
                .map(|(id, calls, ok, at)| json!({"requestId": id, "calls": calls, "ok": ok, "agoMs": (now_ms - at).max(0.0).round()}))
                .collect(),
        )
    }
}

impl Kept {
    /// The reply to send for a request that came again with the key: the first reply, its
    /// `result` marked `replayed: true`, or an error saying the request ran and its reply is lost.
    pub fn replayed(&self) -> Value {
        match self {
            Kept::Reply(reply) => {
                let mut reply = reply.clone();
                match reply.get_mut("result").and_then(Value::as_object_mut) {
                    Some(result) => {
                        result.insert("replayed".into(), json!(true));
                    }
                    None => {
                        if let Some(o) = reply.as_object_mut() {
                            o.insert("replayed".into(), json!(true));
                        }
                    }
                }
                reply
            }
            Kept::Ran => json!({
                "ok": false,
                "error": "a request with this idempotency key already ran and its reply was not kept: nothing was run again; call doc_inspect to see the document",
                "replayed": true,
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_is_answered_with_its_first_reply_until_it_is_forgotten() {
        let mut r = Replies::default();
        let reply = json!({"ok": true, "result": {"undone": "Rectangle"}});
        assert_eq!(r.get("a#0", 0.0), None);
        r.keep_reply("a#0", 0.0, &reply);
        let again = r.get("a#0", 1000.0).unwrap().replayed();
        assert_eq!(again, json!({"ok": true, "result": {"undone": "Rectangle", "replayed": true}}));
        // Kept for 10 minutes, then forgotten.
        assert!(r.get("a#0", KEEP_MS).is_some());
        assert_eq!(r.get("a#0", KEEP_MS + 1.0), None);
    }

    #[test]
    fn errors_late_and_large_replies_are_never_run_twice() {
        let mut r = Replies::default();
        r.keep_reply("e#0", 0.0, &json!({"ok": false, "error": "no such object"}));
        assert_eq!(r.get("e#0", 1.0).unwrap().replayed()["error"], "no such object");
        r.keep_ran("p#0", 0.0);
        assert!(r.get("p#0", 1.0).unwrap().replayed()["error"].as_str().unwrap().contains("already ran"));
        let big = json!({"ok": true, "result": {"png": "x".repeat(MAX_REPLY_BYTES)}});
        r.keep_reply("big#0", 0.0, &big);
        assert_eq!(r.get("big#0", 1.0), Some(Kept::Ran));
    }

    #[test]
    fn at_most_the_last_keys_are_kept_and_recent_groups_them_by_request() {
        let mut r = Replies::default();
        for i in 0..MAX_KEPT + 10 {
            r.keep_reply(&format!("k{i}#0"), i as f64, &json!({"ok": true, "result": {}}));
        }
        assert_eq!(r.get("k0#0", 300.0), None);
        assert!(r.get(&format!("k{}#0", MAX_KEPT + 9), 300.0).is_some());
        let mut r = Replies::default();
        r.keep_reply("draw-1#0", 0.0, &json!({"ok": true, "result": {}}));
        r.keep_reply("draw-1#1", 1.0, &json!({"ok": false, "error": "x"}));
        r.keep_reply("undo-2#0", 2.0, &json!({"ok": true, "result": {}}));
        let recent = r.recent(10.0);
        assert_eq!(recent[0]["requestId"], "undo-2");
        assert_eq!((recent[1]["requestId"].as_str(), recent[1]["calls"].as_u64(), recent[1]["ok"].as_bool()), (Some("draw-1"), Some(2), Some(false)));
    }

    #[test]
    fn the_key_is_taken_out_of_the_params_and_checked() {
        let mut p = json!({"command": "edit.undo", KEY: "u-1#0"});
        assert_eq!(take_key(&mut p).unwrap().as_deref(), Some("u-1#0"));
        assert_eq!(p, json!({"command": "edit.undo"}));
        assert_eq!(take_key(&mut json!({"command": "x"})).unwrap(), None);
        assert_eq!(take_key(&mut json!(null)).unwrap(), None);
        for bad in [json!(""), json!(7), json!("x".repeat(MAX_KEY_CHARS + 1))] {
            assert!(take_key(&mut json!({ KEY: bad })).is_err());
        }
    }
}
