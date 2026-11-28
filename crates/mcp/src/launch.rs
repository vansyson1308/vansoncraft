//! `mcp --connect ADDR --launch` (VC-17, ADR 0003): the server starts whether or not VansonCraft
//! runs, and the first tool call that needs the app starts it.
//!
//! - **Never a second window.** The app is started with `--agent-launch`. When VansonCraft is
//!   already open without the control port, that launch asks the open window instead, which asks
//!   the person whether an AI agent may control it, and exits. Only when no VansonCraft runs does
//!   the launch become the window.
//! - **Files only in one folder.** The app is started confined to [`Launch::root`] (by default
//!   `Documents/VansonCraft`). An app that answers on the port but isn't confined, or is confined
//!   to more than that folder, is refused: starting the server with `--launch` never gives an agent
//!   more than that folder.
//! - **A bounded wait.** The server waits [`Launch::wait`] (about 20 s) for the started app to
//!   answer, then gives up with what to do.
//!
//! Everything else is [`Remote`]'s: the identity check on every new connection, the refusal of a
//! program that isn't VansonCraft, never falling back to a headless session.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde_json::Value;

use crate::backend::{Backend, ConnectErrorKind, Remote};

/// How often the server looks for the started app while it waits.
const POLL: Duration = Duration::from_millis(200);
/// After a started app never answered, calls in this time only look for it: starting it again
/// would ask a person who hasn't answered the window's question yet once more for every call.
const PAUSE_AFTER_GIVING_UP: Duration = Duration::from_secs(60);

/// What [`Launching`] connects to, and how it starts the app.
pub struct Launch {
    /// The control port's address (`127.0.0.1:7979`).
    pub addr: String,
    /// The folder the agent's files are in: the app is started confined to it (read and write),
    /// and an app that reaches beyond it is refused.
    pub root: PathBuf,
    /// How long a started app has to answer.
    pub wait: Duration,
    /// Starts the app: in the command line, the desktop app beside it with `--agent-launch
    /// --control <port> --automation-read-root <root> --automation-write-root <root>`. What it
    /// returns tells, while the server waits, whether that launch has ended and how.
    pub start: Box<dyn FnMut() -> std::io::Result<Launched> + Send>,
}

/// Whether a started launch has ended: `None` while it runs (it is the window), `Some(true)` when
/// it ended well (it handed the question to a VansonCraft already open, whose person answers it),
/// `Some(false)` when it failed (an open VansonCraft didn't take the question, or the app couldn't
/// start).
pub type Launched = Box<dyn Fn() -> Option<bool> + Send>;

/// A [`Backend`] that reaches VansonCraft at [`Launch::addr`], starting it when nothing answers.
pub struct Launching {
    launch: Launch,
    remote: Option<Remote>,
    /// When a started app last never answered, and what the call was told then
    /// ([`PAUSE_AFTER_GIVING_UP`]).
    gave_up: Option<(Instant, String)>,
    /// The connection to an app that was closed since, until a new one follows it
    /// ([`Remote::follow`]): kept while starting the app again fails, so whichever app is reached
    /// later is still compared with the launch the client worked with.
    earlier: Option<Remote>,
}

impl Launching {
    pub fn new(launch: Launch) -> Self {
        Self { launch, remote: None, gave_up: None, earlier: None }
    }

    /// The app, connected, checked, and confined to the root; started first when nothing answers.
    /// The folder check is kept on the connection, which asks it again of every app a reconnect
    /// reaches ([`Remote::require`]).
    fn ensure(&mut self) -> Result<&mut Remote, String> {
        if self.remote.is_none() {
            let mut remote = match Remote::connect_checked(&self.launch.addr) {
                Ok(r) => r,
                Err(e) if e.kind == ConnectErrorKind::NothingListens => self.start_and_wait()?,
                Err(e) => return Err(e.message),
            };
            let (addr, root) = (self.launch.addr.clone(), self.launch.root.clone());
            remote.require(Box::new(move |me| confined(me, &addr, &root)))?;
            if let Some(earlier) = self.earlier.take() {
                remote.follow(&earlier);
            }
            self.gave_up = None;
            self.remote = Some(remote);
        }
        self.remote.as_mut().ok_or_else(|| "not connected to VansonCraft".to_string())
    }

