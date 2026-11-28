//! `vansoncraft-cli setup` and `vansoncraft-cli doctor`: connect an AI agent's MCP client to this
//! copy of VansonCraft, and check that the connection works.
//!
//! `setup CLIENT` builds the server entry from where this program is installed, so a client never
//! points at a build folder or a temporary download. `--apply` writes it and `--remove` takes it
//! out, through `vansoncraft_agents`: Claude Code and Codex through their own command line when it
//! is installed, otherwise (and for Claude Desktop, which has none) by editing the settings file in
//! place, where only VansonCraft's entry changes, after a backup beside it. An installer runs
//! `setup CLIENT --apply --record --if-installed` and, on uninstall, `setup --remove-recorded`,
//! which takes out only the entries it wrote that nobody changed since.
//!
//! `doctor` reports this program, the desktop app beside it, the headless engine (one drawing and
//! preview), what listens on the control port, every client entry that names VansonCraft, and
//! Claude Desktop's extensions.

use std::path::{Path, PathBuf};
use std::time::Instant;

use serde_json::{Value, json};
use vansoncraft_agents::{Client, Done, Entry, Places, Report, Via, extensions, jsonedit};
use vansoncraft_mcp::{Backend, DEFAULT_ADDR, Headless, Remote};

/// The name the server is registered under in every client.
const NAME: &str = vansoncraft_agents::NAME;

const SETUP_USAGE: &str = "\
vansoncraft-cli setup CLIENT [--desktop [--port N] [--no-launch] | --headless --folder DIR...] [--apply | --remove] [--config FILE] [--file] [--record] [--if-installed]
vansoncraft-cli setup --remove-recorded
  CLIENT: claude-desktop, claude-code or codex.
  --desktop (default): the agent draws in the VansonCraft window, on port N (--port, default 7979).
    The entry has --launch: the MCP server starts VansonCraft when the agent needs it, confined to
    Documents/VansonCraft, and an open VansonCraft asks you first. --no-launch: the window must
    already run with `vansoncraft --control N`, as before 0.26.0, and always on macOS.
  --headless --folder DIR: the agent draws in a session of its own, with no window, and may read and
    write files only inside DIR (give --folder more than once for more folders; missing ones are made).
  Without --apply, prints the entry and how to add it.
  --apply adds it to the client (replacing a `vansoncraft` entry there), --remove takes it out.
    Claude Code and Codex: through their own `claude mcp` / `codex mcp` command when it is installed.
    Otherwise, and for Claude Desktop, the settings file is edited in place: only VansonCraft's
    entry changes, and a backup of the file is kept beside it.
  --config FILE: the client's settings file is FILE (edited in place).
  --file: edit the settings file even when the client's own command is installed.
  --record: remember the entry written, so that `setup --remove-recorded` (run when VansonCraft is
    uninstalled) takes it out again, but only while it is still as written.
  --if-installed: do nothing, and succeed, when the client is not installed for this user.";

