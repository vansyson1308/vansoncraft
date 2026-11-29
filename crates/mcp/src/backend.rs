//! Where MCP tool calls end up: a control-channel method call.

use std::io::{BufReader, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::Duration;

use serde_json::{Value, json};

/// Something that answers control-channel methods (`engine.execute`, `document.inspect`,
/// `ui.pointer`, `ui.render`, `app.export`, …). See `vansoncraft_ui_egui::control` for the list.
pub trait Backend {
    /// Call one method. `Ok` carries the `result`, `Err` the error message.
    fn call(&mut self, method: &str, params: Value) -> Result<Value, String>;
    /// True when a real UI is attached (`ui.*` methods like `ui.key` / `ui.inspect` work).
    fn has_ui(&self) -> bool;
    /// Short human description ("headless", "remote 127.0.0.1:7979").
    fn describe(&self) -> String;
    /// The desktop app's own answer to `app.identity` (`{name, appId, version, pid}`), when it was
    /// checked on connecting.
    fn app(&self) -> Option<Value> {
        None
    }
    /// Get ready for a tool call before it is looked at: a backend that starts the app when it is
    /// needed ([`crate::Launching`]) connects here, so that the call is shaped for the app it
    /// reaches (its `features`). Nothing to do for the others.
    fn prepare(&mut self) -> Result<(), String> {
        Ok(())
    }
    /// Which document is in front (`document.inspect` at depth 0), asked by the server for a check
    /// of its own ([`Pinned`]). Unlike an agent's `doc_inspect`, it doesn't count as the agent
    /// having looked at an app that was restarted: [`Remote`] still refuses what could change
    /// something until the agent inspects.
    fn peek_active(&mut self) -> Result<Value, String> {
        self.call("document.inspect", json!({"depth": 0}))
    }
}

/// `inner` with every command it runs pinned to the document `uid` (MCP `expect_document`): each
/// `engine.execute` / `ui.menu.invoke` carries `expectDocument`, which the app (or the headless
/// session) checks in the same step that runs the command, so a tab switched in between, or a
/// document a step opened, makes the next command refuse instead of changing another document.
pub struct Pinned<'a> {
    pub inner: &'a mut dyn Backend,
    pub uid: u64,
}

impl Pinned<'_> {
    /// Refuse when the active document isn't the expected one: for a request the app can't check
    /// itself as it runs (a pointer gesture, a key, a dialog's answer; a save in an app older than
    /// `expectDocumentFiles`). Checked just before, so a switch in between can still slip through,
    /// as it can't for commands.
    fn check_active(&mut self) -> Result<(), String> {
        let me = self.inner.peek_active()?;
        match me.get("uid").and_then(Value::as_u64) {
            Some(uid) if uid == self.uid => Ok(()),
            Some(uid) => Err(format!(
                "the active document is uid {uid} ({}), not {}: nothing was run; inspect and activate the right document first",
                me.get("title").and_then(Value::as_str).unwrap_or("untitled"),
                self.uid
            )),
            None => Err(format!("no document is open (expected uid {}): nothing was run", self.uid)),
        }
    }
}

/// Requests of the UI that change nothing: they need no document check.
const UI_READS: [&str; 7] = ["ui.inspect", "ui.screenshot", "ui.render", "ui.tool.list", "ui.menu.list", "ui.contextMenu.list", "ui.docking"];

impl Backend for Pinned<'_> {
    fn call(&mut self, method: &str, params: Value) -> Result<Value, String> {
        // Closing an undo group is never refused: a batch that stopped because another document
        // became active still closes (and rolls back) its group, which reaches every document the
        // batch changed.
        let closes_group = params.get("command").and_then(Value::as_str) == Some("edit.undoGroup.end");
        let files_checked = matches!(method, "app.save" | "app.export") && supports(self.inner, "expectDocumentFiles");
        let params = match (method, params) {
            ("engine.execute" | "ui.menu.invoke" | "command", Value::Object(mut o)) if !closes_group => {
                o.insert("expectDocument".into(), json!(self.uid));
                Value::Object(o)
            }
            // The app checks it as it saves or exports (VC-12).
            ("app.save" | "app.export", Value::Object(mut o)) if files_checked => {
                o.insert("expectDocument".into(), json!(self.uid));
                Value::Object(o)
            }
            (m, other) if matches!(m, "app.save" | "app.export") || (m.starts_with("ui.") && !UI_READS.contains(&m)) => {
                self.check_active()?;
                other
            }
            (_, other) => other,
        };
        self.inner.call(method, params)
    }
    fn has_ui(&self) -> bool {
        self.inner.has_ui()
    }
    fn describe(&self) -> String {
        self.inner.describe()
    }
    fn app(&self) -> Option<Value> {
        self.inner.app()
    }
    fn prepare(&mut self) -> Result<(), String> {
        self.inner.prepare()
    }
    fn peek_active(&mut self) -> Result<Value, String> {
        self.inner.peek_active()
    }
}