    fn start_and_wait(&mut self) -> Result<Remote, String> {
        let addr = self.launch.addr.clone();
        if let Some((when, why)) = &self.gave_up
            && when.elapsed() < PAUSE_AFTER_GIVING_UP
        {
            let left = PAUSE_AFTER_GIVING_UP.saturating_sub(when.elapsed()).as_secs().max(1);
            return Err(format!("{why} (VansonCraft isn't started again for another {left} s)"));
        }
        let port = addr.rsplit(':').next().unwrap_or("7979").to_string();
        let launched = (self.launch.start)().map_err(|e| format!("can't start VansonCraft to answer on {addr}: {e}"))?;
        let by_hand = format!(
            "open VansonCraft with `vansoncraft --control {port} --automation-read-root \"{root}\" --automation-write-root \"{root}\"`, or see `vansoncraft-cli doctor`",
            root = self.launch.root.display()
        );
        let deadline = Instant::now() + self.launch.wait;
        loop {
            match Remote::connect_checked(&addr) {
                Ok(r) => return Ok(r),
                Err(e) if e.kind != ConnectErrorKind::NothingListens => return Err(e.message),
                Err(_) => {}
            }
            // A launch that failed won't answer: a VansonCraft already open didn't take the
            // question (it may listen on another control port already), or the app didn't start.
            let why = match launched() {
                Some(false) => Some(format!(
                    "VansonCraft was started to answer on {addr}, but it stopped: a VansonCraft already open didn't take the question whether the AI agent may control it (it may already listen on another control port; see its log). Close VansonCraft and try again, or {by_hand}"
                )),
                _ if Instant::now() >= deadline => Some(match launched() {
                    // The launch handed the question to the open window and ended.
                    Some(true) => format!(
                        "VansonCraft is open and asks whether the AI agent may control it (“Let an AI agent control VansonCraft?”), not answered after {} s: answer it in the VansonCraft window and try again",
                        self.launch.wait.as_secs()
                    ),
                    _ => format!("VansonCraft was started but doesn't answer on {addr} after {} s: {by_hand}", self.launch.wait.as_secs()),
                }),
                _ => None,
            };
            if let Some(why) = why {
                self.gave_up = Some((Instant::now(), why.clone()));
                return Err(why);
            }
            std::thread::sleep(POLL);
        }
    }
}

/// Refuse the app whose identity is `me` unless every folder it reads and writes is inside `root`:
/// an app started by hand without roots, or with wider ones, would give the agent more.
fn confined(me: &Value, addr: &str, root: &Path) -> Result<(), String> {
    let version = me.get("version").and_then(Value::as_str).unwrap_or("?");
    let restart = || {
        format!(
            "close it and let the MCP server start it, or start it with `--automation-read-root \"{r}\" --automation-write-root \"{r}\"`",
            r = root.display()
        )
    };
    let Some(roots) = me.get("automationRoots") else {
        return Err(format!(
            "VansonCraft {version} on {addr} doesn't say which folders it reads and writes, which `--launch` needs: update VansonCraft, or use `mcp --connect {addr}` without `--launch`"
        ));
    };
    let list = |k: &str| -> Vec<PathBuf> {
        roots.get(k).and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).map(PathBuf::from).collect()
    };
    if roots.is_null() {
        return Err(format!(
            "VansonCraft on {addr} may read and write files anywhere, and an agent started with `--launch` works only in {}: {}",
            root.display(),
            restart()
        ));
    }
    let (read, write) = (list("read"), list("write"));
    // An app confined with no folder of a kind may do nothing of that kind: it reaches no more than
    // the folder, but the agent couldn't open or save its files there.
    let none = match (read.is_empty(), write.is_empty()) {
        (true, true) => Some("may neither open nor save files"),
        (true, false) => Some("may open no files"),
        (false, true) => Some("may save no files"),
        (false, false) => None,
    };
    if let Some(none) = none {
        return Err(format!("VansonCraft on {addr} {none}, which an agent started with `--launch` does in {}: {}", root.display(), restart()));
    }
    let base = real(root);
    if let Some(wide) = read.iter().chain(&write).find(|r| !real(r).starts_with(&base)) {
        return Err(format!(
            "VansonCraft on {addr} reaches {}, outside {}, where an agent started with `--launch` works: {}",
            wide.display(),
            root.display(),
            restart()
        ));
    }
    Ok(())
}

/// `p` with links and `..` resolved where it exists, else as given.
fn real(p: &Path) -> PathBuf {
    std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf())
}

impl Backend for Launching {
    fn call(&mut self, method: &str, params: Value) -> Result<Value, String> {
        let result = self.ensure()?.call(method, params.clone());
        match result {
            // The app was closed since (nothing listens, so nothing was sent): start it again,
            // once. The new launch has other documents and ids than the client holds, so it is
            // treated as a restart: only reads go through until the client inspected it.
            Err(_) if self.remote.as_ref().is_some_and(Remote::found_nothing_listening) => {
                self.earlier = self.remote.take();
                self.ensure()?.call(method, params)
            }
            other => other,
        }
    }

    fn has_ui(&self) -> bool {
        true
    }

    fn describe(&self) -> String {
        match &self.remote {
            Some(r) => format!("{} (started when needed; files in {})", r.describe(), self.launch.root.display()),
            None => format!("remote {} (started when needed; files in {})", self.launch.addr, self.launch.root.display()),
        }
    }

    fn app(&self) -> Option<Value> {
        self.remote.as_ref().and_then(Remote::identity).cloned()
    }

    fn prepare(&mut self) -> Result<(), String> {
        self.ensure().map(drop)
    }

    fn peek_active(&mut self) -> Result<Value, String> {
        self.ensure()?.peek_active()
    }
}
