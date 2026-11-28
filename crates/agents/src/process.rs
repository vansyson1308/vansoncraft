//! Running a client's own command line (`claude mcp add …`) with a time limit.

use std::io::Read as _;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// How long a client's command may take (Claude Code starts Node, which can be slow the first time).
const TIME_LIMIT: Duration = Duration::from_secs(30);
/// The most output kept from it.
const MAX_OUTPUT: u64 = 1 << 20;

/// Run `program` with `args`, no input, and return what it printed (standard output, then
/// standard error). An error when it can't start, fails, or takes longer than [`TIME_LIMIT`]
/// (it is then stopped).
pub fn run(program: &Path, args: &[&str]) -> Result<String, String> {
    let shown = format!("{} {}", program.display(), args.join(" "));
    let mut child = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("can't run `{shown}`: {e}"))?;
    // Read both pipes on threads, so a chatty program can't fill one and stall.
    let read = |pipe: Option<Box<dyn std::io::Read + Send>>| {
        std::thread::spawn(move || {
            let mut out = Vec::new();
            if let Some(p) = pipe {
                // A program that closes its output early only gives less text.
                let _ = p.take(MAX_OUTPUT).read_to_end(&mut out);
            }
            String::from_utf8_lossy(&out).into_owned()
        })
    };
    let out = read(child.stdout.take().map(|p| Box::new(p) as Box<dyn std::io::Read + Send>));
    let err = read(child.stderr.take().map(|p| Box::new(p) as Box<dyn std::io::Read + Send>));
    let started = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if started.elapsed() > TIME_LIMIT => {
                // Stopped because it took too long; it may already have ended.
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!("`{shown}` took longer than {} s and was stopped", TIME_LIMIT.as_secs()));
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(20)),
            Err(e) => return Err(format!("`{shown}`: {e}")),
        }
    };
    let text = format!("{}{}", out.join().unwrap_or_default(), err.join().unwrap_or_default());
    if !status.success() {
        let said = text.trim();
        return Err(format!("`{shown}` failed ({status}){}", if said.is_empty() { String::new() } else { format!(": {said}") }));
    }
    Ok(text)
}