pub fn setup(args: &[String]) -> Result<(), String> {
    if args.iter().any(|a| a == "-h" || a == "--help") || args.is_empty() {
        outln!("{SETUP_USAGE}");
        return Ok(());
    }
    if args.first().is_some_and(|a| a == "--remove-recorded") {
        if let Some(extra) = args.get(1) {
            return Err(format!("--remove-recorded takes no other option (`{extra}`)"));
        }
        return remove_recorded(&Places::from_env());
    }
    let mut it = args.iter();
    let name = it.next().cloned().unwrap_or_default();
    let (mut headless, mut desktop, mut apply, mut remove) = (false, false, false, false);
    let (mut file_only, mut record, mut if_installed, mut no_launch) = (false, false, false, false);
    let mut port: u16 = 7979;
    let mut folders: Vec<String> = vec![];
    let mut config: Option<PathBuf> = None;
    while let Some(a) = it.next() {
        match a.as_str() {
            "--desktop" => desktop = true,
            "--headless" => headless = true,
            "--apply" => apply = true,
            "--remove" => remove = true,
            "--file" => file_only = true,
            "--record" => record = true,
            "--if-installed" => if_installed = true,
            "--no-launch" => no_launch = true,
            "--port" => port = it.next().and_then(|v| v.parse().ok()).filter(|p| *p > 0).ok_or("--port needs a port from 1 to 65535")?,
            "--folder" => folders.push(it.next().cloned().ok_or("--folder needs a folder")?),
            "--config" => config = Some(PathBuf::from(it.next().ok_or("--config needs a file")?)),
            other => return Err(format!("unknown setup option `{other}`\n\n{SETUP_USAGE}")),
        }
    }
    let client = Client::from_id(&name).ok_or_else(|| format!("unknown client `{name}`: claude-desktop, claude-code or codex\n\n{SETUP_USAGE}"))?;
    if desktop && headless {
        return Err("use either --desktop or --headless".into());
    }
    if apply && remove {
        return Err("use either --apply or --remove".into());
    }
    if headless && folders.is_empty() {
        return Err("--headless needs --folder DIR: the folder the agent may read and write (its input and output files)".into());
    }
    if !headless && !folders.is_empty() {
        return Err("--folder is for --headless; in the desktop app, start it with --automation-read-root / --automation-write-root".into());
    }
    if headless && port != 7979 {
        return Err("--port is for --desktop".into());
    }
    if headless && no_launch {
        return Err("--no-launch is for --desktop".into());
    }
    if record && !apply {
        return Err("--record is for --apply".into());
    }
    let mut places = Places::from_env();
    places.client_programs = !file_only;
    if let Some(c) = config {
        places.settings_files.push((client, absolute(&c)?));
    }
    if if_installed && !vansoncraft_agents::detect(client, &places).installed {
        outln!("{} is not installed for this user: nothing changed.", client.label());
        return Ok(());
    }
    let entry = if remove { None } else { Some(entry(headless, port, !no_launch, &folders)?) };
    let report = match (&entry, apply) {
        (Some(e), false) => {
            print_instructions(client, e, &places);
            return Ok(());
        }
        (Some(e), true) => vansoncraft_agents::connect(client, e, &places)?,
        (None, _) => vansoncraft_agents::disconnect(client, &places)?,
    };
    print_report(&report);
    if record {
        let file = vansoncraft_agents::record_path(&places).ok_or("can't tell where to remember the entry written")?;
        vansoncraft_agents::remember(&file, &report)?;
    }
    Ok(())
}

/// Uninstalling: take out the entries `setup --record` wrote, while they are as written.
fn remove_recorded(places: &Places) -> Result<(), String> {
    let file = vansoncraft_agents::record_path(places).ok_or("can't tell where the record of written entries is")?;
    let results = vansoncraft_agents::disconnect_owned(&file, places);
    if results.is_empty() {
        outln!("No client entry that VansonCraft wrote is recorded: nothing changed.");
    }
    let mut failed = 0;
    for r in results {
        match r {
            Ok(report) => print_report(&report),
            Err(e) => {
                outln!("error: {e}");
                failed += 1;
            }
        }
    }
    if failed == 0 {
        Ok(())
    } else {
        Err(format!("{failed} recorded entr{} could not be removed (see above)", if failed == 1 { "y" } else { "ies" }))
    }
}

