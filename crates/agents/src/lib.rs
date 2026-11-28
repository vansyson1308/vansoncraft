//! Connect AI agents' MCP clients (Claude Desktop, Claude Code, Codex) to VansonCraft, shared by
//! `vansoncraft-cli setup`, the Windows installer and Help › Connect AI… in the app (VC-01).
//!
//! - [`connect`] adds or replaces the `vansoncraft` server of one client, and [`disconnect`] takes
//!   it out. Claude Code and Codex are changed through their own command line (`claude mcp add`,
//!   `codex mcp add`) when it is installed and its `--help` shows the syntax VansonCraft uses;
//!   otherwise, and for Claude Desktop, which has none, the settings file is edited as text
//!   ([`jsonedit`], [`tomledit`]: only VansonCraft's entry changes, VC-04).
//! - A file is written atomically, after a backup beside it, and read back: when another program
//!   (a running Claude Code) wrote it in between, the change is made again on what it wrote, a
//!   few times at most.
//! - [`Owned`] records what was written for whom (by hash). [`disconnect_owned`], run when
//!   VansonCraft is uninstalled, removes an entry only while it is still exactly what was written;
//!   one the user changed since is left, and the report says so.
//! - [`extensions`] lists Claude Desktop's extensions (VC-05), without changing them.
#![forbid(unsafe_code)]

pub mod extensions;
pub mod jsonedit;
mod owned;
mod process;
pub mod tomledit;

use std::path::{Path, PathBuf};

use serde_json::{Value, json};

pub use owned::{Owned, disconnect_owned, entry_hash, read as read_record, record_path, remember};

/// The name VansonCraft's server is registered under in every client.
pub const NAME: &str = "vansoncraft";
/// The largest settings file read (Claude Code's `~/.claude.json` keeps history and grows).
pub const MAX_SETTINGS_BYTES: u64 = 64 << 20;
/// How many times a write that another program overwrote is made again.
const ATTEMPTS: u32 = 4;

/// An MCP client VansonCraft can be connected to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Client {
    ClaudeDesktop,
    ClaudeCode,
    Codex,
}

impl Client {
    pub const ALL: [Client; 3] = [Client::ClaudeDesktop, Client::ClaudeCode, Client::Codex];

    /// The name the command line and the installer use (`claude-desktop`).
    pub fn id(self) -> &'static str {
        match self {
            Client::ClaudeDesktop => "claude-desktop",
            Client::ClaudeCode => "claude-code",
            Client::Codex => "codex",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Client::ClaudeDesktop => "Claude Desktop",
            Client::ClaudeCode => "Claude Code",
            Client::Codex => "Codex",
        }
    }

    pub fn from_id(id: &str) -> Option<Client> {
        Client::ALL.into_iter().find(|c| c.id() == id)
    }

    /// The client's own command line program, for the clients that have one.
    fn program(self) -> Option<&'static str> {
        match self {
            Client::ClaudeDesktop => None,
            Client::ClaudeCode => Some("claude"),
            Client::Codex => Some("codex"),
        }
    }

    /// Where in its settings file the server is: the JSON keys of [`jsonedit`], or Codex's table.
    fn json_path(self) -> Option<[&'static str; 2]> {
        match self {
            Client::ClaudeDesktop | Client::ClaudeCode => Some(["mcpServers", NAME]),
            Client::Codex => None,
        }
    }

    /// What the restart after a change takes, said after it.
    pub fn restart_hint(self) -> &'static str {
        match self {
            Client::ClaudeDesktop => "quit Claude Desktop completely and start it again",
            Client::ClaudeCode => "start a new Claude Code session (or run /mcp in one)",
            Client::Codex => "start a new Codex session (or restart the extension)",
        }
    }
}

/// The places on this computer that settings and programs are looked up in: the environment, or
/// a test's own folders.
#[derive(Debug, Clone, Default)]
pub struct Places {
    pub home: Option<PathBuf>,
    /// `%APPDATA%` (Windows).
    pub app_data: Option<PathBuf>,
    /// `%LOCALAPPDATA%` (Windows).
    pub local_app_data: Option<PathBuf>,
    /// `$CODEX_HOME`, when set.
    pub codex_home: Option<PathBuf>,
    /// `$XDG_DATA_HOME`, when set (Linux).
    pub xdg_data_home: Option<PathBuf>,
    /// The folders programs are looked up in (`PATH`).
    pub path: Vec<PathBuf>,
    /// Use the clients' own command lines when they are installed.
    pub client_programs: bool,
    /// Settings files named instead of the usual ones (`setup --config FILE`). A client whose
    /// file is named is changed in that file, never through its own command line, which would
    /// change its usual one.
    pub settings_files: Vec<(Client, PathBuf)>,
}