/// `inner` with the defaults the MCP tools give agents (VC-08): a radial gradient painted without a
/// vector (`start`/`end`), a `fit` or a swatch fits the ellipse of each object's bounds
/// (`fit: "ellipse"`), so a soft glow on an ellipse fades out at every edge, where the engine's
/// default, which the app's own calls, recorded actions and journals keep, is a circle with half
/// the larger side as its radius. An app whose `app.identity` doesn't name `radialFit` (older
/// than 0.26.0) gets the params as given.
pub struct AgentDefaults<'a> {
    pub inner: &'a mut dyn Backend,
}

impl AgentDefaults<'_> {
    /// Does the app take the defaults: one whose `app.identity` names `radialFit` ([`supports`]).
    fn applies(&self) -> bool {
        supports(self.inner, "radialFit")
    }
}

impl Backend for AgentDefaults<'_> {
    fn call(&mut self, method: &str, mut params: Value) -> Result<Value, String> {
        if matches!(method, "engine.execute" | "ui.menu.invoke" | "command") && self.applies() {
            let command = params.get("command").and_then(Value::as_str).map(str::to_string);
            if let (Some(command), Some(p)) = (command, params.get_mut("params")) {
                agent_defaults(&command, p);
            }
        }
        self.inner.call(method, params)
    }
    fn has_ui(&self) -> bool {
        self.inner.has_ui()
    }
    fn describe(&self) -> String {
        self.inner.describe()
    }
    fn app(&self) -> Option<Value> {
        self.inner.app()
    }
    fn prepare(&mut self) -> Result<(), String> {
        self.inner.prepare()
    }
    fn peek_active(&mut self) -> Result<Value, String> {
        self.inner.peek_active()
    }
}

/// Fill in the agents' defaults ([`AgentDefaults`]) in the params `p` of `command`, and of each
/// step of a `command.batch` or `action.batch`. What the call gives is never replaced. Public so
/// that a caller can run the engine as the MCP tools do (`tests/protocol_props.rs`).
pub fn agent_defaults(command: &str, p: &mut Value) {
    match command {
        "paint.setFill" | "paint.setStroke" | "appearance.setItem" => {
            if p.get("swatch").is_some() {
                return;
            }
            let Some(g) = p.get_mut("gradient").and_then(Value::as_object_mut) else { return };
            let placed = g.contains_key("start") || g.contains_key("end") || g.contains_key("fit") || g.contains_key("swatch");
            if g.get("kind").and_then(Value::as_str) == Some("radial") && !placed {
                g.insert("fit".into(), json!("ellipse"));
            }
        }
        "paint.editGradient" => {
            let Some(o) = p.as_object_mut() else { return };
            let radial = o.get("kind").and_then(Value::as_str) == Some("radial");
            if (radial || o.contains_key("aspect")) && !o.contains_key("fit") {
                o.insert("fit".into(), json!("ellipse"));
            }
        }
        "command.batch" | "action.batch" => {
            for step in p.get_mut("commands").and_then(Value::as_array_mut).into_iter().flatten() {
                let id = step.get("command").and_then(Value::as_str).map(str::to_string);
                if let (Some(id), Some(params)) = (id, step.get_mut("params")) {
                    agent_defaults(&id, params);
                }
            }
        }
        _ => {}
    }
}