/// What `--apply`, `--remove` or `--remove-recorded` did for one client.
fn print_report(r: &Report) {
    let (label, file) = (r.client.label(), r.settings.display());
    let how = match &r.via {
        Via::Program(p) => format!("through `{} mcp`", p.display()),
        Via::File => format!("{file} edited in place: only this entry changed"),
    };
    match r.done {
        Done::Unchanged => outln!("{label} already runs this VansonCraft as `{NAME}` ({file}): nothing changed."),
        Done::Added | Done::Replaced => {
            let runs = r.entry.as_ref().map(|v| {
                let args: Vec<&str> = v.get("args").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).collect();
                format!("{} {}", v.get("command").and_then(Value::as_str).unwrap_or("?"), args.join(" "))
            });
            outln!("{label} runs VansonCraft as `{NAME}`: {} ({how}).", runs.unwrap_or_default());
        }
        Done::Removed => outln!("Removed `{NAME}` from {label} ({how})."),
        Done::Absent => outln!("{label} has no `{NAME}` server ({file}): nothing changed."),
        Done::LeftChanged => outln!("{label}'s `{NAME}` entry was changed after VansonCraft wrote it: left as it is ({file})."),
        Done::Restored => outln!("Put back the `{NAME}` entry {label} had before VansonCraft replaced it ({file})."),
    }
    if let Some(b) = &r.backup {
        outln!("Backed up {file} to {}", b.display());
    }
    for n in &r.notes {
        outln!("Note: {n}");
    }
    if matches!(r.done, Done::Added | Done::Replaced | Done::Removed | Done::Restored) {
        outln!("Then {} to load it.", r.client.restart_hint());
    }
}

/// `setup CLIENT` without `--apply`: the entry, and how to add it.
fn print_instructions(client: Client, e: &Entry, places: &Places) {
    match client {
        Client::ClaudeDesktop => {
            let path = places.settings_file(client).map_or_else(|| "its settings file".to_string(), |p| p.display().to_string());
            let snippet = serde_json::to_string_pretty(&json!({"mcpServers": {NAME: e.json_for(client)}})).unwrap_or_default();
            outln!("Claude Desktop reads {path}. Add this entry under \"mcpServers\" (keep the others):\n\n{snippet}\n");
            outln!("Or let setup write it (only this entry changes; a backup is kept beside the file): add --apply to this command.");
        }
        Client::ClaudeCode => {
            print_commands(
                e,
                "Claude Code",
                &["claude", "mcp", "add", "--scope", "user", "--transport", "stdio", NAME, "--"],
                &["claude", "mcp", "remove", "--scope", "user", NAME],
            );
            outln!("\nOr let setup do it: add --apply to this command.");
        }
        Client::Codex => {
            print_commands(e, "Codex", &["codex", "mcp", "add", NAME, "--"], &["codex", "mcp", "remove", NAME]);
            outln!(
                "\nOr add this to {} yourself (or add --apply to this command):\n{}",
                places.settings_file(client).map_or_else(|| "~/.codex/config.toml".into(), |p| p.display().to_string()),
                toml_entry(e)
            );
        }
    }
    outln!("Then {} and ask it to call doc_inspect.", client.restart_hint());
}

/// The server entry for this program: `mcp --connect 127.0.0.1:PORT`, or headless confined to
/// `folders` (made when missing, named by absolute path).
fn entry(headless: bool, port: u16, launch: bool, folders: &[String]) -> Result<Entry, String> {
    let command = installed_cli()?;
    let mut args = vec!["mcp".to_string()];
    if headless {
        args.push("--headless".into());
        for f in folders {
            let dir = absolute(Path::new(f))?;
            std::fs::create_dir_all(&dir).map_err(|e| format!("can't make the folder {}: {e}", dir.display()))?;
            let dir = dir.display().to_string();
            args.extend(["--automation-read-root".into(), dir.clone(), "--automation-write-root".into(), dir]);
        }
    } else {
        args.extend(["--connect".into(), format!("127.0.0.1:{port}")]);
        // VC-17: the server starts the app when needed (ADR 0003); not on macOS, where it would
        // open a second window.
        if launch && crate::LAUNCH_SUPPORTED {
            args.push("--launch".into());
        }
    }
    Ok(Entry { command: command.display().to_string(), args })
}

