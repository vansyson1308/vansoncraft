# ADR 0005: Checking the keys of objects inside command parameters

- **Status:** accepted (2026-11-28), for 0.26.0
- **Defect:** VC-16 in `PLAN.md`

## Context

`paint.setFill {gradient: {type: "radial"}}` drew a linear gradient, with no error. The key is
`kind`, and nothing reported the misspelling. Two things let it through:

1. **The command wasn't checked at all.** `paint.setFill` was one of 125 commands in `UNCHECKED`
   (`crates/engine/src/cmd/params.rs`). These commands' params descriptions hadn't been proven to
   name every key they read, so not even their top-level keys were checked.
2. **Only the top level was checked.** For the commands that are checked, keys were checked at the
   top level only (docs/mcp.md › Parameter keys). The exceptions were the options of exports and
   saves, and an effect's params.

Typed schemas (`CommandSpec::schema`, `crates/engine/src/schemas.rs`) can check every level, but
only 7 commands have one.

## Decision

1. **Check nested objects against the description.** The keys of an object inside a value
   (`key?: {…}`, and lists of objects `key?: [{…}]`) are checked against the same params
   description the top level is checked against, at every level it describes.
   - An unknown key is a parameter error that names its path and the key it may have meant:
     ``unknown parameter `gradient.stops[1].opactiy`; did you mean `gradient.stops[1].opacity`?``.
   - Common synonyms agents write (`type`→`kind`, `colour`→`color`, `alpha`→`opacity`,
     `position`→`offset`) are suggested too.
2. **Only objects whose description has been checked, and that the command would let pass.** A
   nested object is checked only when its description has been checked against the code that
   reads it and against the app's calls that write it, at every level: `NESTED_CHECKED`. Until
   then it stays the command's to read. An object the command already refuses an unknown key in
   (`file.new` `artboardLayout`, `dimension.create` `options`) keeps the command's own message,
   which tests and callers rely on. This
   audit found descriptions missing keys the code reads, and fixed them:
   - `gradient.freeform` and the stops' `plates` (paint.setFill);
   - `smooth` (path.create, path.setAnchors anchors);
   - `aligned` (paint.setFill, read with `item`);
   - `inline` (text.editRange runs).
3. **Every nested object is accounted for.** `tests::params::every_object_inside_a_value_is_accounted_for`
   walks the whole catalogue. Each object inside a value must be one of:
   - checked, in which case a bogus key at its top is refused;
   - read by another check (export and save options, effect params, batch steps);
   - of a command still in `UNCHECKED`;
   - listed as open, with the reason (a variable's or an axis's name, a plug-in's own params, or a
     description that can't name each key yet).

   A new nested object fails the test until it is classified.
4. **`paint.setFill` leaves `UNCHECKED`**, and with it `paint.setStroke`, which takes its keys. A
   command that takes another's keys (`…as paint.setFill`) checks the nested objects as that one
   does.
5. **Saved steps still play.** `Session::replay` (journals, recorded actions) skips the key check
   as before, so a step recorded with a key no command reads any more still plays.

## Why the description and not a typed schema per command?

There are about 850 checked commands. The description is already the source the top level is
checked against, and it is what agents read in `command_list`. With one source, the
documentation and the behaviour can't disagree. A missing key is fixed in the description, which
documents it at the same time. Commands with a typed schema keep it.

## Consequences

- A call that sent a misspelt key inside a listed object, and was silently mishandled, is now
  refused. This is the intended change, and the changelog says so.
- The commands left in `UNCHECKED` and the open nested objects are the work list for batch B.
