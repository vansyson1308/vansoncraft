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
   that the agent picks: a UUID, new for each call. The descriptions of the tools that change something
   say to pass it. `call_tool` takes it out of the arguments before the tool reads them.
2. **Each control call the tool makes carries a key derived from it.** The key is
   `idempotencyKey = "<request_id>#<n>"`, where `n` counts that tool call's control calls from 0.
   A retried tool call with the same id and arguments makes the same calls with the same keys.
   The name `requestId` is already taken: it is the JSON-RPC id in `notifications/cancelled` and
   the busy error.
3. **The app keeps what ran** (`vansoncraft_engine::replies`):
   - **What it keeps.** It keeps, per request id, the keys of its requests that ran, each with
     its reply and a fingerprint of its call (method and params).
   - **A key it has seen.** A request whose key it holds, for the same call, is not run: the
     stored reply comes back with `replayed: true`.
   - **A reused id.** The same key on another call is refused, with nothing run. This is a
     reused `request_id`, such as a counter that started again elsewhere.
   - **A request that failed** changed nothing.
     - **The last request of its call:** if no request of the call came after it, its retry runs,
       as its error usually asks (a script was running, another document was active).
     - **A failure the call went on past:** its failure is replayed, so the retry takes the path
       the first attempt took. An atomic batch that stopped at a refused step and rolled back is
       told so again, instead of running that step alone, outside its group.
   - **A reused id refuses the whole call.** After a key used for another call, the server sends
     nothing more for that tool call: it isn't the retry it was taken for.
   - **A request its caller gave up** before it started never ran and isn't kept either.
   - **Order.** The app runs requests one at a time, in order, so a duplicate is always handled
     after the original has finished.
   - **Replies that come later.** A pointer gesture whose reply comes later is kept as having
     run. Its retry is refused ("ran; its reply was lost: call doc_inspect"), never run twice.
   - **Screenshots** aren't kept: one may still be refused after it is handled, and taking it
     again is harmless.
   - **Limits.** The keys of one request id (at most 1024) are kept and forgotten together, so a
     retry never finds part of its call forgotten and the rest replayed:
     - the last 256 request ids;
     - 64 MiB of replies in all, and replies of at most 1 MiB each. A larger one is kept as
       having run, so the retry of an export without a path, whose data is larger, is refused
       rather than run again; export to a path to retry it freely;
     - each request id is kept for 10 minutes after its last request.
4. **The headless backend keeps the same ring** in its process.
5. **`doc_inspect` reports `lastRequestId` and `recentRequests`** (`app.requests`):
   `[{requestId, calls, agoMs}]`, the latest first. After a lost reply, an agent calls
   `doc_inspect`, sees whether its id is there, and sends the same id again to get the reply.
6. **Only the tools that change something use it.** Every tool accepts `request_id`; the
   read-only ones (`doc_inspect`, `render_preview`…) send no key, since a read has nothing to run
   twice and would list itself.
7. **Older apps don't get keys.** `app.identity` names what an app takes in `features`
   (`idempotencyKey`, `openReload`). The server sends keys only to an app that names
   `idempotencyKey`; the headless session, this build's own engine, takes them all.
8. **The tool's reply says so.** A tool whose requests were answered from the first time gets
   `replayed: true` in its JSON reply. That holds even when the tool builds its reply from
   several requests (`draw_shape`). A reply that isn't a JSON object gets a line saying so.

## Tests

- `crates/engine/src/replies.rs`, covering:
  - the time limit;
  - failed requests that run again;
  - a reused key refused;
  - replies that came later or are too large;
  - a 300-step call kept and forgotten whole;
  - the byte bound.
- `crates/ui-egui/src/control/tests.rs` › `a_request_sent_again_with_its_key_runs_once`: an undo
  sent twice with one key undoes once, and `app.requests` and `features` are checked too.
- `crates/mcp/src/tests/reliability.rs`:
  - `a_tool_call_sent_again_with_its_request_id_runs_once`: `draw_shape` and `undo`, headless;
  - `a_retry_from_a_new_server_process_sends_the_same_keys`: two server processes send the same
    keys, a read sends none, and an older app gets none;
  - `a_failed_call_runs_again_and_a_reused_id_is_refused`.

## Consequences

- An agent that passes `request_id` can retry any call after a broken link without running it
  twice, even from a new server process, as long as the app keeps running.
- The ring lives in the app's memory. A restarted app has forgotten it, and the existing restart
  check (`instance`, the `stale` flag) already makes the agent call `doc_inspect` first.
- `docs/mcp.md` gives the recovery steps (lost reply → `doc_inspect` → the same call with the
  same id), and the agent guide (0.26.0's batch D) repeats them.