/// `p` as an absolute path (relative to the current folder), without resolving links.
fn absolute(p: &Path) -> Result<PathBuf, String> {
    // Rebuilt from its components: no trailing separator, which would end a quoted Windows
    // argument in `\"` and run it into the next one.
    std::path::absolute(p).map(|a| a.components().collect()).map_err(|e| format!("{}: {e}", p.display()))
}

/// This program's own path, refused when a client entry naming it would soon break: a cargo build
/// folder, the temporary folder, an AppImage's temporary mount.
fn installed_cli() -> Result<PathBuf, String> {
    let exe = std::env::current_exe().map_err(|e| format!("can't tell where this program is: {e}"))?;
    match unstable_place(&exe) {
        Some(why) => Err(format!(
            "this copy runs from {} ({why}); a client set up with it would stop working when that folder goes. Install VansonCraft (the MSI, or the portable ZIP or Linux tar.gz unpacked into a folder you keep) and run setup from there",
            exe.display()
        )),
        None => Ok(exe),
    }
}

/// Why `exe` is in a place that doesn't last, if it is.
fn unstable_place(exe: &Path) -> Option<&'static str> {
    let parts: Vec<String> = exe.components().map(|c| c.as_os_str().to_string_lossy().to_lowercase()).collect();
    let named_build = parts.windows(2).any(|w| matches!(w, [t, kind] if t == "target" && (kind == "debug" || kind == "release")));
    // Any cargo output folder, whatever CARGO_TARGET_DIR names it: a profile folder holds
    // `.fingerprint`, and cargo marks the target folder itself with CACHEDIR.TAG.
    let fingerprinted = exe.parent().is_some_and(|d| d.join(".fingerprint").is_dir());
    let tagged = exe.ancestors().skip(1).take(3).any(|a| a.join("CACHEDIR.TAG").is_file());
    if named_build || fingerprinted || tagged {
        return Some("a cargo build folder");
    }
    let in_appimage = parts.iter().any(|p| p.starts_with(".mount_"))
        || std::env::var_os("APPDIR").filter(|d| !d.is_empty()).is_some_and(|d| exe.starts_with(Path::new(&d)));
    if in_appimage {
        return Some("inside an AppImage, which is mounted in a temporary folder while it runs; use the tar.gz package for agents");
    }
    // Compared as given and resolved: Windows' 8.3 short names, `\\?\` paths, links.
    let temp = std::env::temp_dir();
    let (exe_real, temp_real) = (std::fs::canonicalize(exe).ok(), std::fs::canonicalize(&temp).ok());
    let in_temp = exe.starts_with(&temp) || exe_real.as_ref().zip(temp_real.as_ref()).is_some_and(|(e, t)| e.starts_with(t));
    if in_temp {
        return Some("the temporary folder");
    }
    None
}

/// Quote `arg` for the shell the user types into (PowerShell or cmd on Windows, a POSIX shell
/// elsewhere).
fn quote(arg: &str) -> String {
    // A backslash separates folders on Windows; a POSIX shell would take it as an escape.
    let safe = if cfg!(windows) { "-_./:=@\\" } else { "-_./:=@" };
    let plain = !arg.is_empty() && arg.chars().all(|c| c.is_ascii_alphanumeric() || safe.contains(c));
    if plain {
        arg.to_string()
    } else if cfg!(windows) {
        format!("\"{arg}\"")
    } else {
        format!("'{}'", arg.replace('\'', "'\\''"))
    }
}

fn print_commands(e: &Entry, client: &str, add: &[&str], remove: &[&str]) {
    let line = |words: Vec<String>| words.iter().map(|w| quote(w)).collect::<Vec<_>>().join(" ");
    let mut words: Vec<String> = add.iter().map(|s| s.to_string()).collect();
    words.push(e.command.clone());
    words.extend(e.args.iter().cloned());
    outln!("Add VansonCraft to {client} (one command; it replaces nothing else):\n\n  {}\n", line(words));
    outln!("If an entry named `{NAME}` is there already, remove it first:\n\n  {}", line(remove.iter().map(|s| s.to_string()).collect()));
}

