# ADR 0006: Finding a command from what an agent wants (`find_command`)

- **Status:** accepted (2026-11-28), for 0.26.0
- **Defect:** VC-14 in `PLAN.md`

## Context

The catalogue holds about 1450 commands (`engine.commands`: engine, host and desktop menu
commands). `command_list` and `list_commands` narrow it with `filter`, a case-insensitive substring
of the id, the English label or the menu path. An agent that knows what it wants but not the name
finds nothing:

- "flip horizontally" (the command is Reflect…, `object.reflect`);
- "round corners" (Live Shape Properties, `object.setLiveShape`);
- "làm mờ" (blur: an effect, applied with `effect.apply`), or "lam mo" without diacritics;
- "bo tròn góc" (round corners), or a word with one letter wrong ("gruop").

The desktop app already translates every label and menu name into Vietnamese
(`crates/ui-egui/src/i18n/vi.tsv`), but the MCP crate can't depend on ui-egui
(`cargo xtask layers`), so none of it reached the server.

## Decision

1. **A new read-only tool, `find_command {intent, limit?, enabled_only?}`.** It returns
   `{intent, results: [{id, label, labelVi?, menu, score, enabled, params?, ui?, effect?}]}`, best
   first, at most `limit` (1 to 20, default 5). `params` is the start of the command's params text
   (240 characters; `command_list` with the id as filter has all of it), `ui: true` marks a desktop
   menu command, `effect` is the effect id for `effect.apply` when the intent named an effect
   ("blur" → `blur.gaussian`). Nothing else changes: `command_list` and `list_commands` keep
   their arguments and replies. The catalogue comes from `engine.commands`, as for
   `list_commands`, so the tool works headless and against the desktop app.
2. **Words are compared folded.** Lower case, without diacritics: combining marks are dropped (an
   intent written decomposed) and precomposed Latin letters map to their base letter (every
   Vietnamese vowel with its tone; `đ` → `d`). Words are runs of letters and digits; ids also split
   at `.` and camel case (`addAnchorPoints` → add, anchor, points, and the whole word).
   A handful of stop words ("the", "of", "các"…) count 0.3 as much, only whole, and a label's
   coverage leaves them out. They are compared as written, not folded: folded, "tô" (fill), "độ",
   "đổ", "căn" (align), "ẩn" (hide) would be "to", "do", "can", "an". An unaccented stop word is
   one only in a text without diacritics, so "in tài liệu" keeps "in" (print).
3. **Scoring.** For each command: its English label, its Vietnamese label, each synonym phrase,
   its id, its English menu path and its Vietnamese menu path. For each word of the intent, its best
   match in any of them counts:
   - a whole word: 1 (0.8 when the intent has diacritics and the word has others, so "mờ" prefers
     "mờ" over "mở");
   - the start of a longer word ("rect" → rectangle) or a longer form of a word ("corners" →
     corner): 0.7;
   - for a word of five letters or more that no command has, one letter changed, added, removed or
     two swapped: 0.6 (a word the index has is never taken for a typo: "phóng" is not "chồng").

   Each match is weighted by the field (labels and synonyms 3, the id 2, menus 1.5) and by how rare
   the word is (`ln(1 + N / commands with the word)`, so "object" counts little). A word written
   with diacritics is as rare as it is with them ("phóng" is rarer than "phong", common through
   "phông"), and a longer word matched by its start weighs no more than the intent's word itself. Two words of the
   intent found side by side in a field add half their weight again (Vietnamese meaning lives in
   word pairs: "làm mờ", "đổ bóng"), and a label or synonym the intent covers adds up to its weight
   once (so "group" prefers Group to Group Selection). Scores are rounded to three decimals; equal
   scores come in id order, so the same question always gets the same answer.
4. **Vietnamese labels are generated, not hand-copied.** `cargo xtask ui-commands` writes
   `crates/mcp/src/vi_labels.tsv` beside the `UI_COMMANDS` mirror: the plain rows of `vi.tsv` whose
   English is a command label or menu name, `English<TAB>Vietnamese`, sorted (about 57 KB of the
   395 KB catalogue). The labels are read from the sources that define commands: the desktop
   `UI_COMMANDS` table, the command specs in `crates/engine/src/cmd*` (the string after a command id
   and the menu array after it, with `concat!` expanded) and the server's host commands.
   `cargo xtask ui-commands --check`, which `cargo xtask ci` runs, fails when the committed file
   drifts. The server reads it with `include_str!`.
5. **Synonyms are a short curated table** (`crates/mcp/src/find/synonyms.rs`): everyday English and
   Vietnamese words for about sixty commands and effects, where they differ from the label ("flip",
   "lật ngang", "bo góc", "chuyển chữ thành đường viền"). Written for VansonCraft; no other
   application's text.
6. **Built once.** The index (words, weights, fields) is kept for the catalogue it was built from,
   keyed by a hash of its ids, labels and menus; `enabled` and `params` are read from the
   catalogue of each call. An intent is at most 300 characters and 24 words, and at most 20,000
   commands are indexed, since a desktop app's catalogue is input like any other.

## Why not a dependency for Unicode normalization?

`unicode-normalization` is already in the build (through other crates), but its licence is
`(MIT OR Apache-2.0) AND Unicode-3.0`, and `Unicode-3.0` is not on the licence allowlist
(`AGENTS.md`), as `crates/scriptcheck` and `crates/js` note for `unicode-properties`. Folding only
needs combining marks dropped and accented Latin letters mapped to their base, which a short table
does; a test checks every Vietnamese letter, upper and lower case.

## Consequences

- An agent can ask in its own words, in English or Vietnamese, and gets ids it can run; the tool
  is listed in `tools/list` with `readOnlyHint: true` (34 tools).
- A label or translation change in the desktop app reaches the server only through
  `cargo xtask ui-commands`; CI fails until it is run and committed.
- The scores are a ranking, not a probability; their scale may change with the catalogue.
- The catalogue is fetched on each call, as `list_commands` does; the index is reused while it
  stays the same. Measured in a test build of the headless server: about 1.4 ms a search and 6 ms
  a whole call. Against the desktop app the call also carries the catalogue over the control
  channel (not measured).
- Labels the desktop app keys by command id (`@id` rows) aren't read: `vi.tsv` has none.

## Tests

- `crates/mcp/src/tests/findcmd.rs`:
  - `an_intent_finds_its_command_in_the_top_3`: 95 intents, 45 English (5 misspelt) and 50
    Vietnamese (36 with diacritics, 10 without, 4 with the wrong ones), each finds its command in
    the top 3. On `main` the tool doesn't exist (`unknown tool`);
  - limit and order, an empty intent refused, `enabled_only`, labels and params of a result;
  - every synonym names a command and an effect that exist;
  - `every_label_the_app_translates_has_its_vietnamese`: every label and menu name of the live
    catalogue that `vi.tsv` translates is in `vi_labels.tsv`, with the same translation;
  - a search is quick.
- `crates/mcp/src/find.rs`: folding (every Vietnamese letter), words, one edit apart, stop words.
- `crates/mcp/tests/protocol_props.rs`: any intent (random text, and diacritics precomposed and
  decomposed, camel case, emoji) gets results within the limit, best first, or a tool error; and
  every tool, `find_command` among them, survives junk arguments.
- `xtask/src/vi_labels.rs`: labels after command ids, menus, `concat!`, comments and character
  literals; plain rows.
