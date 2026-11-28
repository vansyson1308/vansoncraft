# ADR 0002: Request ids that make a retried tool call run once

- **Status:** accepted (2026-11-28), for 0.26.0
- **Defect:** VC-15 in `PLAN.md`

## Context

During the 0.25.0 trial, an agent's `undo` call failed with "Device … disconnected before
responding". The agent could not tell whether the undo had run; it hadn't. That message is not
VansonCraft's. The client prints it when the link to the MCP server breaks.

When the client reconnects, it usually starts a new `vansoncraft-cli mcp` process. That process
knows nothing about the calls of the one before. Nothing let the agent retry safely:
- `Remote` never replays a request (`crates/mcp/src/backend.rs`);
- the app answers each request once;
- a retry runs the command again (an undo twice, a shape drawn twice).

## Decision

1. **Every tool takes an optional `request_id`**, a string of 1 to 128 characters without `#`
   that the agent picks (a counter, a UUID). The descriptions of the tools that change something
   say to pass it. `call_tool` takes it out of the arguments before the tool reads them.
2. **Each control call the tool makes carries a key derived from it.** The key is
   `idempotencyKey = "<request_id>#<n>"`, where `n` counts that tool call's control calls from 0.
   A retried tool call with the same id and arguments makes the same calls with the same keys.
   The name `requestId` is already taken: it is the JSON-RPC id in `notifications/cancelled` and
   the busy error.
3. **The app keeps the replies.** It holds a ring of the last 256 keys, for at most 10 minutes,
   with each one's reply, the document uid, the revision and the time.
   - A request whose key is in the ring is not run: the stored reply comes back with
     `replayed: true`.
   - The app runs requests one at a time, in order, so a duplicate is always handled after the
     original has finished.
   - A request its caller gave up before it started never ran and isn't stored, so its retry runs.
   - A request whose reply comes later (a pointer gesture, a screenshot) is stored as having run.
     Its retry is refused with "ran; its reply was lost: call doc_inspect", never run twice.
4. **The headless backend keeps the same ring** in its process.
5. **`doc_inspect` reports `lastRequestId` and `recentRequests`** (`app.requests`):
   `[{requestId, calls, ok, agoMs}]`, newest first. After a lost reply, an agent calls
   `doc_inspect`, sees whether its id is there, and sends the same id again to get the reply.
6. **Only the tools that change something use it.** Every tool accepts `request_id`; the
   read-only ones (`doc_inspect`, `render_preview`…) send no key, since a read has nothing to run
   twice and would list itself.
7. **Older apps don't get keys.** `app.identity` names what an app takes in `features`
   (`idempotencyKey`, `openReload`). The server sends keys only to an app that names
   `idempotencyKey`; the headless session, this build's own engine, takes them all.
8. **The tool's reply says so.** A tool whose requests were answered from the first time gets
   `replayed: true` in its reply. That holds even when the tool builds its reply from several
   requests (`draw_shape`).

## Tests

- `crates/engine/src/replies.rs`: the ring, its time limit, errors, replies that came later or are
  too large, and grouping by request id.
- `crates/ui-egui/src/control/tests.rs` › `a_request_sent_again_with_its_key_runs_once`: an undo
  sent twice with one key undoes once, and `app.requests` and `features` are checked too.
- `crates/mcp/src/tests/reliability.rs`:
  - `a_tool_call_sent_again_with_its_request_id_runs_once`: `draw_shape` and `undo`, headless;
  - `a_retry_from_a_new_server_process_sends_the_same_keys`: two server processes send the same
    keys, a read sends none, and an older app gets none.

## Consequences

- An agent that passes `request_id` can retry any call after a broken link without running it
  twice, even from a new server process, as long as the app keeps running.
- The ring lives in the app's memory. A restarted app has forgotten it, and the existing restart
  check (`instance`, the `stale` flag) already makes the agent call `doc_inspect` first.
- The agent guide gives the recovery steps.
