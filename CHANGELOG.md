# Changelog

What changed in each VansonCraft release, newest first. Releases and their files are on the
[release page](https://github.com/vansyson1308/vansoncraft/releases); how a release is made is in
[docs/releasing.md](docs/releasing.md).

## 0.27.0 (2026-12-30)

### Added

- **Embroidery machine files.** Export As, `document.export` and the `export` tool write the art as stitches for
  embroidery machines: DST, PES, JEF, EXP, VP3 and XXX. Each fill and stroke becomes satin, rows of stitches or a running
  line by its size, with underlay and pull compensation for the fabric; what later art covers is not sewn, close colors
  join down to 15 threads, and shapes are ordered for few thread changes. `stitchWidth` sets the size in millimeters,
  `fabric` the material and `fabricColor` the color left bare. `document.stitchPreview` draws the stitches on a layer of
  their own first, and Export As has the size, the fabric, the color left bare, the preview and the threads in sewing
  order in its Embroidery Options. The files read back stitch for stitch, but none has been sewn on a machine yet: sew a
  sample on scrap fabric first (`docs/mcp.md` › Embroidery export).

- **Pictures from words.** Say what is in a picture and how it relates, and VansonCraft works out construction,
  balance, contact, light and shadow and draws it as ordinary editable shapes. Then change one thing in words: only that
  is redrawn, and shapes you changed by hand stay yours. Eleven commands (`art.draw`, `art.revise`, `art.explore`,
  `art.look`, `art.critique`, `art.advise`, `art.capabilities`, `art.status`, `art.resolve`, `art.construct`,
  `art.stroke`) in the app, the CLI and MCP, and three MCP tools, `draw_scene`, `revise_scene` and `scene_help`. Problems
  can be put in English or Vietnamese. What it draws, how, and what it can't: `docs/art/README.md`; pictures:
  `examples/scenes`.
- **`study.hatch {bend}`** bows hatching lines so that they run round a form.

- **What to do about an error: `hint` and `related`.** A failed MCP call keeps its error text and its notes, and gains a
  last text block, a JSON object `{hint, related?}`, when there is something to add (`docs/mcp.md` › What to do about
  an error):
  - an unknown command names the nearest commands with their labels: the engine's "did you mean", then what
    `find_command` finds for the words of the id (`object.flipHorizontal` → `object.reflect`);
  - a command id given as an MCP tool's name says to run it with `run_command`; a misspelt MCP tool names the nearest
    tools;
  - bad params point to `vansoncraft://command/{id}`; a command that can't run now, no document open and a stale id
    each say where to look.

### Fixed

- **`find_command` and Vietnamese typed decomposed.** A vowel typed as its letter followed by combining marks, as some
  keyboards and systems write it, was compared as a word with other diacritics, so "mờ" (blur) and "mở" (open) were
  no longer told apart. It is now the vowel.
- **`find_command` and invisible characters.** A zero-width space, joiner or non-joiner, a left-to-right or right-to-left
  mark, a word joiner, a byte-order mark or a soft hyphen inside a word split it in two; it is skipped.
- `find_command` returns each command once, should a catalogue list an id twice: the desktop menu's listing, which the
  app runs first, or else the first.
- `docs/mcp.md` gives `doc_lint`'s hints as the lint writes them, with `scope: "document"`.

## 0.26.0 (2026-11-29)

Agents drawing over MCP make fewer guesses and fewer silent mistakes. The defects come from an agent's trial of 0.25.0,
in which it drew an A4 poster; `PLAN.md` lists each one, with its cause and its test.

### Changed

- **`vansoncraft --help` typed in a Windows terminal prints there (VC-18).** The desktop app is a GUI program, so
  `--help` and `--version` printed nothing in cmd, PowerShell or Windows Terminal; they now attach to that console. The
  help says the MCP server for AI apps is `vansoncraft-cli` (`vansoncraft-cli.exe`), not the desktop app, and how to
  connect one (`vansoncraft-cli setup <client> --apply`), with the CLI's full path; the command line's errors print in
  the terminal too. cmd doesn't wait for a GUI program, so the text comes after its next prompt: `start /wait vansoncraft
  --help` keeps the order.
- **Radial gradients from agents fit their object (VC-08).** Through the MCP tools, a radial gradient without
  `start`/`end` fits the ellipse of each object's bounds: its last stop reaches the edge all round, so a glow that
  fades to opacity 0 has no hard rim on an ellipse. It is the new `fit: "ellipse"` of `paint.setFill`,
  `paint.setStroke`, `appearance.setItem` and `paint.editGradient`. The engine's default, which the app's panels,
  recorded actions and journals keep, is unchanged (`fit: "circle"`). Files are unchanged: the placement is stored as
  any placed gradient's is. ([ADR 0001](docs/adr/0001-radial-gradient-fit.md))
- **Misspelt keys inside parameters are refused (VC-16).** Before, `paint.setFill {gradient: {type: "radial"}}`
  silently drew a linear gradient. The keys of the objects inside parameters are now checked, among them:
  - the gradient of `paint.setFill` and `paint.setStroke`;
  - the anchors of `path.create`;
  - the runs of `text.editRange`;
  - the others listed in `NESTED_CHECKED`.

  The error names the key's path and the key it may have meant (`gradient.type`: did you mean `gradient.kind`?).
  `paint.setFill` and `paint.setStroke` now check their top-level keys too. A call that sent such a key is refused
  where it used to be mishandled. Recorded actions and journals still play.
  ([ADR 0005](docs/adr/0005-nested-parameter-keys.md))

### Added

- **An agent guide (`AGENT_GUIDE.md`)**, also served by the MCP server as `vansoncraft://guide`, which the server's
  `instructions` point to: which program is which, the order to work in (a summary first, `find_command`, `howto`,
  atomic batches and dry runs, checkpoints, a preview and the lint before finishing), files, `request_id` and
  `expect_document`, and what the errors mean.
- **Drawing helpers for agents (C1).** Four commands put a construction in place in one call and one
  undo step (`docs/mcp.md` › Drawing helpers for agents):
  - `path.create {through: [[x, y]…], closed?, tension?}` draws a smooth path through 2–10000 points,
    one anchor at each: a centripetal Catmull-Rom spline as cubic Béziers, both handles of each anchor
    on one line; `tension` 0–1 (default 0.5, the Catmull-Rom curve). `through` beside `anchors` or `d`
    is refused.
  - `guide.layout {kind: thirds|golden|circles|ratio, artboard?, margin?, ratio?, count?}` lays out
    ruler guides at thirds or at the golden section of an artboard (default the active one), concentric
    circles at its centre, or the largest centred rectangle of a ratio (`"16:9"`); circles and
    rectangles are guide paths, since ruler guides are straight lines.
  - `artboard.preset {preset, x?, y?, name?}` adds an artboard of a common size (logo, icon, favicon,
    social square, story and landscape, A4, A3, a 90 × 54 mm business card); `artboard.presets` lists
    them. The business card gives the document a 3 mm bleed when it has none, and keeps a bleed already
    set: bleed is one setting of the whole document.
  - `effect.preset {preset: glow|softShadow|rimLight, ids?, color?, strength?}` adds tuned Outer Glow,
    Drop Shadow or Inner Glow effects to the selection or `ids`.

- **Worked recipes for agents (`howto`).** The MCP tool `howto {topic?}` lists ten recipes (a soft glow, a drop
  shadow, centring type on the artboard, uniting shapes, clipping art, a radial repeat, an atomic batch, checking before
  an export…), each a series of tool calls with why each step is there. Every recipe runs as a test.
- **What a font can do, before an agent sets type (VC-07).** `text.fontList {family}` says whether the family is
  `variable` and its `source` (`bundled`, `system` or `added`); `font.coverage {family, style?, language: "vi" | text}`
  lists the characters a face has no glyph for (the letters Vietnamese is written with by default), names the face it
  checked, and says when `text` had more characters than it checks.
- **The MCP server starts VansonCraft when an agent needs it (VC-17).** `vansoncraft-cli mcp --connect ADDR
  --launch` starts whether or not the app runs. The first tool call starts the desktop app beside it, confined to
  `--folder DIR` (default `Documents/VansonCraft`), and waits up to 20 s.
  - When VansonCraft is already open without the control port, its window asks "Let an AI agent control
    VansonCraft?" instead of a second window opening. Only the person can allow it, and only for the folders it
    was shown. A window that already listens on a control port refuses the question, and a VansonCraft that
    refuses it ends the launch: the agent is told at once.
  - An app on the port that may reach files outside the folder is refused, on every connection, reconnects
    included. An app started again after it was closed counts as restarted: only reads until `doc_inspect`.
  - The started app outlives the AI app. `--launch` needs `--connect 127.0.0.1:PORT`, and isn't available on
    macOS, where it would open a second window.
  - `app.identity` reports `automationRoots`.
  - `setup` writes `--launch` into every desktop entry (not on macOS), replacing a 0.25.0 entry on `--apply`;
    `setup --no-launch` and `mcp --no-launch` keep the old behaviour. `doctor` says which an entry uses.
    ([ADR 0003](docs/adr/0003-launch-the-app.md))
- **A failed connect says why (VC-03).** On this computer, a refused or timed-out connect now reads "VansonCraft
  isn't running with `--control PORT`", within half a second (Windows retries a closed port for about two
  seconds, which made it a timeout before).