/// Does the backend take `feature` (one of the `features` its `app.identity` names)? The headless
/// session, this build's own engine, takes them all; an app that wasn't asked what it is
/// (`Remote::connect`) takes none.
pub(crate) fn supports(b: &dyn Backend, feature: &str) -> bool {
    match b.app() {
        Some(me) => me.get("features").and_then(Value::as_array).is_some_and(|f| f.iter().any(|x| x.as_str() == Some(feature))),
        None => !b.has_ui(),
    }
}

/// `inner` with each request of one tool call keyed by the call's `request_id` (VC-15, ADR
/// 0002): the n-th request (from 0) carries `idempotencyKey: "<request_id>#<n>"`. A tool call sent
/// again with the same `request_id` and arguments makes the same requests with the same keys, and
/// the app (or the headless session) answers each from the first time instead of running it again.
pub struct Keyed<'a> {
    pub inner: &'a mut dyn Backend,
    pub id: String,
    pub next: usize,
    /// Whether a request was answered from the first time (`replayed`).
    pub replayed: bool,
    /// Whether a request was refused for a key used for another call: the rest of the tool call
    /// is refused too, sent nowhere (it isn't the retry it was taken for).
    pub mismatched: bool,
}

impl Backend for Keyed<'_> {
    fn call(&mut self, method: &str, mut params: Value) -> Result<Value, String> {
        if self.mismatched {
            return Err(vansoncraft_engine::replies::MISMATCH.into());
        }
        // Who the app is, and which keys it kept, are asked as they are now.
        if !matches!(method, "app.identity" | "app.requests")
            && let Some(o) = params.as_object_mut()
        {
            o.insert(vansoncraft_engine::replies::KEY.into(), json!(format!("{}#{}", self.id, self.next)));
            self.next += 1;
        }
        let r = self.inner.call(method, params);
        match &r {
            Ok(v) if v.get("replayed").and_then(Value::as_bool) == Some(true) => self.replayed = true,
            Err(e) if e.contains(vansoncraft_engine::replies::MISMATCH) => self.mismatched = true,
            _ => {}
        }
        r
    }
    fn has_ui(&self) -> bool {
        self.inner.has_ui()
    }
    fn describe(&self) -> String {
        self.inner.describe()
    }
    fn app(&self) -> Option<Value> {
        self.inner.app()
    }
    fn prepare(&mut self) -> Result<(), String> {
        self.inner.prepare()
    }
    fn peek_active(&mut self) -> Result<Value, String> {
        self.inner.peek_active()
    }
}

/// Why [`Remote::connect_checked`] couldn't reach VansonCraft (VC-03).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConnectErrorKind {
    /// Nothing listens there: on this computer, VansonCraft isn't running with `--control` on
    /// that port.
    NothingListens,
    /// Something answered, but it isn't a VansonCraft that says what it is.
    NotVansonCraft,
    /// Anything else (the address doesn't resolve, the network, a refused connection elsewhere).
    Unreachable,
}

/// [`Remote::connect_checked`]'s error: its kind, and a message for a person.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConnectError {
    pub kind: ConnectErrorKind,
    pub message: String,
}

impl std::fmt::Display for ConnectError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

/// How long a connect to the control port may take on this computer: a listening app accepts at
/// once, while a closed port is retried by Windows for about two seconds before it gives up, which
/// the server should not wait for (VC-03).
const LOOPBACK_CONNECT: Duration = Duration::from_millis(500);
/// … and elsewhere.
const NETWORK_CONNECT: Duration = Duration::from_millis(800);

/// A running VansonCraft app, reached through its loopback control port.
pub struct Remote {
    addr: String,
    conn: Option<(BufReader<TcpStream>, TcpStream)>,
    next_id: u64,
    /// What the app said it is (`app.identity`), when connected with [`Remote::connect_verified`]:
    /// every new connection asks again before it carries a call.
    identity: Option<Value>,
    /// An identity check found a new launch of the app (it was restarted): until a
    /// `document.inspect` goes through, every call that could change something is refused.
    stale: bool,
    /// What else an app must be to carry calls ([`Remote::require`]): asked of the identity on
    /// every new connection, so a reconnect can't reach an app the first check would refuse.
    accept: Option<Accept>,
    /// The last call failed because nothing listens on the address any more (the app was closed):
    /// nothing was sent ([`Remote::found_nothing_listening`]).
    nothing_listens: bool,
}

