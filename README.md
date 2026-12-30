<p align="center">
  <img src="assets/app-icon/hicolor/256x256/apps/io.github.vansyson1308.vansoncraft.png" width="128" height="128" alt="VansonCraft icon: a V drawn as a path with one Bézier handle, on a deep teal tile">
</p>

<h1 align="center">VansonCraft</h1>

<p align="center">
  <b>Vector illustration: an open-source, modern vector art application, built in pure Rust.</b>
</p>

<p align="center">
  A fast, open-source vector illustration workflow. It runs natively on macOS, Windows, Linux and
  FreeBSD, and in the browser via WebAssembly, and agents such as Claude and Codex can draw with it
  over MCP (<a href="AGENT_GUIDE.md">agent guide</a>).
</p>

<p align="center">
  <img alt="Status: in active development" src="https://img.shields.io/badge/status-in%20active%20development-123c46?style=flat-square">
  <img alt="Written in pure Rust" src="https://img.shields.io/badge/pure-Rust-b83a24?style=flat-square&logo=rust&logoColor=white">
  <img alt="Runs on macOS, Windows, Linux, FreeBSD and the web" src="https://img.shields.io/badge/runs%20on-macOS%20%C2%B7%20Windows%20%C2%B7%20Linux%20%C2%B7%20FreeBSD%20%C2%B7%20Web-555555?style=flat-square">
  <img alt="MCP server for agents" src="https://img.shields.io/badge/agents-MCP%20server-555555?style=flat-square">
  <img alt="License: MIT OR Apache-2.0" src="https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-555555?style=flat-square">
</p>

<p align="center">
  <a href="https://github.com/vansyson1308/vansoncraft"><b>Source</b></a> ·
  <a href="https://github.com/vansyson1308/vansoncraft/issues">Issues</a> ·
  <a href="docs/speed/README.md">Drawing with agents</a> ·
  <a href="ROADMAP.md">Roadmap</a>
</p>

<br>

<p align="center">
  <img src="docs/images/shot-1-neon.png" alt="VansonCraft editing the Neon Drive poster: the title is selected, the Appearance panel lists its live Outer Glow, and the Properties panel shows its character settings" width="100%">
  <br><sub><b>Neon Drive</b>: a Pathfinder-cut sun, live Outer Glow on the type and grid, and clipping masks · <code>examples/neon-drive.vansoncraft</code></sub>
</p>

<p align="center">
  <a href="#a-look-around">A look around</a> ·
  <a href="#made-in-vansoncraft">Made in VansonCraft</a> ·
  <a href="#drawing-with-agents-after-harold-speed">Drawing with agents</a> ·
  <a href="#tải-và-dùng-ngay">Download and use</a> ·
  <a href="#why-vansoncraft">Why VansonCraft</a> ·
  <a href="#build-from-source">Build from source</a> ·
  <a href="#status">Status</a> ·
  <a href="#downloads">Downloads</a> ·
  <a href="#license-and-credits">License</a>
</p>

## A look around

<table>
<tr>
<td width="50%" valign="top">
  <img src="docs/images/shot-2-ribbons.png" alt="Three live blend ribbons clipped to the artboard, one selected with its key paths showing; the Layers panel lists the clip group, the blends and the selected blend's two key paths" width="100%">
  <p align="center"><sub><b>Live Blends and Layers</b>: editable key paths, smooth colour, every object a row</sub></p>
</td>
<td width="50%" valign="top">
  <img src="docs/images/shot-4-bezier.png" alt="Direct Selection tool showing anchor points and Bézier handles on a crescent built with Pathfinder, with the contextual task bar below it" width="100%">
  <p align="center"><sub><b>Pen and Direct Selection</b>: real Bézier anchors and handles, plus a contextual task bar</sub></p>
</td>
</tr>
<tr>
<td width="50%" valign="top">
  <img src="docs/images/shot-6-revolve.png" alt="A still life of a vase, a bowl, a sphere and a bottle made with 3D Revolve; the vase is selected and the Revolve dialog shows its rotation, cap and view settings beside the rotation gizmo" width="100%">
  <p align="center"><sub><b>3D Revolve</b>: smooth vector shading, caps and a rotation gizmo · <code>examples/still-life.vansoncraft</code></sub></p>
