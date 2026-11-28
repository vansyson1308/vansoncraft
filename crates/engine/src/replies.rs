//! The replies of control requests that carried an idempotency key (VC-15, ADR 0002): a request
//! sent again with the same key is answered with the reply the first one got, and doesn't run
//! again. The MCP tools derive the keys from the `request_id` an agent passes
//! (`<request_id>#<n>`, the n-th control call of the tool call), so a tool call retried after a
//! lost reply, even from a new server process, runs once.
//!
//! - A failed request changed nothing (a command that fails leaves the document as it was). It
//!   runs again when it was the last request of its call that the host saw, as its error usually
//!   asks (a script was running, another document was active); a failure the call went on past is
//!   replayed, so the retry takes the path the first attempt took (an atomic batch that stopped
//!   at a refused step and rolled back is told so again, not run half again).
//! - A key is kept with a fingerprint of its call (method and params). The same key on another
//!   call is refused, never answered with the other call's reply.
//! - The keys of one request id (one tool call) are kept and forgotten together: at most
//!   [`MAX_REQUESTS`] request ids, [`MAX_BYTES`] of replies and [`KEEP_MS`] after the last of
//!   them, so a retry never finds part of its call forgotten while the rest is kept.
//!
//! Hosts that answer control requests (the desktop app, the MCP server's headless session) keep
//! one [`Replies`] each, and the time is theirs to give, in milliseconds since any fixed point.

use std::collections::VecDeque;
use std::hash::{Hash as _, Hasher as _};

use serde_json::{Value, json};

/// The param of a control request that carries its key.
pub const KEY: &str = "idempotencyKey";
/// Most request ids kept (tool calls), the one used least recently forgotten first.
pub const MAX_REQUESTS: usize = 256;
/// Most bytes of replies kept, all request ids together.
pub const MAX_BYTES: usize = 64 * 1024 * 1024;
/// How long a request id is kept after its last request, in milliseconds (10 minutes).
pub const KEEP_MS: f64 = 600_000.0;
/// The largest reply kept, as JSON bytes; a larger one is remembered as having run.
pub const MAX_REPLY_BYTES: usize = 1024 * 1024;
/// The longest key taken.
pub const MAX_KEY_CHARS: usize = 200;
/// Most keys kept for one request id (a `command_batch` of 256 steps makes 258 requests).
pub const MAX_KEYS_PER_REQUEST: usize = 1024;

/// What a key's first request left.
#[derive(Clone, Debug, PartialEq)]
pub enum Kept {
    /// Its reply, as the host sent it.
    Reply(Value),
    /// It ran, but its reply was sent later or was too large to keep: a request sent again
    /// with the key is refused, never run a second time.
    Ran,
    /// It failed, and changed nothing: its reply.
    Failed(Value),
}

/// What a keyed request finds ([`Replies::lookup`]).
#[derive(Clone, Debug, PartialEq)]
pub enum Lookup {
    /// The key is new (or its first request failed): run the request.
    Run,
    /// The same call ran with this key: answer with this, and run nothing.
    Replay(Value),
    /// The key ran with another call: refuse, and run nothing.
    Mismatch,
    /// Its request id holds [`MAX_KEYS_PER_REQUEST`] keys already: refuse, and run nothing.
    Full,
}

#[derive(Clone, Debug)]
struct Entry {
    key: String,
    call: u64,
    kept: Kept,
    bytes: usize,
}

#[derive(Clone, Debug)]
struct Request {
    id: String,
    last_ms: f64,
    entries: Vec<Entry>,
}

/// The request ids of the last keyed requests, each with what its requests left.
#[derive(Clone, Debug, Default)]
pub struct Replies {
    requests: VecDeque<Request>,
    bytes: usize,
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

/// A fingerprint of the call `method` with `params` (the key taken out): the same for the same
/// call in this process.
pub fn call_print(method: &str, params: &Value) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    method.hash(&mut h);
    // Object keys are sorted (serde_json's map), so equal params give equal text.
    params.to_string().hash(&mut h);
    h.finish()
}

/// The error a key used for another call gets.
pub const MISMATCH: &str = "this request_id was already used for another call: nothing was run; if this is a retry, call doc_inspect to see what the first call did; otherwise give each call a new request_id (a UUID)";