/// A check of an app's identity (`app.identity`'s result): `Err` says why it may not carry calls.
pub(crate) type Accept = Box<dyn Fn(&Value) -> Result<(), String> + Send + Sync>;

/// Which launch of the app an identity names: a restart changes it.
fn launch_of(identity: &Value) -> (Option<Value>, Option<Value>) {
    (identity.get("instance").cloned(), identity.get("pid").cloned())
}

/// How long the app has to answer `app.identity` (it answers in its next frame).
const IDENTITY_TIMEOUT: Duration = Duration::from_secs(10);

/// Longest accepted control-channel reply line (bytes, without the newline). The app answers
/// small JSON objects except for images, which reach tens of megabytes; anything longer is refused
/// and the connection dropped, so a faulty endpoint can't make the server buffer without bound
/// (#1727).
const MAX_REPLY_BYTES: usize = 256 * 1024 * 1024;

impl Remote {
    /// Connect to `addr` (e.g. `127.0.0.1:7979`), failing fast when nothing is listening.
    pub fn connect(addr: &str) -> std::io::Result<Self> {
        let mut r = Self { addr: addr.to_string(), conn: None, next_id: 1, identity: None, stale: false, accept: None, nothing_listens: false };
        r.reconnect()?;
        Ok(r)
    }

    /// [`Remote::connect`], then make sure the program on `addr` is VansonCraft (`app.identity`),
    /// on this connection and on every later one: another app may listen on the same port (the
    /// default 7979 is also VectorCraft's), and its documents must never be edited by mistake.
    /// An app too old to answer `app.identity` is refused too: it can't check `expectDocument`.
    pub fn connect_verified(addr: &str) -> Result<Self, String> {
        Self::connect_checked(addr).map_err(|e| e.message)
    }

    /// [`Remote::connect_verified`] with the kind of failure: nothing listening (the app isn't
    /// running with `--control`), something that isn't VansonCraft, or anything else (VC-03).
    pub fn connect_checked(addr: &str) -> Result<Self, ConnectError> {
        let mut r = Self::connect(addr).map_err(|e| connect_error(addr, &e))?;
        r.identity = Some(Value::Null);
        if let Err(message) = r.verify() {
            r.conn = None;
            return Err(ConnectError { kind: ConnectErrorKind::NotVansonCraft, message });
        }
        Ok(r)
    }

    /// What the app said it is (`{name, appId, version, pid, instance}`), when connected with
    /// [`Remote::connect_verified`].
    pub fn identity(&self) -> Option<&Value> {
        self.identity.as_ref().filter(|v| !v.is_null())
    }

    /// Carry calls only through an app whose identity `accept` takes: checked now, and again on
    /// every new connection, before it carries anything. `mcp --launch` requires an app confined
    /// to the agent's folder (VC-17): without the check on reconnects, an app closed and opened
    /// again by hand without the folder would be driven as the first one was.
    pub(crate) fn require(&mut self, accept: Accept) -> Result<(), String> {
        let me = self.identity().cloned().unwrap_or(Value::Null);
        let checked = accept(&me);
        self.accept = Some(accept);
        if checked.is_err() {
            self.conn = None;
        }
        checked
    }

    /// Whether the last call failed because nothing listens on the address any more (the app was
    /// closed), so nothing was sent.
    pub(crate) fn found_nothing_listening(&self) -> bool {
        self.nothing_listens
    }

    /// This connection replaces `earlier`, which reached the app before it was closed: unless it
    /// reaches the same launch, every call that could change something is refused until the
    /// client inspected the new launch, as after a restart [`Remote::verify`] notices.
    pub(crate) fn follow(&mut self, earlier: &Remote) {
        let launch = |r: &Remote| r.identity().map(launch_of);
        if earlier.stale || launch(earlier) != launch(self) {
            self.stale = true;
        }
    }