</td>
<td width="50%" valign="top">
  <img src="docs/images/shot-7-dimensions.png" alt="A bracket drawing in the light theme with linear, angular, diameter and radius dimensions; the Dimension tool is active and the Properties panel shows the selected dimension's units, precision and style" width="100%">
  <p align="center"><sub><b>Dimension tool</b>: lengths, angles and radii that follow the art they measure · <code>examples/bracket-drawing.vansoncraft</code></sub></p>
</td>
</tr>
<tr>
<td width="50%" valign="top">
  <img src="docs/images/shot-5-perspective.png" alt="Two lit building facades drawn on the left and right planes of a two-point perspective grid at sunset, with the Perspective Selection tool and the Plane Switching Widget" width="100%">
  <p align="center"><sub><b>Perspective Grid</b>: art attached to its planes stays editable in perspective · <code>examples/perspective-city.vansoncraft</code></sub></p>
</td>
<td width="50%" valign="top">
  <img src="docs/images/shot-3-sheet.png" alt="Four artboards in the light UI theme: Pathfinder, Gradient Mesh, radial Repeat and Envelope Distort" width="100%">
  <p align="center"><sub><b>Multiple artboards, light theme</b>: Pathfinder · Gradient Mesh · live radial Repeat · Envelope Distort · <code>examples/feature-sheet.vansoncraft</code></sub></p>
</td>
</tr>
</table>

## Made in VansonCraft

Every piece below was built entirely through VansonCraft's command API, the same one the MCP server
exposes to agents, and exported by VansonCraft's own renderer. The source files are in
[`examples/`](examples).

<table>
<tr>
<td width="50%" valign="top">
  <img src="docs/images/art-neon-drive.png" alt="Neon Drive synthwave poster: a striped orange sun setting between purple mountains over a glowing pink grid" width="100%">
  <p align="center"><sub><b>Neon Drive</b>: synthwave poster with glowing type and grid</sub></p>
</td>
<td width="50%" valign="top">
  <img src="docs/images/dusk-poster.png" alt="Dusk poster: a gradient sky with stars and birds, a glowing sun behind layered purple mountains and pine trees" width="100%">
  <p align="center"><sub><b>Dusk</b>: gradient sky, glowing sun, layered mountains</sub></p>
</td>
</tr>
<tr>
<td colspan="2" valign="top">
  <img src="docs/images/art-ribbons.png" alt="Live Blends: three wide ribbons blending yellow to pink and teal to purple, crossing over a dark background" width="100%">
  <p align="center"><sub><b>Live Blends</b>: 70 steps, smooth colour, editable spines</sub></p>
</td>
</tr>
<tr>
<td colspan="2" valign="top">
  <img src="docs/images/art-still-life.png" alt="Still life: a teal vase, a coral bowl, a white sphere and a mustard bottle on a warm table, all made with 3D Revolve" width="100%">
  <p align="center"><sub><b>Still Life</b>: four revolved profiles with smooth vector shading</sub></p>
</td>
</tr>
<tr>
<td width="50%" valign="top">
  <img src="docs/images/art-repeat.png" alt="Radial Repeat mandala: teal petals around a coral center, ringed by yellow dots" width="100%">
  <p align="center"><sub><b>Radial Repeat</b>: a live mandala</sub></p>
</td>
<td width="50%" valign="top">
  <img src="docs/images/art-envelope.png" alt="Envelope Distort: rainbow stripes and the word WARP bent into a waving flag" width="100%">
  <p align="center"><sub><b>Envelope Distort</b>: striped type warped into a flag</sub></p>
</td>
</tr>
<tr>
<td width="50%" valign="top">
  <img src="docs/images/art-mesh.png" alt="Gradient Mesh: three softly shaded purple, pink and cyan spheres on a dark background" width="100%">
  <p align="center"><sub><b>Gradient Mesh</b>: shaded spheres</sub></p>
</td>
<td width="50%" valign="top">
  <img src="docs/images/art-pathfinder.png" alt="Pathfinder: a purple gradient crescent moon and three orange stars on a peach background" width="100%">
  <p align="center"><sub><b>Pathfinder</b>: a crescent and stars from exact booleans</sub></p>
</td>
</tr>
</table>

## Pictures from words