/// The error a request gets past [`MAX_KEYS_PER_REQUEST`] keys of one request id.
pub const FULL: &str = "this call made more requests than a request_id keeps: nothing more was run; split it into smaller calls";

/// The request id of key `key`: what comes before its last `#` (the MCP tools' `<request_id>#<n>`).
fn request_id(key: &str) -> &str {
    key.rsplit_once('#').map_or(key, |(id, _)| id)
}

/// The place `n` of key `key` among its request id's (`<request_id>#<n>`); a key without one is
/// its request id's only key.
fn place(key: &str) -> u64 {
    key.rsplit_once('#').and_then(|(_, n)| n.parse().ok()).unwrap_or(0)
}

impl Replies {
    /// What a request with `key` for the call `call` ([`call_print`]) finds at `now_ms`.
    pub fn lookup(&mut self, key: &str, call: u64, now_ms: f64) -> Lookup {
        self.expire(now_ms);
        let id = request_id(key);
        let Some(r) = self.requests.iter().find(|r| r.id == id) else { return Lookup::Run };
        let Some(e) = r.entries.iter().find(|e| e.key == key) else {
            return if r.entries.len() >= MAX_KEYS_PER_REQUEST { Lookup::Full } else { Lookup::Run };
        };
        if e.call != call {
            return Lookup::Mismatch;
        }
        // A failure nothing came after in its call runs again; one the call went on past is
        // replayed, so the retry goes the way the first attempt went.
        if matches!(e.kept, Kept::Failed(_)) && r.entries.iter().all(|other| place(&other.key) <= place(key)) {
            return Lookup::Run;
        }
        Lookup::Replay(e.kept.replayed())
    }

    /// Keep `reply`, the reply of the request with `key` for `call` (`{ok, result|error}` as the
    /// host sends it), at `now_ms`: a failed one as [`Kept::Failed`]; a successful one larger than
    /// [`MAX_REPLY_BYTES`] as [`Kept::Ran`].
    pub fn keep_reply(&mut self, key: &str, call: u64, now_ms: f64, reply: &Value) {
        let failed = reply.get("ok").and_then(Value::as_bool) == Some(false);
        // Measured without writing it out.
        let mut size = Counter(0);
        let small = serde_json::to_writer(&mut size, reply).is_ok() && size.0 <= MAX_REPLY_BYTES;
        let (kept, bytes) = match (failed, small) {
            (true, true) => (Kept::Failed(reply.clone()), size.0),
            (true, false) => (Kept::Failed(json!({"ok": false, "error": "the request failed (its error was too long to keep)"})), 0),
            (false, true) => (Kept::Reply(reply.clone()), size.0),
            (false, false) => (Kept::Ran, 0),
        };
        self.put(key, call, now_ms, kept, bytes);
    }

    /// Note that the request with `key` for `call` ran and its reply comes later.
    pub fn keep_ran(&mut self, key: &str, call: u64, now_ms: f64) {
        self.put(key, call, now_ms, Kept::Ran, 0);
    }

    fn put(&mut self, key: &str, call: u64, now_ms: f64, kept: Kept, bytes: usize) {
        self.expire(now_ms);
        let id = request_id(key);
        let mut request = match self.requests.iter().position(|r| r.id == id).and_then(|i| self.requests.remove(i)) {
            Some(r) => r,
            None => Request { id: id.to_string(), last_ms: now_ms, entries: vec![] },
        };
        if let Some(i) = request.entries.iter().position(|e| e.key == key) {
            let old = request.entries.remove(i);
            self.bytes = self.bytes.saturating_sub(old.bytes);
        }
        // The key's own text counts too.
        let bytes = bytes.saturating_add(key.len());
        // Past the cap, the request id's newest key stands for the rest: a retry is refused
        // there ([`Lookup::Full`]) rather than run again unkept.
        if request.entries.len() < MAX_KEYS_PER_REQUEST {
            request.entries.push(Entry { key: key.to_string(), call, kept, bytes });
            self.bytes = self.bytes.saturating_add(bytes);
        }
        request.last_ms = now_ms;
        // The one used last goes to the back; the front is forgotten first, whole.
        self.requests.push_back(request);
        while self.requests.len() > MAX_REQUESTS || (self.bytes > MAX_BYTES && self.requests.len() > 1) {
            self.forget_oldest();
        }
    }