impl Places {
    /// This computer's places, from the environment.
    pub fn from_env() -> Places {
        let env = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from);
        Places {
            home: env(if cfg!(windows) { "USERPROFILE" } else { "HOME" }),
            app_data: env("APPDATA"),
            local_app_data: env("LOCALAPPDATA"),
            codex_home: env("CODEX_HOME"),
            xdg_data_home: env("XDG_DATA_HOME"),
            path: std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default(),
            client_programs: true,
            settings_files: vec![],
        }
    }

    /// `client`'s settings file.
    ///
    /// - Claude Desktop: `%APPDATA%\Claude\claude_desktop_config.json` on Windows (or the
    ///   Microsoft Store copy's folder when only that one exists), `~/Library/Application
    ///   Support/Claude/…` on macOS, `~/.config/Claude/…` on Linux.
    /// - Claude Code: `~/.claude.json` (its user-scope servers).
    /// - Codex: `$CODEX_HOME/config.toml`, else `~/.codex/config.toml`.
    pub fn settings_file(&self, client: Client) -> Option<PathBuf> {
        const FILE: &str = "claude_desktop_config.json";
        if let Some((_, named)) = self.settings_files.iter().find(|(c, _)| *c == client) {
            return Some(named.clone());
        }
        match client {
            Client::ClaudeDesktop => self.claude_desktop_folder().map(|d| d.join(FILE)),
            Client::ClaudeCode => self.home.as_ref().map(|h| h.join(".claude.json")),
            Client::Codex => self.codex_home.clone().or_else(|| self.home.as_ref().map(|h| h.join(".codex"))).map(|d| d.join("config.toml")),
        }
    }

    /// Claude Desktop's settings folder ([`Places::settings_file`]).
    pub fn claude_desktop_folder(&self) -> Option<PathBuf> {
        if cfg!(windows) {
            let roaming = self.app_data.as_ref().map(|p| p.join("Claude"));
            let store = self
                .local_app_data
                .as_ref()
                .map(|p| p.join("Packages").join("Claude_pzs8sxrjxfjjc").join("LocalCache").join("Roaming").join("Claude"));
            return match (roaming, store) {
                (Some(r), Some(s)) if !r.is_dir() && s.is_dir() => Some(s),
                (Some(r), _) => Some(r),
                (None, s) => s,
            };
        }
        let home = self.home.as_ref()?;
        Some(if cfg!(target_os = "macos") { home.join("Library/Application Support/Claude") } else { home.join(".config/Claude") })
    }

    /// The program `name` on [`Places::path`] (with `.exe` and `.cmd` on Windows).
    pub fn find_program(&self, name: &str) -> Option<PathBuf> {
        let names: Vec<String> = if cfg!(windows) { vec![format!("{name}.exe"), format!("{name}.cmd")] } else { vec![name.to_string()] };
        self.path.iter().flat_map(|dir| names.iter().map(move |n| dir.join(n))).find(|c| c.is_file())
    }
}

/// Whether `client` is installed for this user, and what tells.
#[derive(Debug, Clone, PartialEq)]
pub struct Detected {
    pub client: Client,
    pub installed: bool,
    /// The settings file, where it is or would be.
    pub settings: Option<PathBuf>,
    /// The client's own command line program, when found.
    pub program: Option<PathBuf>,
}

/// Whether `client` is installed: its settings (or their folder) exist, or its program is found.
pub fn detect(client: Client, places: &Places) -> Detected {
    let settings = places.settings_file(client);
    let program = client.program().and_then(|p| places.find_program(p));
    let installed = program.is_some()
        || settings.as_ref().is_some_and(|f| f.is_file() || (client != Client::ClaudeCode && f.parent().is_some_and(Path::is_dir)))
        || (client == Client::ClaudeCode && places.home.as_ref().is_some_and(|h| h.join(".claude").is_dir()));
    Detected { client, installed, settings, program }
}

/// What a client runs: VansonCraft's command line and its MCP arguments.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub command: String,
    pub args: Vec<String>,
}

impl Entry {
    /// The entry for the desktop app on `port`: `<cli> mcp --connect 127.0.0.1:<port>`.
    pub fn desktop(cli: &Path, port: u16) -> Entry {
        Entry { command: cli.display().to_string(), args: vec!["mcp".into(), "--connect".into(), format!("127.0.0.1:{port}")] }
    }