Say what is in a picture and how it relates. VansonCraft works out how the things are built, how they stand, bend and
take light, and draws ordinary editable shapes. Then change one thing in words, in English or Vietnamese: only that is
drawn again, and what you changed by hand stays yours. It runs in the app, the CLI and MCP (`draw_scene`,
`revise_scene`, `scene_help`), with no model or service inside. How it works, a benchmark with small and strong models
and what it can't draw: [`docs/art/`](docs/art/README.md); pictures and their scenes:
[`examples/scenes/`](examples/scenes/README.md).

<table>
<tr>
<td width="46%" valign="top">
  <img src="examples/scenes/vase.png" alt="A ceramic vase of wildflowers on a wooden table beside a window in the late afternoon" width="100%">
  <p align="center"><sub><b>Five things and an hour</b>: wall, window, table, vase, flowers, late afternoon</sub></p>
</td>
<td width="54%" valign="top">
  <img src="examples/scenes/robot.png" alt="A small robot sits alone on a long bench in the rain, holding a paper boat" width="100%">
  <p align="center"><sub><b>Feeling in the posture</b>: a robot whose mood is <code>waiting</code></sub></p>
</td>
</tr>
</table>

## Drawing with agents, after Harold Speed

VansonCraft adds a drawing method for agents, grounded in a full reading of Harold Speed's *The
Practice and Science of Drawing* (1913): study commands that measure what was drawn
(`study.values`, `study.balance`, `study.lines`, `study.proportions`, `study.compare`), previews of
any region in colour, grey or value groups (`study.render`, MCP `render_preview`), construction
lines and clipped hatching drawn as editable art (`study.blockIn`, `study.hatch`), the method notes
as MCP resources and four workflows as MCP prompts. The reading ledgers, the traceability from each
principle to the app, the acceptance results and the client set-up are in
[`docs/speed/`](docs/speed/README.md); the example drawings in [`examples/speed/`](examples/speed/README.md).

<table>
<tr>
<td width="33%" valign="top">
  <img src="examples/speed/vase-A.png" alt="A vase of flowers rising along a diagonal: dark vase, light flowers, a quiet middle-tone ground" width="100%">
  <p align="center"><sub><b>Composition A</b>: a diagonal rise in three value groups</sub></p>
</td>
<td width="33%" valign="top">
  <img src="examples/speed/line-study.png" alt="A line study of the same vase of flowers: weighted contour lines, hatching that follows the form" width="100%">
  <p align="center"><sub><b>Line study</b>: weight hierarchy and hatching down the form</sub></p>
</td>
<td width="33%" valign="top">
  <img src="examples/speed/mass-study.png" alt="A mass study of the vase of flowers in three flat tones" width="100%">
  <p align="center"><sub><b>Mass study</b>: three tones, fills only</sub></p>
</td>
</tr>
</table>

## Tải và dùng ngay

Tải gói đã build sẵn, cài, kết nối Claude hoặc Codex rồi vẽ: không cần Rust, không clone, không biên dịch.
Download VansonCraft and draw with Claude or Codex, with no Rust, no clone and no build.