    fn forget_oldest(&mut self) {
        if let Some(r) = self.requests.pop_front() {
            self.bytes = self.bytes.saturating_sub(r.entries.iter().map(|e| e.bytes).sum());
        }
    }

    fn expire(&mut self, now_ms: f64) {
        // A clock that went back keeps everything (nothing is older than it says).
        while self.requests.front().is_some_and(|r| now_ms - r.last_ms > KEEP_MS) {
            self.forget_oldest();
        }
    }

    /// The request ids kept, the one used last first: `{requestId, calls, agoMs}` each, `calls`
    /// the requests made under it that ran.
    pub fn recent(&self, now_ms: f64) -> Value {
        Value::Array(
            self.requests
                .iter()
                .rev()
                .map(|r| json!({"requestId": r.id, "calls": r.entries.len(), "agoMs": (now_ms - r.last_ms).max(0.0).round()}))
                .collect(),
        )
    }
}

/// Counts the bytes written to it.
struct Counter(usize);

impl std::io::Write for Counter {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0 = self.0.saturating_add(buf.len());
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Kept {
    /// The reply to send for a request that came again with the key: the first reply, its
    /// `result` (or itself, when the result isn't an object) marked `replayed: true`, or an
    /// error saying the request ran and its reply is lost.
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
            Kept::Failed(reply) => {
                let mut reply = reply.clone();
                if let Some(o) = reply.as_object_mut() {
                    o.insert("replayed".into(), json!(true));
                }
                reply
            }
            Kept::Ran => json!({
                "ok": false,
                "error": "a request with this request_id already ran and its reply was not kept: nothing was run again; call doc_inspect to see the document",
                "replayed": true,
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const UNDO: u64 = 1;

    fn ok() -> Value {
        json!({"ok": true, "result": {}})
    }

    #[test]
    fn a_key_is_answered_with_its_first_reply_until_it_is_forgotten() {
        let mut r = Replies::default();
        let reply = json!({"ok": true, "result": {"undone": "Rectangle"}});
        assert_eq!(r.lookup("a#0", UNDO, 0.0), Lookup::Run);
        r.keep_reply("a#0", UNDO, 0.0, &reply);
        let Lookup::Replay(again) = r.lookup("a#0", UNDO, 1000.0) else { panic!() };
        assert_eq!(again, json!({"ok": true, "result": {"undone": "Rectangle", "replayed": true}}));
        // Kept for 10 minutes after its last request, then forgotten.
        assert!(matches!(r.lookup("a#0", UNDO, KEEP_MS), Lookup::Replay(_)));
        assert_eq!(r.lookup("a#0", UNDO, KEEP_MS + 1.0), Lookup::Run);
    }

    #[test]
    fn a_failure_the_call_ended_on_runs_again_and_one_it_went_on_past_is_replayed() {
        let mut r = Replies::default();
        let busy = json!({"ok": false, "error": "a script is running"});
        r.keep_reply("e#0", UNDO, 0.0, &busy);
        assert_eq!(r.lookup("e#0", UNDO, 1.0), Lookup::Run, "nothing came after it");
        // An atomic batch: begin, two steps, step 3 refused, then its group cancelled.
        for n in 0..3 {
            r.keep_reply(&format!("b#{n}"), UNDO, 0.0, &ok());
        }
        r.keep_reply("b#3", UNDO, 0.0, &json!({"ok": false, "error": "another document is active: nothing was run"}));
        r.keep_reply("b#4", UNDO, 0.0, &ok());
        let Lookup::Replay(again) = r.lookup("b#3", UNDO, 1.0) else { panic!("replayed, not run half again") };
        assert_eq!((again["ok"].as_bool(), again["replayed"].as_bool()), (Some(false), Some(true)));
        // A key without a place is its request id's only one.
        r.keep_reply("lone", UNDO, 0.0, &busy);
        assert_eq!(r.lookup("lone", UNDO, 1.0), Lookup::Run);
    }

    #[test]
    fn a_key_used_for_another_call_is_refused() {
        let mut r = Replies::default();
        r.keep_reply("1#0", call_print("engine.execute", &json!({"command": "shape.rectangle"})), 0.0, &ok());
        assert_eq!(r.lookup("1#0", call_print("engine.execute", &json!({"command": "edit.undo"})), 1.0), Lookup::Mismatch);
        assert!(matches!(r.lookup("1#0", call_print("engine.execute", &json!({"command": "shape.rectangle"})), 1.0), Lookup::Replay(_)));
        assert_ne!(call_print("a", &json!({})), call_print("b", &json!({})));
    }

    #[test]
    fn late_and_large_replies_are_never_run_twice() {
        let mut r = Replies::default();
        r.keep_ran("p#0", UNDO, 0.0);
        let Lookup::Replay(again) = r.lookup("p#0", UNDO, 1.0) else { panic!() };
        assert!(again["error"].as_str().unwrap().contains("already ran"));
        let big = json!({"ok": true, "result": {"png": "x".repeat(MAX_REPLY_BYTES)}});
        r.keep_reply("big#0", UNDO, 0.0, &big);
        assert!(matches!(r.lookup("big#0", UNDO, 1.0), Lookup::Replay(v) if v["ok"] == false));
    }

    #[test]
    fn the_keys_of_one_request_id_are_kept_and_forgotten_together() {
        let mut r = Replies::default();
        // A batch of 300 steps: every key of its request id kept.
        for n in 0..300 {
            r.keep_reply(&format!("batch#{n}"), UNDO, 0.0, &ok());
        }
        assert!(matches!(r.lookup("batch#0", UNDO, 1.0), Lookup::Replay(_)));
        assert!(matches!(r.lookup("batch#299", UNDO, 1.0), Lookup::Replay(_)));
        // Other tool calls push it out, whole.
        for i in 0..MAX_REQUESTS {
            r.keep_reply(&format!("other-{i}#0"), UNDO, 2.0, &ok());
        }
        assert_eq!(r.lookup("batch#0", UNDO, 3.0), Lookup::Run);
        assert_eq!(r.lookup("batch#299", UNDO, 3.0), Lookup::Run);
        // Past the cap, a request id's further keys are refused, never run unkept.
        let mut r2 = Replies::default();
        for n in 0..MAX_KEYS_PER_REQUEST {
            r2.keep_reply(&format!("big#{n}"), UNDO, 0.0, &ok());
        }
        assert_eq!(r2.lookup(&format!("big#{MAX_KEYS_PER_REQUEST}"), UNDO, 1.0), Lookup::Full);
        // A long call isn't forgotten from its first key while it goes on.
        let mut r = Replies::default();
        for n in 0..20 {
            r.keep_reply(&format!("long#{n}"), UNDO, f64::from(n) * KEEP_MS / 10.0, &ok());
        }
        assert!(matches!(r.lookup("long#0", UNDO, 2.0 * KEEP_MS), Lookup::Replay(_)));
    }

    #[test]
    fn the_bytes_kept_are_bounded() {
        let mut r = Replies::default();
        let reply = json!({"ok": true, "result": {"data": "x".repeat(MAX_REPLY_BYTES - 64)}});
        for i in 0..100 {
            r.keep_reply(&format!("r{i}#0"), UNDO, 0.0, &reply);
        }
        assert!(r.bytes <= MAX_BYTES, "{}", r.bytes);
        assert_eq!(r.lookup("r0#0", UNDO, 1.0), Lookup::Run, "the oldest went first");
        assert!(matches!(r.lookup("r99#0", UNDO, 1.0), Lookup::Replay(_)));
    }

    #[test]
    fn recent_lists_request_ids_the_one_used_last_first() {
        let mut r = Replies::default();
        r.keep_reply("draw-1#0", UNDO, 0.0, &ok());
        r.keep_reply("draw-1#1", UNDO, 1.0, &ok());
        r.keep_reply("undo-2#0", UNDO, 2.0, &ok());
        let recent = r.recent(10.0);
        assert_eq!(recent[0]["requestId"], "undo-2");
        assert_eq!((recent[1]["requestId"].as_str(), recent[1]["calls"].as_u64()), (Some("draw-1"), Some(2)));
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