- **`doc_inspect {mode: "summary"}` (VC-19)**: a few KB whatever the document holds (under 4 KB with 500 objects,
  where the full inspect is about 450 KB): the document, its artboards and top layers with their counts, the
  selection's count and first ids, the history's count and last steps, and how to list more.
- **Paints to pass back (VC-09).** Each node `doc_inspect` lists has `fillPaint` and `strokePaint`: the
  `paint.setFill` / `paint.setStroke` params that give an object the same paint again (a colour in its own model, a
  swatch link and its tint, a gradient's stops, placement and freeform points, a pattern's swatch). `fill` and
  `stroke` stay the labels they were.
- **How long a call took (VC-13)**: `_meta.elapsedMs` on every reply, and each step's time for `command_batch`. A call
  over 5 s is logged, and its reply says so in a text block of its own after the data.
- **`expect_document` on every tool that changes a document or writes it (VC-12)**, not only on the four command
  tools: the drawing, paint, transform, effect, undo, save and export tools, and the UI gestures. `app.save` and
  `app.export` check it in the app as they write (`features: expectDocumentFiles`).
- **Checkpoints, differences and a lint for agents.** `checkpoint {action: create|list|restore|delete}` keeps copies of
  the document while it is open (never saved, never undo steps; a restore is one undo step, made as Undo makes its
  own); `doc_diff` lists the objects added, removed and changed since one (any property of their own, or their place in
  the stack) and the document's own properties that changed; `doc_lint` is Health Check over the whole document, each
  kind with the fix that removes it, plus overflowing type and hairline strokes.
