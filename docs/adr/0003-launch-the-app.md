# ADR 0003: The MCP server starts the desktop app when an agent needs it

- **Status:** accepted (2026-11-28), for 0.26.0
- **Defects:** VC-17 and VC-03 in `PLAN.md`

## Context

`setup` registers `vansoncraft-cli mcp --connect 127.0.0.1:7979`. In the 0.25.0 trial:

- With the app closed, the server didn't start at all: an explicit `--connect` fails rather than
  fall back to a session nobody sees. The client then showed the server as failed, with no hint.
- Opening VansonCraft from the Start menu doesn't help: the shortcut starts it without
  `--control`, so nothing listens on the port.
- On Windows, a connect to a closed loopback port is retried for about two seconds, so the
  server's 800 ms timeout ended in `TimedOut`, and the message didn't say the app wasn't running
  (VC-03).

The maintainer's conditions for starting the app from the server:

1. Never a second window.
2. The agent's files only in the user's `Documents\VansonCraft`, never more.
3. `--no-launch` keeps today's behaviour, and `doctor` shows which mode an entry uses.
4. A bounded wait of about 20 s, then an error that says what to do.

## Decision

`vansoncraft-cli mcp --connect ADDR --launch [--folder DIR]`:

- **The server starts whether or not the app runs.** `initialize` and `tools/list` need no app.
  The first tool call connects, through the new `Backend::prepare`, so the call is shaped for
  the app it reaches (its `features`).
- **When nothing answers, it starts the desktop app beside the CLI:** `vansoncraft
  --agent-launch --control PORT --automation-read-root DIR --automation-write-root DIR`. DIR is
  `--folder`, by default `Documents/VansonCraft` in the home folder, made when missing.
- **Never a second window.** `--agent-launch` first asks a VansonCraft already running through
  the single-instance channel: the message carries `control: {port, read, write}`. That window
  asks the person "Let an AI agent control VansonCraft?" (Vietnamese UI: "Cho phép AI điều khiển
  VansonCraft?"), naming the port and the folders.
  - Allow takes input only once the question has been on screen for half a second in the focused
    window, as a plug-in install's approval does, and never from automation.
  - Allowed, the window opens the control port confined to those folders, as `--control` with
    the roots does at start.
  - The launch exits either way.
  - With no VansonCraft running, the launch becomes the window, and the one later launches hand
    their files to.
- **Never more than the folder.** `app.identity` now reports `automationRoots` (`{read, write}`,
  `null` when unconfined; `features` names `automationRoots`). The server refuses an app on the
  port that:
  - is unconfined;
  - has no read or no write root;
  - has a root outside DIR;
  - is too old to say.

  The error says how to restart the app.
- **A bounded wait.** The server waits 20 s for the started app to answer, polling every 200 ms.
  It then fails the call. The error says to answer the window's question if VansonCraft was open,
  and gives the command line otherwise.
- **The app closed later:** a call that finds the connection gone before sending anything starts
  it again, once.
- **`--no-launch`** is the default without `--launch`: the server needs the app running, as before.
- **Typed connect errors (VC-03).** `Remote::connect_checked` returns a `ConnectError` with a kind:
  - `NothingListens`: on loopback, refused or timed out;
  - `NotVansonCraft`;
  - `Unreachable`.

  A loopback connect gives up after 500 ms. Its message says VansonCraft isn't running with
  `--control PORT` and names `--launch`. `connect_verified` keeps its signature.

## Consequences

- An agent set up with `--launch` works whether or not VansonCraft is open, in the user's own
  window, and only in its folder.
- The single-instance channel, a person's question and the folder check mean that no agent gets
  a window, or a folder, the person didn't give it.
- macOS doesn't use the single-instance channel (Finder hands files to the running app), so there
  a launch for an agent while VansonCraft runs opens a second window. Windows and Linux don't.

## Tests

- `crates/mcp/src/tests/launch.rs`:
  - nothing listening is told apart in under a second;
  - the server answers `initialize` and `tools/list` without the app, and its first tool call
    starts it, once;
  - an app that is unconfined, wider, or too old to say is refused, and nothing is started;
  - a started app that never answers is given up on after the wait, with the hint.
- `apps/vansoncraft/src/single_instance.rs`: a launch for an agent asks the running app; asks it
  can't act on (no port, a file, a relative folder, too many folders, a port out of range) are
  refused; with no app running the ask fails, so the launch opens the window.
- `crates/ui-egui/src/tests/agent_control.rs`:
  - Allow only after the delay, never from automation;
  - Don't Allow answers no;
  - the question waits for a dialog already open.