    /// The entry as `client`'s settings file holds it (Claude Code adds the transport and an
    /// empty environment, as `claude mcp add` writes it).
    pub fn json_for(&self, client: Client) -> Value {
        match client {
            Client::ClaudeCode => json!({"type": "stdio", "command": self.command, "args": self.args, "env": {}}),
            _ => json!({"command": self.command, "args": self.args}),
        }
    }

    /// Whether `v`, a client's entry, runs this program with these arguments (other keys aside).
    pub fn matches(&self, v: &Value) -> bool {
        let args: Option<Vec<&str>> = v.get("args").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).collect());
        v.get("command").and_then(Value::as_str) == Some(self.command.as_str()) && args == Some(self.args.iter().map(String::as_str).collect())
    }
}

/// What a change did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Done {
    Added,
    Replaced,
    /// The entry was already there as asked.
    Unchanged,
    Removed,
    /// There was no entry to remove.
    Absent,
    /// The entry was changed since VansonCraft wrote it, so it was left ([`disconnect_owned`]).
    LeftChanged,
}

/// How a change was made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Via {
    /// The settings file, edited as text.
    File,
    /// The client's own command line (the program run).
    Program(PathBuf),
}

/// What [`connect`] or [`disconnect`] did for one client.
#[derive(Debug, Clone, PartialEq)]
pub struct Report {
    pub client: Client,
    pub settings: PathBuf,
    pub done: Done,
    pub via: Via,
    /// A copy of the settings file as it was before the change.
    pub backup: Option<PathBuf>,
    /// The entry as the settings file now holds it, after [`connect`].
    pub entry: Option<Value>,
    /// Other entries that run a `vansoncraft-cli` (older copies?), and other notes.
    pub notes: Vec<String>,
}

/// Add or replace `client`'s `vansoncraft` server with `entry`.
pub fn connect(client: Client, entry: &Entry, places: &Places) -> Result<Report, String> {
    let settings = places.settings_file(client).ok_or_else(|| format!("can't tell where {} keeps its settings", client.label()))?;
    let before = read_entry(client, &settings)?;
    let notes = others_running_vansoncraft(client, &settings);
    if before.as_ref().is_some_and(|v| entry.matches(v)) {
        return Ok(Report { client, settings, done: Done::Unchanged, via: Via::File, backup: None, entry: before, notes });
    }
    let done = if before.is_some() { Done::Replaced } else { Done::Added };
    let (via, backup) = match program_for(client, places) {
        Some(program) => (Via::Program(program.clone()), run_program_change(client, &program, &settings, Some(entry), before.is_some())?),
        None => (Via::File, write_settings(client, &settings, Some(entry))?),
    };
    let now = read_entry(client, &settings)?;
    if !now.as_ref().is_some_and(|v| entry.matches(v)) {
        return Err(format!(
            "{} still doesn't run VansonCraft after the change: read back from {}, its `{NAME}` entry is {}",
            client.label(),
            settings.display(),
            now.map_or("missing".into(), |v| v.to_string())
        ));
    }
    Ok(Report { client, settings, done, via, backup, entry: now, notes })
}

/// Remove `client`'s `vansoncraft` server, whatever it runs.
pub fn disconnect(client: Client, places: &Places) -> Result<Report, String> {
    let settings = places.settings_file(client).ok_or_else(|| format!("can't tell where {} keeps its settings", client.label()))?;
    if read_entry(client, &settings)?.is_none() {
        return Ok(Report { client, settings, done: Done::Absent, via: Via::File, backup: None, entry: None, notes: vec![] });
    }
    let (via, backup) = match program_for(client, places) {
        Some(program) => (Via::Program(program.clone()), run_program_change(client, &program, &settings, None, true)?),
        None => (Via::File, write_settings(client, &settings, None)?),
    };
    if read_entry(client, &settings)?.is_some() {
        return Err(format!("{} still has a `{NAME}` server after removing it ({})", client.label(), settings.display()));
    }
    Ok(Report { client, settings, done: Done::Removed, via, backup, entry: None, notes: vec![] })
}