- **`command_batch {dry_run: true}`** checks the batch as the run checks it, without running any step: its options,
  each command exists and takes the keys of its params (the new `engine.check`), each drawing step's arguments, and
  references name earlier steps.

- **A tool call retried with its `request_id` runs once (VC-15).** Every MCP tool takes `request_id`.
  - After a lost reply, `doc_inspect` lists the ids that ran (`recentRequests`).
  - The same call sent again with the same id gets its first reply (`replayed: true`) instead of running
    twice, also from a new server process.
  - A call that failed runs again.
  - The same id on another call is refused.
  - The desktop app keeps the last 256 calls for 10 minutes.
  - ([ADR 0002](docs/adr/0002-request-ids.md))
- **`open_file` of a file already open says so, and `reload` reads the disk (VC-10).**
  - The reply has `alreadyOpen: true`, the tab's `uid` and `dirty`.
  - `reload: true` reads the saved file again into its tab as a new document (`document.reload`).
  - A tab with unsaved changes is reloaded only with `discardChanges: true`.
  - **Changed:** the headless MCP server used to open a second copy of an open file. It now answers
    as the desktop app does.
- **`doc_inspect` answers with no document open (VC-06):** `documentOpen: false`, `documents: []`,
  `backend`. With documents open it lists them (`documents`). A desktop app restarted with no document
  open no longer leaves the MCP server refusing every change.