/// The Codex `config.toml` table for `e` (literal strings: no escaping of Windows paths).
fn toml_entry(e: &Entry) -> String {
    let lit = |s: &str| if s.contains('\'') || s.chars().any(char::is_control) { toml_basic(s) } else { format!("'{s}'") };
    let args: Vec<String> = e.args.iter().map(|a| lit(a)).collect();
    format!("[mcp_servers.{NAME}]\ncommand = {}\nargs = [{}]\n", lit(&e.command), args.join(", "))
}

/// `s` as a TOML basic string: double quotes, with `"`, `\` and control characters escaped as TOML
/// defines them.
fn toml_basic(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if c.is_control() => out.push_str(&format!("\\u{:04X}", u32::from(c))),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

// ---- doctor ------------------------------------------------------------------------------------

/// The `vansoncraft` entries of every client this machine has settings for, as
/// `(client, settings file, where in it, entry)`.
fn client_entries(places: &Places) -> Vec<(String, PathBuf, String, Result<Entry, String>)> {
    let mut found = vec![];
    let entry_of = |v: &Value| -> Result<Entry, String> {
        let command = v.get("command").and_then(Value::as_str).ok_or("it has no command")?.to_string();
        let args =
            v.get("args").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).map(String::from).collect()).unwrap_or_default();
        Ok(Entry { command, args })
    };
    for client in Client::ALL {
        let Some(path) = places.settings_file(client) else { continue };
        let place = match client {
            Client::Codex => format!("[mcp_servers.{NAME}]"),
            _ => format!("mcpServers.{NAME}"),
        };
        let label = if client == Client::ClaudeCode { "Claude Code (user)" } else { client.label() };
        match vansoncraft_agents::read_entry(client, &path) {
            Ok(Some(e)) => found.push((label.to_string(), path.clone(), place, entry_of(&e))),
            Ok(None) => {}
            Err(e) => found.push((client.label().to_string(), path.clone(), String::new(), Err(e))),
        }
        // Claude Code also keeps servers for one project (`claude mcp add --scope local`).
        if client == Client::ClaudeCode {
            let projects = vansoncraft_agents::read_settings(&path)
                .ok()
                .flatten()
                .and_then(|t| jsonedit::parse(&t).ok())
                .and_then(|v| v.get("projects").cloned());
            for (project, p) in projects.as_ref().and_then(Value::as_object).into_iter().flatten() {
                if let Some(e) = p.get("mcpServers").and_then(|s| s.get(NAME)) {
                    found.push(("Claude Code (local)".into(), path.clone(), format!("projects[{project}].mcpServers.{NAME}"), entry_of(e)));
                }
            }
        }
    }
    found
}

/// What an entry with MCP arguments `args` does, for `doctor` (VC-17): headless, or the desktop app
/// started when needed (`--launch`) or needed open (`--no-launch`, the 0.25.0 entries).
fn entry_mode(args: &[String]) -> String {
    let has = |a: &str| args.iter().any(|x| x == a);
    if has("--headless") || args.iter().any(|a| a.starts_with("--automation-")) {
        return "headless".into();
    }
    if has("--launch") {
        let folder = args.iter().position(|a| a == "--folder").and_then(|i| args.get(i + 1)).cloned();
        let folder =
            folder.or_else(|| crate::default_launch_folder().map(|f| f.display().to_string())).unwrap_or_else(|| "Documents/VansonCraft".into());
        return format!("desktop, starts VansonCraft when needed, files in {folder}");
    }
    if !crate::LAUNCH_SUPPORTED {
        // macOS: setup writes no --launch there (it would open a second window).
        return "desktop, needs VansonCraft open with --control".into();
    }
    "desktop, needs VansonCraft open with --control (no --launch; run setup again to add it)".into()
}