    /// Ask the program on the current connection what it is, and refuse anything but VansonCraft.
    /// A VansonCraft of another launch than the one reached before (the app was restarted) sets
    /// `stale`, which `call` acts on.
    fn verify(&mut self) -> Result<(), String> {
        let before = self.identity().cloned();
        let id = self.next_id;
        self.next_id += 1;
        let line = json!({"id": id, "method": "app.identity", "params": {}}).to_string();
        let kept = self.conn.as_ref().and_then(|(_, s)| s.read_timeout().ok().flatten());
        if let Some((_, s)) = self.conn.as_ref() {
            s.set_read_timeout(Some(IDENTITY_TIMEOUT)).map_err(|e| e.to_string())?;
        }
        let reply = self.roundtrip(&line);
        if let Some((_, s)) = self.conn.as_ref() {
            let _ = s.set_read_timeout(kept); // Only lengthens the wait of later calls if it fails.
        }
        let not_ours = |why: String| {
            format!(
                "the program listening on {} is not VansonCraft ({why}); another app may hold this port, or a VansonCraft older than 0.25.0, which can't check documents: start VansonCraft 0.25.0 or later with --control <port> and connect to that port",
                self.addr
            )
        };
        let reply = reply.map_err(|e| {
            format!(
                "the program listening on {} did not say what it is within {} s (`app.identity`: {e}); if it is VansonCraft and busy, try again",
                self.addr,
                IDENTITY_TIMEOUT.as_secs()
            )
        })?;
        let v: Value = serde_json::from_str(reply.trim()).map_err(|_| not_ours("its answer is not JSON".into()))?;
        if v.get("id") != Some(&json!(id)) && v.get("id").is_some() {
            return Err(not_ours("its answer is not to app.identity".into()));
        }
        if v.get("ok").and_then(Value::as_bool) != Some(true) {
            let why = v.get("error").and_then(Value::as_str).unwrap_or("it refused app.identity");
            if v.get("id").is_none() {
                // The control server's own refusals (too many connections) carry no id.
                return Err(format!("the program at {} refused the connection: {why}", self.addr));
            }
            return Err(not_ours(format!("it answered app.identity with: {why}")));
        }
        let me = v.get("result").cloned().unwrap_or(Value::Null);
        match me.get("name").and_then(Value::as_str) {
            Some("VansonCraft") => {
                // Before the identity is kept: a refused app leaves the earlier one's, so the next
                // connection is compared with what the client last worked with.
                if let Some(accept) = &self.accept {
                    accept(&me)?;
                }
                if before.as_ref().is_some_and(|b| launch_of(b) != launch_of(&me)) {
                    self.stale = true;
                }
                self.identity = Some(me);
                Ok(())
            }
            Some(other) => Err(not_ours(format!("it says it is {other}"))),
            None => Err(not_ours("it gave no name".into())),
        }
    }

    pub fn addr(&self) -> &str {
        &self.addr
    }

    #[cfg(test)]
    pub(crate) fn connection_probe(&self) -> TcpStream {
        self.conn.as_ref().unwrap().1.try_clone().unwrap()
    }

    fn reconnect(&mut self) -> std::io::Result<()> {
        self.conn = None;
        let mut last = std::io::Error::new(std::io::ErrorKind::NotFound, format!("cannot resolve {}", self.addr));
        for sa in self.addr.to_socket_addrs()? {
            let limit = if sa.ip().is_loopback() { LOOPBACK_CONNECT } else { NETWORK_CONNECT };
            match TcpStream::connect_timeout(&sa, limit) {
                Ok(s) => {
                    s.set_nodelay(true).ok();
                    // The app answers within 60 s (its own timeout); leave headroom.
                    s.set_read_timeout(Some(Duration::from_secs(90))).ok();
                    let read = s.try_clone()?;
                    self.conn = Some((BufReader::new(read), s));
                    return Ok(());
                }
                Err(e) => last = e,
            }
        }
        Err(last)
    }

    /// A connection to carry the next call: the current one, or a new one whose program is asked
    /// what it is ([`Remote::connect_verified`]). Fails with nothing sent, and with no connection
    /// kept, when the app can't be reached or isn't VansonCraft.
    fn prepare_connection(&mut self) -> Result<(), String> {
        let ready = self.reach();
        if ready.is_err() {
            self.conn = None;
        }
        ready
    }

