//! Running a client's own command line (`claude mcp add …`) with a time limit.

use std::io::Read as _;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

/// How long a client's command may take (Claude Code starts Node, which can be slow the first time).
const TIME_LIMIT: Duration = Duration::from_secs(30);
/// How long its output is waited for once it has ended: a program it started may still hold the
/// pipes open, and its output isn't worth waiting for any longer.
const OUTPUT_WAIT: Duration = Duration::from_secs(2);
/// The most output kept from it.
const MAX_OUTPUT: u64 = 1 << 20;

/// Run `program` with `args`, no input and no console window, and return what it printed
/// (standard output, then standard error). An error when it can't start, fails, or takes longer
/// than [`TIME_LIMIT`] (it is then stopped, with the programs it started on Windows).
pub fn run(program: &Path, args: &[&str]) -> Result<String, String> {
    let shown = format!("{} {}", program.display(), args.join(" "));
    let mut command = Command::new(program);
    command.args(args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt as _;
        // CREATE_NO_WINDOW: the installer and the app run it without a console flashing up.
        command.creation_flags(0x0800_0000);
    }
    let mut child = command.spawn().map_err(|e| format!("can't run `{shown}`: {e}"))?;
    // Both pipes are read on threads, so a chatty program can't fill one and stall.
    let read = |pipe: Option<Box<dyn std::io::Read + Send>>| {
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let mut out = Vec::new();
            if let Some(p) = pipe {
                // A program that closes its output early only gives less text.
                let _ = p.take(MAX_OUTPUT).read_to_end(&mut out);
            }
            // The receiver may have stopped waiting: then the text isn't wanted.
            let _ = tx.send(String::from_utf8_lossy(&out).into_owned());
        });
        rx
    };
    let out = read(child.stdout.take().map(|p| Box::new(p) as Box<dyn std::io::Read + Send>));
    let err = read(child.stderr.take().map(|p| Box::new(p) as Box<dyn std::io::Read + Send>));
    let started = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if started.elapsed() > TIME_LIMIT => {
                stop(&mut child);
                return Err(format!("`{shown}` took longer than {} s and was stopped", TIME_LIMIT.as_secs()));
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(20)),
            Err(e) => {
                stop(&mut child);
                return Err(format!("`{shown}`: {e}"));
            }
        }
    };
    let text = format!("{}{}", out.recv_timeout(OUTPUT_WAIT).unwrap_or_default(), err.recv_timeout(OUTPUT_WAIT).unwrap_or_default());
    if !status.success() {
        let said = text.trim();
        return Err(format!("`{shown}` failed ({status}){}", if said.is_empty() { String::new() } else { format!(": {said}") }));
    }
    Ok(text)
}

/// Stop `child` and what it started (a `.cmd` client runs Node under `cmd.exe` on Windows), and
/// reap it. It may already have ended: failures here change nothing.
fn stop(child: &mut Child) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt as _;
        let _ = Command::new("taskkill")
            .args(["/T", "/F", "/PID", &child.id().to_string()])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(0x0800_0000)
            .status();
    }
    let _ = child.kill();
    let _ = child.wait();
}