/// `client`'s `vansoncraft` entry in `settings`, if it has one (`Ok(None)` when the file is
/// missing too).
pub fn read_entry(client: Client, settings: &Path) -> Result<Option<Value>, String> {
    let Some(text) = read_settings(settings)? else { return Ok(None) };
    match client.json_path() {
        Some(path) => Ok(jsonedit::get(&jsonedit::parse(&text).map_err(|e| in_file(settings, &e))?, &path).cloned()),
        None => {
            let t = tomledit::parse(&text).map_err(|e| in_file(settings, &e))?;
            Ok(tomledit::get(&t, NAME).map(|v| serde_json::to_value(v).unwrap_or(Value::Null)))
        }
    }
}

fn in_file(settings: &Path, e: &str) -> String {
    format!("{}: {e}", settings.display())
}

/// The text of `settings`, `None` when it doesn't exist.
fn read_settings(settings: &Path) -> Result<Option<String>, String> {
    match std::fs::metadata(settings) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("can't read {}: {e}", settings.display())),
        Ok(m) if m.len() > MAX_SETTINGS_BYTES => return Err(format!("{} is larger than {} MB", settings.display(), MAX_SETTINGS_BYTES >> 20)),
        Ok(_) => {}
    }
    std::fs::read_to_string(settings).map(Some).map_err(|e| format!("can't read {}: {e}", settings.display()))
}

/// Other entries of `client`'s settings that run a `vansoncraft-cli`, as notes.
fn others_running_vansoncraft(client: Client, settings: &Path) -> Vec<String> {
    let Ok(Some(text)) = read_settings(settings) else { return vec![] };
    let servers: Vec<(String, Value)> = match client.json_path() {
        Some(_) => {
            jsonedit::parse(&text).ok().and_then(|v| v.get("mcpServers")?.as_object().cloned()).map(|m| m.into_iter().collect()).unwrap_or_default()
        }
        None => tomledit::parse(&text)
            .ok()
            .and_then(|t| t.get("mcp_servers")?.as_table().cloned())
            .map(|m| m.into_iter().map(|(k, v)| (k, serde_json::to_value(v).unwrap_or(Value::Null))).collect())
            .unwrap_or_default(),
    };
    servers
        .into_iter()
        .filter(|(k, v)| k != NAME && runs_vansoncraft(v))
        .map(|(k, _)| format!("`{k}` also runs vansoncraft-cli: remove it if it is an older copy of this entry"))
        .collect()
}

/// Whether a client's server entry runs a `vansoncraft-cli`.
pub fn runs_vansoncraft(v: &Value) -> bool {
    v.get("command").and_then(Value::as_str).is_some_and(|c| {
        // Either separator: a Windows path read on another system still names its program.
        let file = c.rsplit(['/', '\\']).next().unwrap_or(c).to_lowercase();
        file == "vansoncraft-cli" || file == "vansoncraft-cli.exe"
    })
}

/// The client's own program, when it should make the change: installed, wanted, and its `--help`
/// shows the syntax used.
fn program_for(client: Client, places: &Places) -> Option<PathBuf> {
    if !places.client_programs || places.settings_files.iter().any(|(c, _)| *c == client) {
        return None;
    }
    let program = places.find_program(client.program()?)?;
    let help = process::run(&program, &["mcp", "add", "--help"]).ok()?;
    let knows = match client {
        Client::ClaudeCode => help.contains("--scope") && help.contains("--transport"),
        Client::Codex => help.contains("add") && help.contains("--"),
        Client::ClaudeDesktop => false,
    };
    knows.then_some(program)
}

/// Make the change with the client's program: remove the entry first when there is one (an add
/// of a name it has fails), then add `entry` unless removing. Returns the backup made first.
fn run_program_change(client: Client, program: &Path, settings: &Path, entry: Option<&Entry>, had: bool) -> Result<Option<PathBuf>, String> {
    let backup = back_up(settings)?;
    let scope: &[&str] = if client == Client::ClaudeCode { &["--scope", "user"] } else { &[] };
    if had {
        let mut args = vec!["mcp", "remove"];
        args.extend_from_slice(scope);
        args.push(NAME);
        process::run(program, &args)?;
    }
    if let Some(e) = entry {
        let mut args: Vec<&str> = vec!["mcp", "add"];
        args.extend_from_slice(scope);
        if client == Client::ClaudeCode {
            args.extend_from_slice(&["--transport", "stdio"]);
        }
        args.extend_from_slice(&[NAME, "--", e.command.as_str()]);
        args.extend(e.args.iter().map(String::as_str));
        process::run(program, &args)?;
    }
    Ok(backup)
}