    /// Methods that only read, which go through after a restart: a client inspects with them.
    const READS: [&str; 11] = [
        "document.inspect",
        "document.node",
        "document.json",
        "engine.commands",
        "ui.inspect",
        "ui.screenshot",
        "ui.render",
        "ui.menu.list",
        "ui.contextMenu.list",
        "ui.tool.list",
        "ui.docking",
    ];

    fn reach(&mut self) -> Result<(), String> {
        if let Some((_, stream)) = self.conn.as_ref() {
            stream.set_nonblocking(true).map_err(|e| e.to_string())?;
            let probe = stream.peek(&mut [0]);
            stream.set_nonblocking(false).map_err(|e| e.to_string())?;
            match probe {
                // Closed by the app, or holding bytes nobody asked for (an app that explains why it
                // closes): either way no reply to the next request can be read from it.
                Ok(_) => self.conn = None,
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {}
                Err(_) => self.conn = None,
            }
        }
        if self.conn.is_none() {
            self.reconnect().map_err(|e| {
                self.nothing_listens = connect_error(&self.addr, &e).kind == ConnectErrorKind::NothingListens;
                format!("is not reachable: {e}")
            })?;
            // A new connection may reach another program than the first one did (the app was
            // closed and something else took the port): it is asked again.
            if self.identity.is_some() {
                self.verify()?;
            }
        }
        Ok(())
    }

    /// Wait until the app starts to answer, giving up when the call is cancelled
    /// ([`vansoncraft_engine::cancel`]): the app has no way to stop what it runs, but this server
    /// stops waiting for it (the connection is dropped, so a late answer can't be mistaken for
    /// the next call's). Without a cancellable call this is just the read the caller does next.
    fn wait_for_reply(stream: &TcpStream) -> std::io::Result<()> {
        const POLL: Duration = Duration::from_millis(100);
        const LIMIT: Duration = Duration::from_secs(90);
        if !vansoncraft_engine::cancel::is_cancellable() {
            return Ok(());
        }
        let start = std::time::Instant::now();
        let kept = stream.read_timeout()?;
        stream.set_read_timeout(Some(POLL))?;
        let outcome = loop {
            match stream.peek(&mut [0]) {
                // Bytes (or the end of the stream) to read now.
                Ok(_) => break Ok(()),
                Err(e) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => {
                    if vansoncraft_engine::cancel::is_cancelled() {
                        break Err(std::io::Error::new(
                            std::io::ErrorKind::Interrupted,
                            "cancelled; the app may still finish what it was asked, which can't be stopped from here",
                        ));
                    }
                    if start.elapsed() >= LIMIT {
                        break Err(e);
                    }
                }
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
                Err(e) => break Err(e),
            }
        };
        stream.set_read_timeout(kept)?;
        outcome
    }

    fn roundtrip(&mut self, line: &str) -> std::io::Result<String> {
        let Some((reader, writer)) = self.conn.as_mut() else {
            return Err(std::io::Error::new(std::io::ErrorKind::NotConnected, "not connected to the app"));
        };
        writer.write_all(line.as_bytes())?;
        writer.write_all(b"\n")?;
        writer.flush()?;
        Self::wait_for_reply(writer)?;
        let mut buf = Vec::new();
        if !crate::server::read_line_capped(reader, &mut buf, MAX_REPLY_BYTES)? {
            return Err(std::io::Error::new(std::io::ErrorKind::UnexpectedEof, "control channel closed"));
        }
        if buf.len() > MAX_REPLY_BYTES {
            // A faulty endpoint's endless line is refused rather than buffered: the connection is
            // dropped and the call reports uncertainty, as for any reply that never arrived whole.
            return Err(std::io::Error::new(std::io::ErrorKind::InvalidData, format!("control reply longer than {MAX_REPLY_BYTES} bytes")));
        }
        String::from_utf8(buf).map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))
    }
}

