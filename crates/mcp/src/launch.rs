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
    /// --control <port> --automation-read-root <root> --automation-write-root <root>`.
    pub start: Box<dyn FnMut() -> std::io::Result<()> + Send>,
}

/// A [`Backend`] that reaches VansonCraft at [`Launch::addr`], starting it when nothing answers.
pub struct Launching {
    launch: Launch,
    remote: Option<Remote>,
}

impl Launching {
    pub fn new(launch: Launch) -> Self {
        Self { launch, remote: None }
    }

    /// The app, connected, checked, and confined to the root; started first when nothing answers.
    fn ensure(&mut self) -> Result<&mut Remote, String> {
        if self.remote.is_none() {
            let remote = match Remote::connect_checked(&self.launch.addr) {
                Ok(r) => r,
                Err(e) if e.kind == ConnectErrorKind::NothingListens => self.start_and_wait()?,
                Err(e) => return Err(e.message),
            };
            confined(&remote, &self.launch.addr, &self.launch.root)?;
            self.remote = Some(remote);
        }
        self.remote.as_mut().ok_or_else(|| "not connected to VansonCraft".to_string())
    }

    fn start_and_wait(&mut self) -> Result<Remote, String> {
        let addr = self.launch.addr.clone();
        let port = addr.rsplit(':').next().unwrap_or("7979").to_string();
        (self.launch.start)().map_err(|e| format!("can't start VansonCraft to answer on {addr}: {e}"))?;
        let deadline = Instant::now() + self.launch.wait;
        loop {
            match Remote::connect_checked(&addr) {
                Ok(r) => return Ok(r),
                Err(e) if e.kind == ConnectErrorKind::NothingListens && Instant::now() < deadline => std::thread::sleep(POLL),
                Err(e) if e.kind == ConnectErrorKind::NothingListens => {
                    return Err(format!(
                        "VansonCraft was started but doesn't answer on {addr} after {} s. If VansonCraft was already open, answer its question “Let an AI agent control VansonCraft?” and try again. Otherwise open VansonCraft with `vansoncraft --control {port} --automation-read-root \"{root}\" --automation-write-root \"{root}\"`, or see `vansoncraft-cli doctor`",
                        self.launch.wait.as_secs(),
                        root = self.launch.root.display()
                    ));
                }
                Err(e) => return Err(e.message),
            }
        }
    }
}

/// Refuse the app `remote` reached unless every folder it reads and writes is inside `root`: an
/// app started by hand without roots, or with wider ones, would give the agent more.
fn confined(remote: &Remote, addr: &str, root: &Path) -> Result<(), String> {
    let me = remote.identity().cloned().unwrap_or(Value::Null);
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
    let (read, write) = (list("read"), list("write"));
    if roots.is_null() || read.is_empty() || write.is_empty() {
        return Err(format!(
            "VansonCraft on {addr} may read and write files anywhere, and an agent started with `--launch` works only in {}: {}",
            root.display(),
            restart()
        ));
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
            // The app was closed since (its connection is gone before anything was sent): start it
            // again, once.
            Err(e) if e.contains("is not reachable") => {
                self.remote = None;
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
}