**VansonCraft 0.27.0** is a **pre-release**: alpha quality, for Windows x64 and Linux x86_64. The
files are not code-signed. They are listed on the
[release page](https://github.com/vansyson1308/vansoncraft/releases/tag/v0.27.0); what changed since 0.26.0 is in
[`CHANGELOG.md`](CHANGELOG.md): embroidery machine files (DST, PES, JEF, EXP, VP3, XXX) and pictures from words.

| File | For | Size |
|---|---|---|
| [`vansoncraft-0.27.0-windows-x64.msi`](https://github.com/vansyson1308/vansoncraft/releases/download/v0.27.0/vansoncraft-0.27.0-windows-x64.msi) | Windows x64. Installs for the current user by default; app and CLI; connects the AI apps you tick. | 77.5 MiB |
| [`vansoncraft-0.27.0-windows-x64-portable.zip`](https://github.com/vansyson1308/vansoncraft/releases/download/v0.27.0/vansoncraft-0.27.0-windows-x64-portable.zip) | Windows x64, without installing. Unpack it into a folder you keep. | 102.9 MiB |
| [`vansoncraft-0.27.0-linux-x86_64.tar.gz`](https://github.com/vansyson1308/vansoncraft/releases/download/v0.27.0/vansoncraft-0.27.0-linux-x86_64.tar.gz) | Linux x86_64, glibc 2.35+. App and CLI, the copy to give an agent. | 97.2 MiB |
| [`vansoncraft-0.27.0-linux-x86_64.AppImage`](https://github.com/vansyson1308/vansoncraft/releases/download/v0.27.0/vansoncraft-0.27.0-linux-x86_64.AppImage) | Linux x86_64, the desktop app in one file. | 90.1 MiB |
| [`SHA256SUMS.txt`](https://github.com/vansyson1308/vansoncraft/releases/download/v0.27.0/SHA256SUMS.txt) | checksums of every package | |

**What was checked:**
- **Before publishing:** these exact files, on fresh Windows Server 2025 and Ubuntu 24.04 runners: the MCP server, `setup` and `doctor`, the desktop app with the bridge, and the MSI's install and uninstall ([run 52741168028](https://github.com/vansyson1308/vansoncraft/actions/runs/52741168028)).
- **After publishing:** the workflow downloaded them again from the public links, without a token, on fresh Ubuntu 24.04 and Windows Server 2025 runners, checked them against `SHA256SUMS.txt`, and ran `vansoncraft-cli --version` and the scripted MCP client on both.
- **By hand, in a Linux development environment:** the Linux tar.gz, downloaded once more, matches `SHA256SUMS.txt`, and its `vansoncraft-cli convert` wrote a two-color drawing as a DST file.

Nobody has tried them on a Windows 10 or 11 desktop, or on another Linux distribution, yet. No embroidery file has been
sewn on a machine, and the Embroidery Options window has passed automated tests only: sew a sample on scrap fabric first.

1. **Check the download** against `SHA256SUMS.txt`:
   - Windows PowerShell: `Get-FileHash <file>`;
   - Linux: `sha256sum -c SHA256SUMS.txt --ignore-missing`.

   Windows SmartScreen may say that the publisher is unknown, because the files are unsigned.
2. **Install:**
   - **MSI:** run it. It installs into `%LOCALAPPDATA%\Programs\VansonCraft` by default ("Only for me"). The commands below assume that folder; use yours if you chose another.
   - **ZIP or tar.gz:** unpack it. The programs are in the unpacked folder, `bin/` for the tar.gz.
3. **Connect your agent.** The MSI's "Connect AI apps" page does it for Claude Desktop, and for Claude Code and Codex when their settings are found. Otherwise, or later, from the installed copy. On Windows:

   ```powershell
   $cli = "$env:LOCALAPPDATA\Programs\VansonCraft\vansoncraft-cli.exe"
   & $cli setup claude-desktop --apply   # Claude Desktop: written for you, with a backup
   & $cli setup claude-code --apply      # Claude Code: through `claude mcp add`, or its settings edited in place
   & $cli setup codex --apply            # Codex: through `codex mcp add`, or its config.toml edited in place
   & $cli doctor                         # checks the install, the engine and each client's entry
   ```

   For the portable ZIP, set `$cli` to `vansoncraft-cli.exe` in the unpacked folder. On Linux, the
   same commands run `bin/vansoncraft-cli` from the unpacked folder.
4. **Draw.** Restart the client, then ask it to draw. The entry `setup` writes starts VansonCraft
   when the agent first needs it (`--launch`, on Windows and Linux), its files confined to
   `Documents/VansonCraft`. When VansonCraft is already open without its control port, its window
   asks whether the agent may control it. With `setup … --no-launch`, and always on macOS, start the app with its control port
   yourself first:

   ```powershell
   & "$env:LOCALAPPDATA\Programs\VansonCraft\vansoncraft.exe" --control 7979
   ```

   On Linux, run `bin/vansoncraft --control 7979` from the unpacked folder. `vansoncraft --help`
   names the MCP server, `vansoncraft-cli mcp`; the desktop app is not one. An agent should read
   [`AGENT_GUIDE.md`](AGENT_GUIDE.md) first (the server serves it as `vansoncraft://guide`).

   To work without a window, use `setup <client> --headless --folder <folder>`: the agent reads and
   writes only in that folder.

The full guide is [`docs/speed/mcp-clients.md`](docs/speed/mcp-clients.md). It covers what an agent
should check before downloading anything, and which clients were tried.
- Claude Code was tried with a real model on Linux, with a development build just before 0.25.0
  (not yet with the release packages).
- Claude Desktop, Codex and the Windows clients have not been tried with a real client yet. The
  release workflow checks the MCP server, `setup` and `doctor` with a scripted client on both
  systems.
- The connection is local (stdio, and 127.0.0.1 for the window). A web chat in the browser
  cannot reach it.

## Why VansonCraft

- **Familiar.** A familiar layout, tools, menus, panels and shortcuts: the Pen, Direct Selection,
  Pathfinder, Smart Guides, Appearance, Swatches, Layers and more. You already know how to use it.
- **Fast.** Multithreaded SIMD rendering off the UI thread. 20,000 shapes render in about 27 ms at
  full retina resolution while the interface stays at 120 fps.
- **Robust.** Exact curve booleans (no "cannot perform operation"), unlimited undo via structural
  sharing, and property-tested file round trips.
- **Open.** A documented native format (`.vansoncraft`, JSON), first-class SVG, PDF (and
  PDF-compatible `.ai`) import and export, PNG/JPEG/WebP export, Export for Screens, and SVGZ,
  templates, GIF, TIFF and BMP on open.
- **Agent-native.** Every menu item, tool gesture, panel and dialog can be driven over a JSON
  control channel and an **MCP server**, so Claude and other agents can draw, edit and export the
  way a person does.
- **Everywhere.** One codebase for the desktop apps and the same UI in the browser.

## Build from source

For developers. To use VansonCraft, download a release instead (above).

For posters and sewing patterns, see [Print a large poster across multiple pages](docs/print-tiling.md).

```sh
git clone https://github.com/vansyson1308/vansoncraft
cd vansoncraft

cargo run --release -p vansoncraft                          # desktop app
cargo run --release -p vansoncraft -- examples/dusk-poster.vansoncraft
cargo run --release -p vansoncraft -- --control 7979        # + JSON control channel
cargo run --release -p vansoncraft-cli -- mcp               # MCP server (stdio)
cargo run --release -p vansoncraft-cli -- run --in examples/ribbons.vansoncraft --export out.pdf   # headless batch
cargo run --release -p vansoncraft-cli -- bench examples/neon-drive.vansoncraft                   # render timing
cargo xtask bundle                                        # dist/VansonCraft.app (macOS)
cd apps/vansoncraft-web && trunk build --release            # web build → dist/web
cargo xtask ci                                            # fmt, clippy, tests, layering, wasm, vendor names
```

For text and custom letter shapes, see [Typography and Custom Lettering](docs/typography-lettering.md).

Japanese fonts can come from the separate font collection [craft-fonts](https://github.com/storytold/craft-fonts),
an optional build input: `CRAFT_FONTS_DIR="$PWD/../craft-fonts" cargo run --release -p vansoncraft` (an absolute path).
Without it, Japanese text uses the installed system fonts. See [`docs/development.md`](docs/development.md#fonts-craft-fonts-optional-build-input).

On machines with two graphics processors, VansonCraft renders on the power-saving (integrated) one by default on
Windows and macOS, and on the one the desktop runs on under Linux. To choose, use **Preferences › Performance ›
Graphics Processor** and restart. If a graphics processor can't show the window, VansonCraft starts again on the
next one. To pick one when starting the app, set `WGPU_POWER_PREF=high` (or `low`), or `WGPU_ADAPTER_NAME` to part of
its name, such as `WGPU_ADAPTER_NAME=nvidia` (see [`docs/development.md`](docs/development.md#desktop-graphics-processor)).

On native Wayland, winit 0.30 does not deliver dropped files. To open an SVG, use File › Open;
to place artwork in the current document, copy and paste the file in a file manager. For file
drag-and-drop, set **Preferences › Performance › Linux Display Server** to **X11 (XWayland)** and restart, or start
the app with `WAYLAND_DISPLAY= vansoncraft`: the window then opens through XWayland, where drops work
(see [`docs/development.md`](docs/development.md#linux-wayland-and-x11)).

On Linux with Wayland, under KDE Plasma 6.3 or later and under GNOME, VansonCraft can't get a drawing tablet's pen
input on native Wayland yet (#491, #2028). When a pen is attached as VansonCraft starts, the window opens through
XWayland, where the pen works as a mouse and the app reads its pressure (#4967; `VANSONCRAFT_NATIVE_WAYLAND=1` keeps
Wayland). For a pen attached later, set the same preference to **X11 (XWayland)** and restart, or start the app with
`WAYLAND_DISPLAY= vansoncraft` (see [`docs/development.md`](docs/development.md#linux-wayland-and-x11)).

### Use it from Claude Code and other agents

With an installed release, `vansoncraft-cli setup` prints or writes the client entry for you (above).
For a build of your own, register the server by hand. Point it at a copy outside `target/`, since a
rebuild replaces that one:

```sh
claude mcp add vansoncraft -- /path/to/vansoncraft-cli mcp
```

To keep an agent to one project's files, give it folders to read and write:

```sh
claude mcp add vansoncraft -- /path/to/vansoncraft-cli mcp --automation-read-root /work/project --automation-write-root /work/project
```

The details are in [`docs/mcp.md`](docs/mcp.md) and [`docs/control-protocol.md`](docs/control-protocol.md); Windows set-up,
Claude Desktop and Codex configuration and prompts in Vietnamese are in [`docs/speed/mcp-clients.md`](docs/speed/mcp-clients.md).

## Status

VansonCraft is under active development. [**ROADMAP.md**](ROADMAP.md) has the stage, the numbers by dimension
and what's next; [`docs/target-app-parity.md`](docs/target-app-parity.md) the full parity assessment and
[`docs/gaps.md`](docs/gaps.md) the ranked list of what's missing.

**Releases:** [0.27.0](https://github.com/vansyson1308/vansoncraft/releases/tag/v0.27.0) (2026-12-30), after [0.26.0](https://github.com/vansyson1308/vansoncraft/releases/tag/v0.26.0) (2026-11-29) and [0.25.0](https://github.com/vansyson1308/vansoncraft/releases/tag/v0.25.0) (2026-11-13), the first; all three are pre-releases for Windows x64 and Linux x86_64 ([Tải và dùng ngay](#tải-và-dùng-ngay)).

**Where we are (2026-10-10, unchanged at the fork): alpha.** About 88% of core menu items, tools, effects and formats exist
(92.5% of menu items do something), feature depth is ~75%, and we estimate ~65% ready for real work for a mainstream illustrator (~62% across all tracked features): everyday
vector illustration is close to usable: drawing and path tools,
Pathfinder and Shape Builder, paint, gradients, appearance and transparency, type with styles, threading and Hebrew/Arabic bidirectional layout, and
files (SVG, PDF and PDF-compatible `.ai` with PDF/X, legacy version 7 `.ai` keeping layers, groups and type, EPS, DXF, EMF/WMF, raster formats, PSD out, PSD/PSB opened with their layers and placed as their merged image, JPEG XL in, Print, Package).
Affinity documents (`.af` from Affinity 3, `.afdesign`, `.afpub` and, by their content, `.afphoto` from Affinity 1 and 2) open
and place natively: layers, groups, artboards and pages, curves and shapes, fills, gradients and strokes, clipping
and masks, text with each paragraph's indents, spacing and leading, tables (as text frames and lines), master
pages, shadows, glows, outlines and overlays, embedded Affinity documents and images, with what didn't come in
(adjustments, blurs, bevels, brushes…) listed in the import warning; a file whose native data can't be read opens as its embedded preview, saying why. VansonCraft
doesn't write Affinity files. Current `.af` validation includes 33 pinned files, native save/reload
and every-board SVG/PDF/PSD export, with fixes for Affinity 3 artboards, source-backed JPEGs and text runs.
[Scope and limits](crates/affinity/README.md); [source audit and remaining gaps](docs/affinity-validation.md).
The interface
speaks English, German, Japanese, Korean, Vietnamese, Traditional and Simplified Chinese, Spanish, French, Hungarian, Italian, Polish, Brazilian Portuguese, Russian, Swedish, Ukrainian, Finnish, Bulgarian, Greek, Czech, Georgian and Catalan;
[localization-parity.md](docs/localization-parity.md) has the details.
The scores are self-assessed from our code against public documentation;
[target-app-parity.md](docs/target-app-parity.md#how-this-was-measured-2026-10-10) explains how far to trust them.

**What's missing:**
- reliable exchange of .ai files (layer structure in real files; the editing copy a save writes keeps live effects only on paths, compound paths and groups that qualify (at most a fill and a stroke, a non-zero fill rule when filled, no large canvas) and whose appearance and effects the art-style writer supports (see [docs/file-format-parity.md](docs/file-format-parity.md)), leaves out other objects' effects other than geometry effects, and writes live objects as their art);
- an interaction-fidelity pass covering every tool's modifiers and small behaviours;
- 3D and Materials beyond the initial live Revolve (Extrude & Bevel, Inflate, Rotate, materials);
- filter thumbnails and a preview area inside the Effect Gallery (the gallery itself and all 57 Photoshop-style raster filters, approximated, are in);
- CJK composition for vertical type (vertical type itself has initial support, with a Japanese interface);
- scripting, and the rest of Variables (image and graph kinds, dataset import);
- generative AI features.

**Where we're going:** next is the interaction-fidelity pass, `.ai` files from real users and start-up stability,
alongside the raster-effects package; then type, recent additions and 3D. The ranked list is in
[`docs/gaps.md`](docs/gaps.md).

**Workspace:** `crates/{geom, color, doc, pathops, text, effects, three-d, trace, brush, render, svg, pdf, eps, cad, metafile, format, tools, engine, ui-egui, mcp, testkit}`
and `apps/{vansoncraft, vansoncraft-cli, vansoncraft-web}`. The egui frontend is its own crate, so
the UI can be swapped without touching the engine.

Agent and contributor rules (clean-room, the asset policy, no panics in shipped code, quality gates) are in
[`AGENTS.md`](AGENTS.md); [`docs/development.md`](docs/development.md#robustness-vansoncraft-never-crashes)
explains how VansonCraft avoids crashing, and [`docs/releasing.md`](docs/releasing.md) how releases are built
and what the first one needs. Every bundled asset is listed with its licence in [`ASSETS.md`](ASSETS.md).

## Downloads

Releases are on [GitHub Releases](https://github.com/vansyson1308/vansoncraft/releases), the only
place the in-app updater looks. The newest is
[0.27.0](https://github.com/vansyson1308/vansoncraft/releases/tag/v0.27.0), after
[0.26.0](https://github.com/vansyson1308/vansoncraft/releases/tag/v0.26.0): both are pre-releases for
Windows x64 (MSI, portable ZIP) and Linux x86_64 (tar.gz, AppImage), unsigned.
- Their notes list each file's SHA-256 and what was checked before it was published.
- A pre-release is not the repository's "latest", so link to it by its version.
- The in-app updater does not offer it.

The release workflow, `.github/workflows/release.yml`, builds every package from one commit of
`main`. It checks them on fresh runners and publishes them only when every check passed;
[`docs/releasing.md`](docs/releasing.md) describes it.

The packaging scripts in [`packaging/`](packaging) also build a DMG for macOS, Flatpak, deb and rpm
packages for Linux, a FreeBSD tarball and the web build. These have no release job yet.

## License and credits

VansonCraft is dual-licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option.
Copyright (c) 2026 vansyson1308.

VansonCraft is based on VectorCraft by the ArtCraft team, forked at version 0.24.1 in November 2026
and developed independently since; VectorCraft's copyright notice stays in [`LICENSE-MIT`](LICENSE-MIT)
and [`NOTICE`](NOTICE), as its licences require. The ArtCraft team does not make, sponsor or endorse
VansonCraft, and VansonCraft carries none of their trademarks.

Bundled fonts, icons, images and other assets keep their own open licenses; each one is listed
with its author, source and license in [ASSETS.md](ASSETS.md). Builds made with the optional
[craft-fonts](https://github.com/storytold/craft-fonts/blob/main/ATTRIBUTION.md) input also embed its
fonts (SIL Open Font License 1.1).

The app icon (a V drawn as a path, with one Bézier handle, on deep teal `#123c46`) is original
artwork made for VansonCraft; its palette and files are in [`assets/app-icon/`](assets/app-icon/README.md).

Maintained by [@vansyson1308](https://github.com/vansyson1308). Issues and suggestions are welcome on
[GitHub](https://github.com/vansyson1308/vansoncraft/issues).