/// What a failed connect to `addr` means. On this computer, a refused connection, or one that
/// timed out (Windows retries a closed port), is VansonCraft not running with `--control`.
fn connect_error(addr: &str, e: &std::io::Error) -> ConnectError {
    use std::io::ErrorKind;
    let local = addr.to_socket_addrs().is_ok_and(|mut a| a.all(|sa| sa.ip().is_loopback()));
    let port = addr.rsplit(':').next().unwrap_or("7979");
    match e.kind() {
        ErrorKind::ConnectionRefused | ErrorKind::TimedOut if local => ConnectError {
            kind: ConnectErrorKind::NothingListens,
            message: format!(
                "nothing answers on {addr}: VansonCraft isn't running with `--control {port}`. Start it with `vansoncraft --control {port}`, or let the MCP server start it when needed (`mcp --connect {addr} --launch`)"
            ),
        },
        _ => ConnectError { kind: ConnectErrorKind::Unreachable, message: format!("{addr} is not reachable: {e}") },
    }
}

impl Remote {
    /// [`Backend::call`]. `peek`: the server's own `document.inspect` ([`Backend::peek_active`]),
    /// which leaves `stale` as it is, so the agent still has to look itself.
    fn send(&mut self, method: &str, params: Value, peek: bool) -> Result<Value, String> {
        self.nothing_listens = false;
        self.prepare_connection().map_err(|e| format!("VansonCraft app at {}: {e}; `{method}`: nothing was sent", self.addr))?;
        // After a restart every launch counts document uids and object ids from 1 again, so what
        // the client holds would name other documents and objects: nothing that could change
        // anything is sent until the client has inspected the new launch.
        if self.stale && !Self::READS.contains(&method) {
            return Err(format!(
                "VansonCraft app at {} was restarted: the documents, their uids and the object ids from before are gone (a new launch counts them from 1 again); `{method}`: nothing was sent. Call doc_inspect and work from what it shows",
                self.addr
            ));
        }
        let id = self.next_id;
        self.next_id += 1;
        let line = json!({"id": id, "method": method, "params": params}).to_string();
        let v: Value = self
            .roundtrip(&line)
            .and_then(|reply| {
                serde_json::from_str(reply.trim())
                    .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, format!("bad reply from app: {e}")))
            })
            .map_err(|e| {
                self.conn = None;
                format!("VansonCraft app at {}: `{method}` failed: {e}; operation may have completed; inspect state before retrying", self.addr)
            })?;
        if v.get("id").is_none() && v.get("ok").and_then(Value::as_bool) == Some(false) {
            // The app's refusals carry no id (too many connections, a line it would not read):
            // it ran nothing and closes the connection, so the next call starts a fresh one.
            self.conn = None;
            let why = v.get("error").and_then(Value::as_str).unwrap_or("unknown error");
            return Err(format!("VansonCraft app at {} refused `{method}`: {why}; nothing was run", self.addr));
        }
        if v.get("id") != Some(&json!(id)) {
            // Not the answer to this call: the stream is desynchronised (or the endpoint faulty),
            // so the connection is dropped and the next call starts a fresh one. The operation may
            // still have completed, as with any reply that never arrived whole (#1728).
            self.conn = None;
            return Err(format!(
                "VansonCraft app at {}: reply id mismatch (expected {id}); connection dropped; operation may have completed; inspect state before retrying",
                self.addr
            ));
        }
        if v.get("ok").and_then(Value::as_bool) == Some(true) {
            if method == "document.inspect" && !peek {
                // The client has seen the new launch's documents.
                self.stale = false;
            }
            Ok(v.get("result").cloned().unwrap_or(Value::Null))
        } else {
            Err(v.get("error").and_then(Value::as_str).unwrap_or("unknown error").to_string())
        }
    }
}

impl Backend for Remote {
    fn call(&mut self, method: &str, params: Value) -> Result<Value, String> {
        self.send(method, params, false)
    }

    fn has_ui(&self) -> bool {
        true
    }

    fn app(&self) -> Option<Value> {
        self.identity().cloned()
    }

    fn peek_active(&mut self) -> Result<Value, String> {
        self.send("document.inspect", json!({"depth": 0}), true)
    }

    fn describe(&self) -> String {
        match self.identity().and_then(|i| i.get("version")).and_then(Value::as_str) {
            Some(v) => format!("remote {} (VansonCraft {v})", self.addr),
            None => format!("remote {}", self.addr),
        }
    }
}