- `app.identity` names `features` (`idempotencyKey`, `openReload`, `radialFit`); the server sends each
  only to an app that names it.
- **`setup --apply` connects every client, editing its settings in place (VC-04).** Before, `--apply` wrote only
  Claude Desktop's file, rewritten in `serde_json`'s layout: keys reordered, the byte-order mark, CRLF line ends and
  indentation lost. Now:
  - `setup claude-code --apply` and `setup codex --apply` go through `claude mcp add` / `codex mcp add` when that
    command is installed and its `mcp add --help` looks like the syntax used;
  - otherwise, and for Claude Desktop, the settings file is edited as text, so only the `vansoncraft` entry changes
    and every other byte stays;
  - each write is atomic (through symlinks, owner-only staging, permissions kept), read back, made again when
    another program wrote the file meanwhile, and backed up first (the newest five backups are kept).

  `--record` and `setup --remove-recorded` let an installer take out only the entries it wrote and nobody changed
  since, or put back the entry it replaced. The code is the new `vansoncraft-agents` crate, which the installer and the app will share.
- **`doctor` lists Claude Desktop's extensions (VC-05)**, only reading them. It warns when one runs VansonCraft
  beside the settings file's entry: Claude Desktop would then start two servers.
- **`find_command`: a command from plain words, in English or Vietnamese (VC-14).** `command_list` only matched a
  substring of the id, label or menu, so "flip horizontally", "round corners", "làm mờ" or "bo goc" found nothing.
  The new read-only MCP tool `find_command {intent, limit?, enabled_only?}` ranks the catalogue by the words of the
  intent and returns `{intent, results: [{id, label, labelVi?, menu, score, enabled, params?, ui?, effect?}]}`:
  - diacritics are optional ("lam mo" is "làm mờ") and a longer word may have one letter wrong ("gruop");
  - each command is found by its id, label, menu path, its Vietnamese label and menu names (the desktop app's,
    copied into the server by `cargo xtask ui-commands`, which CI checks) and a short list of everyday words;
  - an effect intent ("blur", "đổ bóng") finds `effect.apply` with the effect id to give it.

  `command_list` and `list_commands` are unchanged. ([ADR 0006](docs/adr/0006-find-command.md))

- **The Windows installer connects your AI apps (VC-01).** A new "Connect AI apps" page ticks Claude Desktop, and
  Claude Code and Codex when they are found for you. After the files are in place it runs `vansoncraft-cli setup
  <client> --apply --record --if-installed` for each, so the app's settings get VansonCraft's entry and nothing else
  changes. Only an install connects: a repair doesn't put back an entry you took out. Uninstalling takes out only the
  entries it wrote and nobody changed since. `msiexec … NOAGENTS=1` connects none.
- **The uninstall entry records where VansonCraft is installed (VC-02)** (`InstallLocation`).

### Fixed

- **An exported SVG reopens as it went out (VC-11).** Before, a poster exported to SVG and opened again had lost
  its type's optical size (the `Banner Bold` of Sitka came back as the `Text Bold` face, wider), its paths of
  several subpaths came back as compound paths, and the document reopened in pixels. Now:
  - `<text>` carries its face (`data-vc-family`, `data-vc-style`, `data-vc-psname`), and `font-family` lists a
    face's legacy family first, so other readers find it too;
  - a compound path's `<path>` says so (`data-vc-kind`), and every other path of several subpaths stays one path
    (the glyph outlines of type still reopen as compound paths);
  - the root names the document's units (`data-vc-units`).

  The SVG export's new `clean: true` leaves these attributes out (and `data-vansoncraft-mask`), only from start
  tags, and can't be combined with `preserveEditing`. A face standing in for a missing font or style is never named. An SVG from elsewhere naming a legacy family
  (`'Sitka Banner'`) opens in that face. ([ADR 0004](docs/adr/0004-svg-round-trip.md))