/// The program a client entry's `command` starts: the path itself, or for a bare name the first
/// match on `PATH` (with `.exe` on Windows), as the client looks it up.
fn resolve(command: &str) -> Option<PathBuf> {
    let p = Path::new(command);
    if p.components().count() > 1 || p.is_absolute() {
        return p.is_file().then(|| p.to_path_buf());
    }
    let names: Vec<String> =
        if cfg!(windows) && p.extension().is_none() { vec![format!("{command}.exe"), command.to_string()] } else { vec![command.to_string()] };
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path).flat_map(|dir| names.iter().map(move |n| dir.join(n))).find(|c| c.is_file())
}

/// One line of the report.
struct Check {
    level: &'static str,
    what: String,
}

pub fn doctor(args: &[String]) -> Result<(), String> {
    let mut addr = DEFAULT_ADDR.to_string();
    let mut as_json = false;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--connect" => addr = it.next().cloned().ok_or("--connect needs an address")?,
            "--json" => as_json = true,
            "-h" | "--help" => {
                outln!(
                    "vansoncraft-cli doctor [--connect ADDR] [--json]\n  Check this copy of VansonCraft for use by an AI agent: the program, the desktop app beside it, the headless engine, the app on ADDR (default {DEFAULT_ADDR}) and the MCP entries of Claude Desktop, Claude Code and Codex."
                );
                return Ok(());
            }
            other => return Err(format!("unknown doctor option `{other}`")),
        }
    }
    let version = env!("CARGO_PKG_VERSION");
    let mut checks: Vec<Check> = vec![];
    let mut add = |level: &'static str, what: String| checks.push(Check { level, what });
    add("ok", format!("vansoncraft-cli {version}, {} {}", std::env::consts::OS, std::env::consts::ARCH));
    let exe = std::env::current_exe().ok();
    match &exe {
        Some(p) => match unstable_place(p) {
            Some(why) => add("warn", format!("runs from {} ({why}): set clients up from an installed copy", p.display())),
            None => add("ok", format!("installed at {}", p.display())),
        },
        None => add("warn", "can't tell where this program is".into()),
    }
    let app = exe.as_ref().and_then(|p| p.parent()).map(|d| d.join(if cfg!(windows) { "vansoncraft.exe" } else { "vansoncraft" }));
    match app.filter(|a| a.is_file()) {
        Some(a) => add("ok", format!("the desktop app is beside it: {}", a.display())),
        None => add("info", "no desktop app beside this program (headless use only)".into()),
    }

    let t = Instant::now();
    let mut h = Headless::with_document();
    let drew = h
        .call("engine.execute", json!({"command": "shape.rectangle", "params": {"x": 10, "y": 10, "width": 80, "height": 40}}))
        .and_then(|_| h.call("ui.render", json!({"scale": 0.25})));
    match drew {
        Ok(r) if r.get("pngBase64").and_then(Value::as_str).is_some_and(|s| !s.is_empty()) => {
            add("ok", format!("the headless engine drew and previewed a page in {} ms", t.elapsed().as_millis()))
        }
        Ok(_) => add("fail", "the headless engine drew, but its preview came back empty".into()),
        Err(e) => add("fail", format!("the headless engine failed: {e}")),
    }

    match Remote::connect_verified(&addr) {
        Ok(r) => {
            let me = r.identity().cloned().unwrap_or(Value::Null);
            let app_version = me.get("version").and_then(Value::as_str).unwrap_or("?");
            add("ok", format!("VansonCraft {app_version} (process {}) answers on {addr}: desktop mode works", me.get("pid").unwrap_or(&Value::Null)));
            if app_version != version {
                add("warn", format!("the app is version {app_version} and this program {version}: use the same version for both"));
            }
        }
        Err(e) if e.contains("not VansonCraft") => add("fail", e),
        Err(e) if e.contains("did not say what it is") || e.contains("refused the connection") => add("warn", e),
        Err(e) => add(
            "info",
            format!("nothing answers on {addr} ({e}): for desktop mode start `vansoncraft --control {}`", addr.rsplit(':').next().unwrap_or("7979")),
        ),
    }

    let places = Places::from_env();
    let entries = client_entries(&places);
    let has_entry = entries.iter().any(|(c, _, _, e)| c == "Claude Desktop" && e.is_ok());
    if entries.is_empty() {
        add("info", "no client has a `vansoncraft` MCP server yet: run `vansoncraft-cli setup claude-desktop|claude-code|codex`".into());
    }
    for (client, file, place, e) in entries {
        match e {
            Err(why) => add("warn", format!("{client}: {} {place}: {why}", file.display())),
            Ok(e) if resolve(&e.command).is_none() => {
                add("fail", format!("{client}: {} {place} runs {}, which does not exist: run setup again", file.display(), e.command))
            }
            Ok(e) => {
                let program = resolve(&e.command).unwrap_or_else(|| PathBuf::from(&e.command));
                let real = |p: &Path| std::fs::canonicalize(p).ok();
                let same = exe.as_ref().is_some_and(|me| program == *me || real(&program).is_some_and(|p| Some(p) == real(me)));
                let mode = entry_mode(&e.args);
                add(
                    if same { "ok" } else { "info" },
                    format!(
                        "{client}: {} {place} runs {}{} ({mode}): {}",
                        file.display(),
                        e.command,
                        if same { " (this program)" } else { "" },
                        e.args.join(" ")
                    ),
                );
            }
        }
    }

    // Claude Desktop's extensions, only read (VC-05): one that runs VansonCraft too is a second
    // server beside the settings file's entry.
    for x in places.claude_desktop_folder().map(|d| extensions::list(&d)).unwrap_or_default() {
        let version = x.version.as_deref().map(|v| format!(" {v}")).unwrap_or_default();
        match (&x.problem, x.runs_vansoncraft) {
            (Some(why), _) => add("warn", format!("Claude Desktop extension {} ({}): {why}", x.name, x.folder.display())),
            (None, true) if has_entry => add(
                "warn",
                format!(
                    "Claude Desktop extension {}{version} also runs VansonCraft ({}): with the `{NAME}` entry as well, Claude Desktop starts two servers; keep one",
                    x.name,
                    x.command.as_deref().unwrap_or("?")
                ),
            ),
            (None, true) => {
                add("ok", format!("Claude Desktop extension {}{version} runs VansonCraft ({})", x.name, x.command.as_deref().unwrap_or("?")))
            }
            (None, false) => add("info", format!("Claude Desktop extension {}{version}", x.name)),
        }
    }

    let failed = checks.iter().any(|c| c.level == "fail");
    if as_json {
        let list: Vec<Value> = checks.iter().map(|c| json!({"level": c.level, "check": c.what})).collect();
        outln!("{}", serde_json::to_string_pretty(&json!({"ok": !failed, "checks": list})).unwrap_or_default());
    } else {
        for c in &checks {
            outln!("{:<5}{}", c.level, c.what);
        }
    }
    if failed { Err("some checks failed (see above)".into()) } else { Ok(()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_build_folder_or_a_temporary_folder_is_no_place_to_set_up_from() {
        assert!(unstable_place(Path::new("/home/a/vansoncraft/target/release/vansoncraft-cli")).is_some());
        assert!(unstable_place(Path::new("C:/src/vansoncraft/target/debug/vansoncraft-cli.exe")).is_some());
        assert!(unstable_place(&std::env::temp_dir().join("x").join("vansoncraft-cli")).is_some());
        assert!(unstable_place(Path::new("/tmp/.mount_vansonXYZ/usr/bin/vansoncraft-cli")).is_some());
        if std::env::var_os("APPIMAGE").is_none() {
            assert!(unstable_place(Path::new("/opt/vansoncraft/bin/vansoncraft-cli")).is_none());
        }
    }

    #[test]
    fn printed_commands_and_codex_tables_quote_what_needs_it() {
        let spaced = Entry {
            command: "C:\\Users\\Thu Ha\\AppData\\Local\\Programs\\VansonCraft\\vansoncraft-cli.exe".into(),
            args: vec!["mcp".into(), "--connect".into(), "127.0.0.1:7979".into()],
        };
        let toml = toml_entry(&spaced);
        let parsed: toml::Table = toml.parse().unwrap();
        assert_eq!(parsed["mcp_servers"][NAME]["command"].as_str(), Some(spaced.command.as_str()), "{toml}");
        assert_eq!(parsed["mcp_servers"][NAME]["args"][2].as_str(), Some("127.0.0.1:7979"));
        if cfg!(windows) {
            assert_eq!(quote(&spaced.command), format!("\"{}\"", spaced.command));
        } else {
            assert_eq!(quote("/home/Thu Ha/bin/vansoncraft-cli"), "'/home/Thu Ha/bin/vansoncraft-cli'");
            assert_eq!(quote("it's"), "'it'\\''s'");
        }
        assert_eq!(quote("127.0.0.1:7979"), "127.0.0.1:7979");
        if !cfg!(windows) {
            assert_eq!(quote("a\\b"), "'a\\b'", "a POSIX shell would eat the backslash");
        }
        // A path with an apostrophe, a quote and a control character still makes valid TOML.
        let odd = Entry { command: "/home/Thư's \"bin\"/x\u{1}/vansoncraft-cli".into(), args: vec!["mcp".into()] };
        let parsed: toml::Table = toml_entry(&odd).parse().unwrap();
        assert_eq!(parsed["mcp_servers"][NAME]["command"].as_str(), Some(odd.command.as_str()));
    }

    #[test]
    fn a_cargo_output_folder_is_found_whatever_it_is_called() {
        let dir = tempfile::tempdir().unwrap();
        let profile = dir.path().join("agent-builds").join("release");
        std::fs::create_dir_all(profile.join(".fingerprint")).unwrap();
        assert_eq!(unstable_place(&profile.join("vansoncraft-cli")), Some("a cargo build folder"));
        let tagged = dir.path().join("out");
        std::fs::create_dir_all(tagged.join("x86_64-pc-windows-msvc").join("release")).unwrap();
        std::fs::write(tagged.join("CACHEDIR.TAG"), "Signature: 8a477f597d28d172789f06886806bc55").unwrap();
        assert_eq!(unstable_place(&tagged.join("x86_64-pc-windows-msvc").join("release").join("vansoncraft-cli.exe")), Some("a cargo build folder"));
    }

    #[test]
    fn doctor_names_each_entry_s_mode() {
        let v = |a: &[&str]| a.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        let launching = entry_mode(&v(&["mcp", "--connect", "127.0.0.1:7979", "--launch", "--folder", "D:/Art"]));
        assert_eq!(launching, "desktop, starts VansonCraft when needed, files in D:/Art");
        assert!(
            entry_mode(&v(&["mcp", "--connect", "127.0.0.1:7979", "--launch"])).starts_with("desktop, starts VansonCraft when needed, files in ")
        );
        assert!(entry_mode(&v(&["mcp", "--connect", "127.0.0.1:7979"])).contains("needs VansonCraft open with --control"));
        assert_eq!(entry_mode(&v(&["mcp", "--headless", "--automation-read-root", "/x", "--automation-write-root", "/x"])), "headless");
    }

    #[test]
    fn bare_names_are_looked_up_on_path() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("claude_desktop_config.json");
        std::fs::write(&file, "1").unwrap();
        assert!(resolve("no-such-program-anywhere-vansoncraft").is_none());
        assert!(resolve(&dir.path().join("missing").display().to_string()).is_none(), "a path that isn't a file");
        assert_eq!(resolve(&file.display().to_string()), Some(file.clone()));
    }
}