/// Write `entry` (or remove it, for `None`) into `client`'s settings file as text. Returns the
/// backup of the file as it was. When another program changed the file in between, the change
/// is made again on what it wrote ([`ATTEMPTS`] times at most).
pub fn write_settings(client: Client, settings: &Path, entry: Option<&Entry>) -> Result<Option<PathBuf>, String> {
    let mut backup = None;
    for attempt in 1..=ATTEMPTS {
        let before = read_settings(settings)?;
        let text = before.clone().unwrap_or_default();
        let edited = match (client.json_path(), entry) {
            (Some(path), Some(e)) => jsonedit::set(&text, &path, &e.json_for(client)),
            (Some(path), None) => jsonedit::remove(&text, &path),
            (None, Some(e)) => tomledit::set(&text, NAME, &tomledit::Server { command: &e.command, args: &e.args }),
            (None, None) => tomledit::remove(&text, NAME),
        }
        .map_err(|e| in_file(settings, &e))?;
        let Some(edited) = edited else { return Ok(backup) };
        if backup.is_none() {
            backup = back_up(settings)?;
        }
        // Written beside the file, then put in its place, unless the file changed meanwhile.
        if !replace_if_unchanged(settings, before.as_deref(), edited.as_bytes())? {
            std::thread::sleep(std::time::Duration::from_millis(50 * u64::from(attempt)));
            continue;
        }
        let now = read_entry(client, settings)?;
        let wanted = match entry {
            Some(e) => now.as_ref().is_some_and(|v| e.matches(v)),
            None => now.is_none(),
        };
        if wanted {
            return Ok(backup);
        }
        std::thread::sleep(std::time::Duration::from_millis(50 * u64::from(attempt)));
    }
    Err(format!("{} kept changing while VansonCraft wrote it: quit {} and try again", settings.display(), client.label()))
}

/// A copy of `settings` beside it (`<name>.vansoncraft-backup-<UTC time>`), when it exists.
fn back_up(settings: &Path) -> Result<Option<PathBuf>, String> {
    if !settings.is_file() {
        return Ok(None);
    }
    let backup = backup_name(settings);
    std::fs::copy(settings, &backup).map_err(|e| format!("can't back {} up: {e}; nothing was changed", settings.display()))?;
    Ok(Some(backup))
}

/// A backup name beside `path` that no file has yet: `<name>.vansoncraft-backup-<UTC time>[-n]`.
pub fn backup_name(path: &Path) -> PathBuf {
    let since = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
    let stamp = i64::try_from(since.as_secs())
        .ok()
        .and_then(|secs| chrono::DateTime::<chrono::Utc>::from_timestamp(secs, since.subsec_nanos()))
        .map(|t| t.format("%Y%m%d-%H%M%S%.3fZ").to_string())
        .unwrap_or_else(|| "unknown-time".into());
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let mut candidate = path.with_file_name(format!("{name}.vansoncraft-backup-{stamp}"));
    let mut n = 1;
    while candidate.exists() && n < 1000 {
        n += 1;
        candidate = path.with_file_name(format!("{name}.vansoncraft-backup-{stamp}-{n}"));
    }
    candidate
}

/// Put `bytes` in place of `path` (written beside it first, with its permissions), unless the
/// file no longer holds `expected` (`None`: no file). `Ok(false)` when it changed meanwhile.
fn replace_if_unchanged(path: &Path, expected: Option<&str>, bytes: &[u8]) -> Result<bool, String> {
    let dir = path.parent().filter(|d| !d.as_os_str().is_empty()).unwrap_or(Path::new("."));
    std::fs::create_dir_all(dir).map_err(|e| format!("can't make {}: {e}", dir.display()))?;
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let tmp = dir.join(format!(".{name}.vansoncraft-{}.tmp", std::process::id()));
    let written = (|| -> std::io::Result<()> {
        use std::io::Write as _;
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        if let Ok(m) = std::fs::metadata(path) {
            std::fs::set_permissions(&tmp, m.permissions())?;
        }
        Ok(())
    })();
    if let Err(e) = written {
        // The temporary file is ours; a failure to remove it only leaves it behind.
        let _ = std::fs::remove_file(&tmp);
        return Err(format!("can't write {}: {e}; nothing was changed", path.display()));
    }
    if read_settings(path)?.as_deref() != expected {
        let _ = std::fs::remove_file(&tmp);
        return Ok(false);
    }
    std::fs::rename(&tmp, path).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        format!("can't write {}: {e}; nothing was changed", path.display())
    })?;
    Ok(true)
}

#[cfg(test)]
mod tests;
