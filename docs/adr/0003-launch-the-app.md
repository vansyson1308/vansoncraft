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
    the roots does at start. The folders are shown resolved (links and `..` followed), as they are
    confined to. When Allow is pressed they are resolved again and must still be the ones shown;
    otherwise the port stays closed and the status bar says why.
  - A window that already listens on a control port refuses the question (a window has one). A
    second question allowed after a first one is ignored, and the status bar says so.
  - The launch exits either way. A running VansonCraft that was reached but didn't take the
    question also ends the launch, with an error: never a second window. The server sees how the
    launch ended: a failed one is said at once ("didn't take the question … may already listen on
    another control port"), and one that handed the question over makes the timeout say the
    question waits for an answer.
  - With no VansonCraft running, the launch becomes the window, and the one later launches hand
    their files to.
  - The app is started apart from the server (its own process group; on Windows detached and, where
    the job allows it, out of the AI app's job), so quitting the AI app doesn't close the person's
    window and its unsaved work.
- **Never more than the folder.** `app.identity` now reports `automationRoots` (`{read, write}`,
  `null` when unconfined; `features` names `automationRoots`). The server refuses an app on the
  port that:
  - is unconfined;
  - has no read or no write root;
  - has a root outside DIR;
  - is too old to say.

  The check is kept on the connection and asked again of every app a reconnect reaches, so an app
  closed and opened again by hand without the folder is refused too. The error says how to restart
  the app.
- **A bounded wait.** The server waits 20 s for the started app to answer, polling every 200 ms.
  It then fails the call. The error says to answer the window's question if VansonCraft was open,
  and gives the command line otherwise. For the next 60 s, calls only look for the app and fail at
  once with the same error (saying when it will be started again), rather than ask a person who
  hasn't answered yet once more per call.
- **The app closed later:** a call that finds nothing listening any more (so nothing was sent)
  starts it again, once. The new launch has other documents and ids than the client holds, so it
  counts as a restart: only reads go through until the client called `doc_inspect`.
- **On this computer only.** `--launch` refuses a `--connect` address that isn't `127.0.0.1` (IPv6's
  `::1` alone included): the app it starts listens there only.
- **Not on macOS.** macOS doesn't use the single-instance channel (Finder hands files to the
  running app), so a launch there would open a second window while VansonCraft is open, and the
  packaged app isn't beside the CLI. `mcp --launch` is refused there with what to do instead, and
  `setup` writes the 0.25.0 entry (`--connect` only).
- **`--no-launch`** is the default without `--launch`: with `--connect`, the server needs the app
  running, as before; without it, the server falls back to a headless session when no app answers
  on the default address, as in 0.25.0.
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
- macOS gets no `--launch` yet: its agents need VansonCraft open with `--control`, as in 0.25.0.
- A window the server started for an agent, when none was open, is the person's own window: later
  launches hand their files to it, and it stays open when the AI app quits. Its control port stays
  open, confined to the agent's folder, until it is closed.

## Tests

- `crates/mcp/src/tests/launch.rs`:
  - nothing listening is told apart in under a second;
  - the server answers `initialize` and `tools/list` without the app, and its first tool call
    starts it, once;
  - an app that is unconfined, wider, without a read or a write folder, or too old to say is
    refused, and nothing is started;
  - a started app that never answers is given up on after the wait, with the hint; the next call
    in the pause fails at once without starting it again, and an app that answers by then is used;
  - what the agent is told follows how the launch ended: the question waits for an answer, or an
    open window didn't take it (said at once);
  - an app confined to less than the folder is used;
  - an app reached on a reconnect, opened by hand without the folder, is refused for every call;
  - an app started again after it was closed counts as restarted: only reads until `doc_inspect`.
- `apps/vansoncraft/src/single_instance.rs`: a launch for an agent asks the running app, which
  queues the question before it answers; folders are shown resolved; asks it can't act on (no
  port, a file, a relative folder, too many folders, a port out of range) are refused, as is an
  ask to a window that already listens on a control port; a running app that refuses ends the
  launch (`Refused`); with no app running the ask fails (`NoApp`), so the
  launch opens the window.
- `apps/vansoncraft-cli/tests/it/cli.rs`: `--launch` with an address elsewhere, or `[::1]`, is
  refused before the folder is made; on macOS `--launch` is refused.
- `crates/ui-egui/src/tests/agent_control.rs`:
  - Allow only after the delay, never from automation;
  - Don't Allow answers no;
  - the question waits for a dialog already open.
