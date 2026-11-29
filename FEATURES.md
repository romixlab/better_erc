# better_erc features and roadmap

The single source of truth for what the better_erc code does and what is planned. The checks themselves (what to
catch, with severity) are specified in the check catalogue, [docs/checks.md](docs/checks.md), with IDs like
`I2C-3` or `PIN-1`; this file tracks which of them run and everything around them: importers, the netlist model,
analysis, reports, views and the app.

Last full review: 5 Oct 2026 (commit `9952563`, last code change 24 Apr 2025). Statuses come from reading the code,
not from running it. Imported from the Notion tracker (exported 1 Oct 2026).

## How to use this file

- **Status**: ✅ done · 🚧 partial (the note says what is missing) · 🐛 known bugs · ⬜ stub (exists, does nothing
  useful yet) · 📋 planned · 💡 idea · ⛔ blocked · 🔍 needs a check
- **IDs** (`IMP-3`, `RPT-7`) are stable: never renumber or reuse. New items take the next free number of their area.
  Use them in commit messages, CHANGELOG entries and `TODO(NET-5)` comments. Check catalogue IDs (`I2C-3`) are used
  as they are, they don't get a second ID here.
- Each area lists what works first, then open items by priority. When finishing work, mark the item ✅ with a
  pointer (module, tab) in the same commit.

## Crates

- `erc_model`: the board model of the rewrite: arenas of parts, pins, nets, sheets, the layout; facts with
  provenance; the importer trait; the canonical dump ([docs/model.md](docs/model.md))
- `erc_kicad`: KiCad 8, 9 and 10 read by us: s-expression reader, schematic hierarchy with KiCad's connectivity,
  project file, board, the KiCad netlist as the oracle
- `erc_analysis`: analyses over the board model: part classes, values, graph queries, the power structure, the I2C
  bus recogniser, packages from footprints
- `erc_checks`: the check engine and the checks, one file per catalogue id; findings, not-run reports, the report
  as JSON and text, the embedded catalogue ([docs/engine.md](docs/engine.md))
- `erc_import`: the importer registry, and the Altium, OrCAD and PnP importers into the board model
  ([docs/model.md](docs/model.md))
- `erc_parts`: part data: the parts snapshot (`parts.lock.toml`) the checks read, the part sources a refresh asks
- `erc_levels`: the signal-level database: logic families, buses and differential standards with their levels,
  each value with the document it was read from ([docs/signal-levels.md](docs/signal-levels.md))
- `erc_step`: STEP models read with the truck crates (from the vhrdtech fork): parts placed by the assembly tree,
  in mm, with colours; faces with triangles and their exact surface, edges with their curve; measurements on them.
  No egui, no KiCad
- `better_erc`: the library: the crates above re-exported, the run entry and report types at the top, `diff`
  (`TOOL-6`)
- `better_erc_app`: egui/eframe desktop app (`egui_tiles` tabs), binary `better_erc`
- `berc`: command line tool (`check`, `explain`, `checks list`, `diff --pnp`, `probe-access`, `textconv`)
- The first crates, `ecad_file_format` (netlist model and readers), `erc_core` (`PcbAssembly`, analysis and checks)
  and `ecad_compare` (PnP compare), were removed in 0.4 once all they did ran on the crates above
- `test_schematics`: KiCad test schematics, one per check, with a netlist generator (`generate_netlists`)

## Import (`IMP`)

- ✅ `IMP-1` KiCad netlist from KiCad 8, 9 and 10, incl. pin types, net classes, units and their names; a test per
  version · `erc_kicad/src/netlist.rs`, `erc_kicad/tests/fixtures/netlist/kicad_versions`, `tests/netlist.rs`
- ✅ `IMP-2` KiCad schematic → netlist through kicad-cli, cached per file · `test_schematics/generate_netlists`
- ✅ `IMP-3` OrCAD netlist: nets, components, library parts; in the board model: pstxnet, pstxprt and pstchip found
  beside each other, sections as units with their letters, pages as sheets, pin types with the pstchip properties
  that gave them · `erc_import/src/orcad`
- ✅ `IMP-4` Altium: EDIF netlist + WireList (for pin types) combined; in the board model: either file as the main one,
  symbols, sheets, part properties, nets, pin names and types with both files as sources (the WireList's type wins)
  · `erc_import/src/altium`
- ✅ `IMP-5` PnP CSV from KiCad, Altium and Allegro; in the board model as a layout of footprints (position, rotation,
  side, value, package, the other columns as fields), mm, mil or inch · `erc_import/src/pnp.rs`
- ✅ `IMP-6` Passive values (Ω with milli/micro, k, M, G; F, H, V, A, Hz, W) with notation warnings; the whole field
  read (`Value::read`: tolerance, ratings like `50V` and `1/4W`, dielectric, a ferrite's `@100MHz`); E-series E3..E192
  (`ESeries`: membership, nearest value); the unit from the part class (`Values`) · `erc_model/src/value.rs`,
  `erc_analysis/src/value.rs`
- ✅ `IMP-7` Import tab in the app: any design the importer registry reads (a file or a directory), and the KiCad
  schematic, Altium (EDIF + WireList) and OrCAD (three files) pickers, all loading; each design's report below:
  findings with id, severity, subjects, facts and the catalogue explanation, not-run checks with their hints, notes ·
  `better_erc_app/src/tabs/pcb_data_import.rs`, `Project::open_files`
- 📋 `IMP-8` OrCAD: one BOM per variant
- 📋 `IMP-9` Pinmux import from Excel
- 📋 `IMP-10` Xilinx bank info from pin names or Xilinx ASCII pin files
- 💡 `IMP-11` Watch the netlist file and reload on change
- ✅ `IMP-12` KiCad 9 and 10 netlists load (a fixture per KiCad version, `erc_kicad/tests/fixtures/netlist/kicad_versions`,
  `just netlist-fixtures`); the tests run on test schematics in `test_schematics` instead of project files that only
  existed on one PC
- ✅ `IMP-13` KiCad schematic hierarchy read by us (KiCad 8, 9, 10) into the board model: sheet instances, parts with
  units, fields, flags and KiCad 10 variants, pin instances, labels, no-connects, and connectivity by KiCad's rules
  (label scopes, power symbols global and KiCad 10 local, sheet pins, vector and group buses, bus entries and aliases,
  hidden power pins, junctions; the 8 vs 9/10 junction and label-on-crossing rules by `ImportOptions::kicad_version`);
  the KiCad netlist importer on the same `Importer` trait as the oracle. Differential test against kicad-cli's netlist
  (nets as pin sets, names and net classes): fixtures with KiCad 8, 9 and 10 netlists, the test schematics, and every
  `~/git/hw` board when present · `erc_kicad/src/{sch,netlist.rs,project.rs}`, `erc_kicad/tests/differential.rs`
- ✅ `IMP-14` KiCad project and board files into the model: `.kicad_pro` (net classes, patterns and assignments, text
  variables, variants, ERC and DRC severities and exclusions, design rules, bus aliases) and `.kicad_pcb` (layers,
  stackup, setup, footprints with fields, attributes, their pads in file order, courtyard, silk and fab graphics, tracks, vias, zones and
  rule areas, outline, texts), footprints linked to the schematic parts by KiCad's schematic UUID path (designator as the fallback, a `Conflict` note where they disagree), pads to nets by name · `erc_kicad/src/{pro,pcb}.rs`
- ✅ `IMP-15` One importer registry: the importer for a file picked by its name and contents (KiCad project,
  schematic, board, KiCad netlist, Altium, OrCAD, PnP), a directory scanned for what can be imported, one cargo
  feature per importer; every import gives notes for what it read past and never panics on broken input (a test on
  truncated and garbled fixtures), and a golden dump per fixture · `erc_import/src/lib.rs`, `erc_import/tests`
- ✅ `IMP-17` KiCad library footprints (`.kicad_mod`, KiCad 8, 9, 10) into the board model's footprint and pad types,
  in the footprint's own frame (`LocalFootprint`): pads of every shape with roundrect and chamfer ratios, chamfered
  corners, trapezoid deltas, oval drills and drill offsets, custom pad primitives, anchor and clearance shape, mask,
  paste, clearance and thermal settings, padstacks as text; graphics per layer, zones and keepouts, footprint
  settings and attributes. A board footprint comes back to its own frame with `Layout::local_footprint` (position,
  rotation and flip undone, layers swapped back, KiCad's `F&B.Cu` for `*.Cu`), so a board copy equals its library
  file: a board KiCad 10 saved with test footprints placed on both sides, flipped both ways, at right and odd angles
  (`just footprint-fixture`) · `erc_kicad/src/footprint.rs`, `erc_model/src/footprint.rs`, `erc_kicad/tests/footprint.rs`
- ✅ `IMP-18` KiCad library tables, one module for symbols and footprints: the project's `sym-lib-table` / `fp-lib-table` before the user's global one (KiCad's configuration directory of the newest version, `$KICAD_CONFIG_HOME` first), nested tables (`(type "Table")`) read in place, disabled libraries skipped, `${VAR}` from the environment, `kicad_common.json`, `KIPRJMOD` and an installed KiCad's stock libraries (`KICAD9_FOOTPRINT_DIR`, ...). `Lib:Name` resolves to a library symbol's fields (`.kicad_sym`, `.kicad_symdir`) or a parsed library footprint (`.pretty/Name.kicad_mod`, `IMP-17`), with a typed error for every way the lookup fails · `erc_kicad/src/libtable.rs`, `erc_kicad/tests/libtable.rs`
- 🚧 `IMP-19` KiCad files written back, formatting-preserving: a file is parsed into a tree that knows each expression's byte range, and only the changed ranges are written, so a file read and written unchanged is the same bytes and a change is one diff hunk (`erc_kicad::edit`). Done: a symbol's property set or inserted in a `.kicad_sym`, a `.kicad_symdir` file and a schematic's `lib_symbols` (`symlib::set_property`), or removed with the line it stood on (`symlib::remove_property`), a new property hidden after the symbol's own ones in the layout of the file's KiCad version (8 and 9, or 10), files older than KiCad 8 refused; KiCad as the oracle (kicad-cli saving commutes with the edit), every file of `~/git/kicad-library` and `~/git/hw` round-tripped where they are there. Next: the rest of the writer for the uses of the full plan (courtyard fix `LAY-3`, variant back-import `BOM-13`, `berc fix`, `berc fmt`) · `erc_kicad/src/edit.rs`, `erc_kicad/src/symlib.rs`, `erc_kicad/tests/write.rs`
- ✅ `IMP-21` A footprint's `(model ...)` entries, in `.kicad_mod` and `.kicad_pcb`: path, `offset`, `scale` and
  `rotate` (each `(xyz ...)`), `hide` (bare or `(hide yes/no)`) and `opacity`, KiCad's defaults when a field is
  left out · `erc_model::layout::ModelEntry`, `erc_kicad/src/pcb.rs`. The path resolved: `${VAR}` through
  `erc_kicad::model3d::resolve` (the same chain as `IMP-18`'s `KicadVars`: the process environment, then
  `kicad_common.json`'s `environment.vars` and `KIPRJMOD`, then a stock KiCad's `KICADn_3DMODEL_DIR`; `VHRD_3DMODEL_DIR`
  is ours, `~/sync/hw_tracking/vhrd-packages3D`), a relative result against the project directory, a missing `.wrl`
  trying `.step` and `.stp` beside it; each result says which variables resolved it or why it did not
  (`ModelPath::Found`/`UnknownVar`/`NotFound`) · `erc_kicad/src/model3d.rs`. Used by `berc fp model` (`TOOL-12`)
- 🚧 `IMP-16` Schematic PDFs as a netlist source. Done: Altium Smart PDFs (stage 1): sheets, parts with their units,
  pins and nets from the bookmarks (`Provenance::Pdf`, `PdfConfidence::Bookmarks`, design rank), nets joined across
  sheets by power names and same-named ports, labels with their search-word position, part properties from the
  popup scripts bound by position (`PdfConfidence::Position`: findings on them are estimates), read with
  `hayro-syntax` under bounds on every walk, scripts read as text and never run, owner-password files read; the
  Xyloni against its hand-made netlist, the internal set of Altium PDFs, hostile files; `berc check board.pdf`,
  `berc diff --nets` against an Altium export. Missing: Allegro Design Publisher PDFs (stage 2: connectivity from the
  drawing, `PdfConfidence::Geometry`), popups of llPDFLib files (bound by drawn designator text), the differential
  on a real board with both a Smart PDF and its EDIF/WireList · `erc_import/src/pdf`, `erc_import/tests/pdf.rs`,
  docs/model.md "The PDF importer"
- ✅ `IMP-20` STEP models (AP203, AP214, AP242 B-rep) into parts, faces and edges in mm (`erc_step`): units (SI
  prefixes, inch and other conversion units, the angle unit), the assembly tree with its transforms (products and
  occurrences, `MAPPED_ITEM`, a part once per use), `STYLED_ITEM` colours on solids, shells and faces; each face's
  exact surface (plane, cylinder, cone, sphere, torus, freeform) and each edge's curve (line, circle) with the faces
  it joins, triangles wound out of the solid; `measure`: plane to plane and to a point, diameters, axis to axis,
  edge length, point to point, angle. Robust on real vendor files: `$` names and unsorted complex entities fixed
  before parsing, degenerate tori, pcurves and splines truck cannot convert drawn from their 3D curve or straight
  (a warning), a grid search where truck's parameter search fails, a mesh outside its face's edges dropped, a panic
  costs one face, a time budget; every loss a warning with its entity id. All 235 models of the VHRD library and
  the KiCad models the hw boards use read without a panic (73,418 of 73,456 faces meshed) · `erc_step`,
  `erc_step/tests/synthetic.rs`, `erc_step/tests/extended.rs` (`BERC_STEP_DIR`)

## Netlist model and analysis (`NET`)

- ✅ `NET-1` One model for every importer: first the `Netlist` of `ecad_file_format`, now the board model (`NET-17`)
- ✅ `NET-2` Graph queries: nets of parts, parts on nets, parts connected, chains of parts between two nets ·
  `erc_analysis/src/graph.rs`
- ✅ `NET-3` Analysis results per board: first `PcbAssembly`, now the engine's context (`Ctx`, built lazily) and the
  run entry `Project`; `find_part_chains` is `graph::part_chains` · `erc_checks/src/{ctx,project}.rs`
- ✅ `NET-4` I2C bus finder: direct and common segments, connected parts, voltage translators · `erc_analysis/src/i2c.rs`.
  On the parts a variant fits (`I2cBuses::on`); segments tied by resistors, ferrites, net ties and jumpers; discrete
  translators (a BSS138 pair) with their gate nets; isolators split a bus like translators; pull-ups per segment.
  Buses are still found by net names; pin roles come with `NET-7` · test schematics `i2c-18_discrete_translator`,
  `i2c-18_isolated_segment`
- 🚧 `NET-5` Power structure, first layer: rails and grounds by the power name grammar (`+3V3`, `VDD_1V8`, `-5V`,
  `5V0_NEG`, `VBUS`, `VBAT`, `+V...`, `GND_ISO`; strict mode only `+xVy`), power symbols and power pins as the second
  signal, the project file as the third (`NetSource` hook); rail kinds (supply, USB, battery, analog, reference);
  voltage from the name as a derived fact with its rule (sign from a `NEG` marker); ground groups joined through net
  ties, 0 Ω and ferrites, and the links between them · `erc_analysis/src/power.rs`, `test_schematics/analyses/power`.
  Feeds (`erc_analysis/src/feed.rs`): the source pins of each net (regulator and load-switch outputs by pin type or
  `OUT`/`VOUT` name, a regulator's switching node, power-output pins, connector and battery pins) and the two-terminal
  links that carry power (ferrite, inductor, fuse, resistor with its value, diode anode to cathode only, switch, jumper,
  net tie, a transistor's D-S or C-E), with `reach` and `fed_by` over them (RAIL, PIN checks).
  Missing: enables and the power tree with voltages per source, power states (`NET-8`)
- 🚧 `NET-6` Switching nodes finder: the net between an IC and an inductor that is no ground or rail, by part class;
  switching nodes are no rails · `erc_analysis/src/power.rs`. Missing: the regulator's SW pin by pin role (`NET-7`)
- 📋 `NET-7` Pin model: digital/analog/power in, out, bidir, open drain; pulls; thresholds vs bank voltage; source
  and sink current per pin and bank; quiescent current per mode
- 📋 `NET-8` Power states: which rails are on in each state, which parts are powered
- 📋 `NET-9` MCU IOs treated as tristate by default (needed by `IO-4`), with `default_gpio_state` override
- 📋 `NET-10` Follow a signal through resistors, translators, isolators, capacitors, FETs
- 📋 `NET-11` I2C addresses from straps (needs `NET-7`)
- 📋 `NET-12` MCU alternate functions from SVD / stm32-data (needed by `MUX-2`)
- 📋 `NET-13` Multi-board: several netlists joined through connectors
- 📋 `NET-14` Standard plug-in cards for multi-board (M.2 device, DP cable...)
- 💡 `NET-15` Select a piece of schematic and simulate it
- ✅ `NET-16` Drop lexpr / serde-lexpr (pinned to an upstream commit of Aug 2024): KiCad files are read by our own
  s-expression reader, `erc_kicad::sexpr`; lexpr left with `ecad_file_format`
- 🚧 `NET-17` Board model (`erc_model`): arena-indexed design of boards, sheets, symbols, parts, pin instances, nets,
  labels, variants, net classes, project settings and the layout; every attribute a `Fact` with provenance, rank, time
  and note (highest rank wins, newest on a tie, disagreements listed); typed `Value`; the `Importer` trait; the
  canonical dump (one sorted fact per line, read back losslessly) as the golden format of importer tests; `netcmp`.
  Docs: [docs/model.md](docs/model.md). Missing: pin roles and the analyses on top (stage 1+)
- ✅ `NET-19` Part classes: the full enum of architecture §1.3 with kinds (diode, BJT polarity, MOSFET channel,
  connector, switch, regulator, translator, memory, transceiver, logic family, fuse), each a fact with the rule that
  decided it: a `ClassSource` (the part database by MPN, `CFG-5`, plugs in here), the library symbol, description and
  keywords, net-tie pad groups, the designator prefix as an assumption; coverage per board for `Need::PartClasses`;
  motors and solenoids (valves) as inductive loads (`Motor` library, `M` designator, description) ·
  `erc_model/src/class.rs`, `erc_analysis/src/class.rs`, `test_schematics/analyses/parts`
- ✅ `NET-20` Variant views: a board as a variant mounts it (`View`: DNP, BOM flags and field overrides applied); the
  analyses and checks read the view, `Need::Variant` · `erc_model/src/view.rs`
- ✅ `NET-21` Drawing facts: labels with their scope (local, global, hierarchical, power, local power, directive), sheet
  pins matched to hierarchical labels, no-connect flags, dangling labels, flags on connected pins, as queryable facts
  for the WIRE, NAME and SHORT checks; `Need::Drawing` · `erc_analysis/src/drawing.rs`, `test_schematics/analyses/drawing`
- 🚧 `NET-22` Pin functions by name and probe access: what a pin name states (`SWDIO`, `PA13/JTMS-SWDIO`, `~{RESET}`,
  `USART1_TX`, `SPI2_MISO`, `EN`, `nINT`, `PGOOD`, with the peripheral instance), the name layer of pin roles (`NET-7`);
  test points and connector pins on a net or one series resistor, ferrite, tie or jumper away, nets joined by 0 Ω;
  power-input pins on a net and capacitors from it to a ground · `erc_analysis/src/{pin_name,access,supply}.rs`.
  Missing: pins named by their port only (`PA13`) need alternate functions (`NET-12`)
- ✅ `NET-18` Each net's effective net class as KiCad resolves it (directive labels, project patterns as anchored regex
  or wildcard, priority order, `Default` filling unset rules), equal to kicad-cli's netlist classes · `erc_kicad/src/netclass.rs`
- 📋 `NET-23` Passive roles: what each resistor, capacitor, inductor and bead is for, as facts with provenance: from the
  function of the pin it hangs on (current set, soft-start, timing, noise reduction, crystal, bootstrap, compensation),
  from topology patterns (integrator, coupling, snubber, regulator input and output capacitor, power inductor, rail
  filter, shunt, divider, battery-direct, mains and barrier capacitors), from net classes, directive labels and the
  project; pattern-only roles are estimates. The PAS checks key on them
- 📋 `NET-24` Passive technology per part: technology (MLCC class and dielectric, wet aluminium, polymer, tantalum, film,
  thick or thin film, foil, wirewound, core material and shielding) and the passive parameter vocabulary (leakage, ESR,
  ripple, lifetime, TCR, VCR, pulse, anti-sulfur, termination, safety class, Isat with its definition, Irms with its
  rise, SRF) resolved as facts from the lab's part store, the MPN's series (`CFG-7`), the symbol's fields, the
  description and the footprint (`Assumed`); a constrained role without technology data is not run, never a pass
- 📋 `NET-25` Chains: the paths a quantity travels through the board's parts as ordered stages (signal paths from `NET-10`,
  the power tree from `NET-5`, reference outputs to reference inputs, clock sources through PLLs and buffers to clock
  inputs), each stage a part with its input and output pins and gain, for the board-wide grade checks (`ANA-24`, `ANA-25`)
- ✅ `NET-26` Drawing geometry: what the sheet looks like, beyond `NET-21`'s labels and flags: paper size and title
  block per sheet (title, date, revision, comments, text variables resolved), wires, buses and junctions with their
  ends, label and sheet pin angles, the position, angle, size, visibility and justification of every symbol field,
  free text, text boxes, tables, groups and graphic lines with their font weight, stroke and colour, hand-set colours, sheet symbol boxes with their pin sides, and library symbol body extents with each drawn primitive
  and pin sides, so a placed symbol's outline and which way its pins face are known. Text boxes from KiCad's stroke font, compared
  with `kicad-cli sch export svg`. Colour themes are not read yet. The `DRAW` checks read it
  ([docs/drawing-guide.md](docs/drawing-guide.md)) · `erc_model/src/geometry.rs`, `erc_kicad/src/sch/{geom,font}.rs`

- ✅ `NET-27` Signal-level database: what each logic family, bus and differential standard defines (supply range,
  VIH/VIL, VOH/VOL with their test currents, input currents, hysteresis, differential VOD/VOS/VTH/VIC, termination,
  temperature), one table per standard and supply variant, each value with its source document in the technical
  library (section, table, page) and `verified` only when read there; a typed loader with a validator (sources,
  min <= typ <= max at the supply corners, VIL < VIH, VOL < VOH, units per parameter) · `erc_levels/data/signal_levels.toml`,
  `erc_levels/src`, [docs/signal-levels.md](docs/signal-levels.md)

## Checks and diagnostics (`DIAG`)

Checks are named by their catalogue ID. Only the ones with code are listed; everything else in the catalogue is
planned, except the drawing style checks (`DRAW`), listed below as planned since the category was opened.

Every catalogue check carries an implementation tier (`impl:` in [docs/checks.md](docs/checks.md), explained in each
detail page): `easy` runs on the netlist alone, `mid` needs part data or a project setting first, `hard` needs analysis
the code lacks, `judgement` is not a rule. Counts on 23 Oct 2026:

| category | easy | mid | hard | judgement | total |
|---|---|---|---|---|---|
| `PIN` | 3 | 13 | 1 | · | 17 |
| `RAIL` | 4 | 20 | 2 | · | 26 |
| `DEC` | 7 | 6 | · | · | 13 |
| `SEQ` | 1 | 3 | 3 | 2 | 9 |
| `GND` | 2 | 5 | · | · | 7 |
| `DRV` | 7 | 12 | 1 | · | 20 |
| `BAT` | · | 6 | · | 1 | 7 |
| `SHORT` | 9 | 3 | · | · | 12 |
| `WIRE` | 5 | 12 | · | · | 17 |
| `BKF` | · | 2 | 9 | 1 | 12 |
| `LEAK` | 1 | 4 | 2 | · | 7 |
| `LVL` | 3 | 11 | 1 | · | 15 |
| `IO` | 8 | 7 | 3 | · | 18 |
| `LOGIC` | 3 | 2 | 1 | 2 | 8 |
| `MUX` | 1 | 6 | · | 1 | 8 |
| `BOOT` | · | 8 | 2 | · | 10 |
| `CLK` | 7 | 12 | · | · | 19 |
| `I2C` | 8 | 11 | 2 | 1 | 22 |
| `SER` | 1 | 21 | 1 | 1 | 24 |
| `ETH` | 1 | 9 | 4 | · | 14 |
| `MEM` | 4 | 6 | 2 | · | 12 |
| `HS` | 4 | 10 | 2 | · | 16 |
| `RF` | · | 8 | 1 | · | 9 |
| `USB` | 6 | 11 | 2 | · | 19 |
| `CONN` | 6 | 11 | 2 | 1 | 20 |
| `ANA` | 8 | 11 | 5 | 1 | 25 |
| `RATE` | · | 29 | 2 | · | 31 |
| `PAS` | · | 38 | 3 | · | 41 |
| `ERR` | · | 1 | · | · | 1 |
| `DBG` | 12 | 8 | 1 | 3 | 24 |
| `TEST` | 4 | 1 | 2 | · | 7 |
| `BOM` | 11 | 6 | · | 2 | 19 |
| `NAME` | 10 | 3 | · | · | 13 |
| `LIB` | 3 | 12 | 2 | 1 | 18 |
| `DRAW` | · | 30 | 4 | 4 | 38 |
| `LAY` | · | 9 | 14 | 2 | 25 |
| **all** | **139** | **367** | **74** | **23** | **603** |

The checks run in `erc_checks` ([docs/engine.md](docs/engine.md)), one file per check under
`erc_checks/src/<category>/`, each with its unit test and a test schematic with expectations
(`test_schematics/sources/<id>_<slug>.kicad_sch` and `.expect.toml`).

- ✅ `I2C-1` No pull-ups on a direct bus segment · `i2c/i2c_1.rs`, schematic `i2c-1_no_pull_ups`
- ✅ `I2C-2` Redundant pull-ups: besides the pair on one bus, and several pairs on one segment · `i2c/i2c_2.rs`,
  `i2c-2_multiple_pull_ups`, `i2c-7_segments`
- ✅ `I2C-3` Pull-up through series resistors to nowhere · `i2c/i2c_3.rs`, `i2c-1_no_pull_ups`
- ✅ `I2C-7` Series tie resistor too high (`max_tie` = 100 Ω) · `i2c/i2c_7.rs`, `i2c-7_segments`
- ✅ `I2C-9` Pull-up outside the 2.2k-10k window (its ends inside), or not readable · `i2c/i2c_9.rs`, `i2c-9_non_standard_pull_ups`
- ✅ `I2C-10` SCL and SDA pull-ups differ · `i2c/i2c_10.rs`, `i2c-10_non_equal_pull_ups`
- ✅ `I2C-4` Pull-up pair whose far end is no rail (an enable GPIO), or a rail by name alone holding only resistors
  that no source reaches (`3V3` for `+3V3`); a far end with nothing else is `I2C-3`'s · `i2c/i2c_4.rs`,
  `i2c-4_pull_up_to_signal`
- ✅ `I2C-18` Segment behind a translator, bus buffer, isolator or discrete translator with no pull-ups of its own
  (folds `I2C-1` in) · `i2c/i2c_18.rs`, `i2c-18_discrete_translator`, `i2c-18_isolated_segment`. Missing: muxes
  (PCA9548) are not recognised as splitting the bus
- ✅ `BOM-5` Placeholder values (`?`, `??k`, `TBD`, `TODO`, `calc`) · `bom/bom_5.rs`, `bom-10_values`
- ✅ `BOM-6` Placeholder value on a fitted part (folds `BOM-5` in) · `bom/bom_6.rs`, `bom-10_values`
- ✅ `BOM-9` Part without a value · `bom/bom_9.rs`, `bom-10_values`
- ✅ `BOM-10` Resistor, capacitor or inductor value that doesn't read, has odd notation or is in no E series (with the
  nearest E24 and E96 values) · `bom/bom_10.rs`, `bom-10_values`
- ✅ `BOM-1` Resistor or capacitor values one step apart in the smallest series that has both · `bom/bom_1.rs`,
  `bom-1_values_a_step_apart` (the role filter waits for `NET-7`)
- ✅ `BOM-3` Assembly mixes: minority mount type, case size, connector family, board side · `bom/bom_3.rs`,
  `erc_analysis/src/package.rs`, `bom-3_assembly_mix`
- ✅ `BOM-4` Identical resistors on one part's pins, to a shared net or in series: array candidates · `bom/bom_4.rs`,
  `bom-4_resistor_arrays`
- ✅ `BOM-8` LED turned round: anode only to ground, cathode only to a rail · `bom/bom_8.rs`, `bom-8_led_polarity`
  (a cathode toward a high-side driver waits for `NET-7`)
- ✅ `BOM-11` One value in two packages · `bom/bom_11.rs`, `bom-11_packages`
- ✅ `BOM-14` Fitted part without an MPN · `bom/bom_14.rs`, `bom-14_mpn` (field names configurable with `CFG-2`)
- ✅ `BOM-17` One MPN with different values · `bom/bom_17.rs`, `bom-17_mpn_values`
- ✅ `BOM-12` Each MPN of a fitted R, C, L from the parts snapshot against the part's `Value` (within the MPN's
  tolerance) and `Tolerance`; display fields `Voltage`, `Power`, `Dielectric` (or the project's `DEFAULT_*` text
  variable) must state the worst over the MPNs, a rating as is or rounded half up to the precision written and at
  most `drawing.fields.rating_rounding_max` apart (1 %: `63mW` states 62.5 mW), the finding names the value to write
  (`CFG-9`) · `bom/bom_12.rs`, `component/`, `bom-12_mpn_vs_fields`
- ✅ `BOM-20` MPN on the board but not in the parts snapshot (`CFG-9`) · `bom/bom_20.rs`, `bom-20_parts_lock`
- ✅ `BOM-21` MPN whose maker is not settled: several parts and no `MfgN` (the makers named), an `MfgN` without a part
  of the MPN, or a maker the source does not know (`CFG-9`) · `bom/bom_21.rs`, `bom-21_mpn_makers`
- ✅ `BOM-22` Maker field (`MfgN`) without its MPN field · `bom/bom_22.rs`, `bom-21_mpn_makers`
- ✅ `LIB-3` MOSFET pins not named G, D, S · `lib/lib_3.rs`, `lib-3_mosfet_pin_names`
- ✅ `LIB-6` `Package` (or `DEFAULT_R_PACKAGE`, `DEFAULT_C_PACKAGE`) against the footprint's chip case, and each
  MPN's case from the parts snapshot against it (`CFG-9`) · `lib/lib_6.rs`, `lib-6_package_vs_footprint`. Missing:
  packages other than chip cases (SOD-123 against SOD-323) where the footprint names no case
- ✅ `RATE-1`, `RATE-2`, `RATE-9`, `RATE-15` Each MPN's rated voltage, power or saturation current against `k` times
  the working voltage (`Vworking`, else the part's two nets), dissipation (`Pworking`, else V²/R) or `Ipeak`, `k` from
  `[derating]` by technology; `Vreq_min` and `Preq_min` state the rating needed instead (`CFG-2`, `CFG-9`) · `rate/`,
  `rate-1_capacitor_voltage`, `rate-2_resistor_power`, `rate-9_resistor_voltage`, `rate-15_inductor_saturation`.
  Missing: the converter's peak current for `RATE-15`
  (`RPT-3`), diodes and MOSFETs (`RATE-13`, `RATE-4`: no fact keys yet)
- ✅ `DEC-1` Rail feeding power pins with no capacitor to a ground · `dec/dec_1.rs`, `dec-1_no_decoupling`
- ✅ `DEC-4` Ferrite in series between two rails, with the LC resonance against the capacitance behind it (bead
  inductance `bead_inductance` = 1 µH assumed until part data, so an estimate) · `dec/dec_4.rs`, `dec-4_ferrite_beads`
- ✅ `DEC-7` Fewer capacitors of ≤ 1 µF (`max_decoupling`) than power pins: a rail's small capacitors handed out per
  pin, parts with the fewest pins first · `dec/dec_7.rs`, `dec-7_caps_per_pin`
- ✅ `DEC-8` Capacitors only on the source side of a series ferrite, inductor or resistor between two rails ·
  `dec/dec_8.rs`, `dec-8_source_side_caps`
- ✅ `DEC-10` A net of power pins and capacitors to ground only: nothing brings power in · `dec/dec_10.rs`,
  `dec-10_unsourced_bypass`
- ✅ `DEC-11` Ceramics on one rail ≥ 10× apart (`max_ratio`) with no value in between · `dec/dec_11.rs`,
  `dec-11_decade_apart`
- ✅ `DEC-12` Polarized capacitor with `+` on the lower voltage (pins by name, else 1 = `+`) · `dec/dec_12.rs`,
  `dec-12_reversed_polarized`
- ✅ `DBG-1` MCU, SoC or FPGA whose SWD (or JTAG) pins by name reach no connector or test point, directly or through a
  series part, or no ground does · `dbg/dbg_1.rs`, `dbg-1_swd_not_connected`
- ✅ `DBG-2` SWD/JTAG pins on the same net as a connector pin: no series resistor · `dbg/dbg_2.rs`,
  `dbg-2_swd_series_resistors`
- ✅ `DBG-3` A board with an MCU, SoC or FPGA and no LED · `dbg/dbg_3.rs`, `dbg-3_no_leds`
- ✅ `DBG-4` Rail with no LED (and its resistor) to a ground · `dbg/dbg_4.rs`, `dbg-4_power_leds`
- ✅ `DBG-7` Enable pin (`EN`, `ON`, `SHDN`) tied to a rail, driven from one place, or pulled one way only: no resistor
  footprints to both levels · `dbg/dbg_7.rs`, `dbg-7_enable_pulls`
- ✅ `DBG-8` Open-drain output (pin type, or `INT`, `ALERT`, `PG`, `FAULT` on an IC) with no pull-up footprint, fitted or
  not · `dbg/dbg_8.rs`, `dbg-8_open_drain_pull_ups`
- ✅ `DBG-10` Rail feeding more than `max_parts` = 5 parts directly · `dbg/dbg_10.rs`, `dbg-10_crowded_rail`
- ✅ `DBG-11` UART (TX, RX, RTS, CTS) or SPI data line meeting another part or a connector with no series resistor ·
  `dbg/dbg_11.rs`, `dbg-11_uart_spi_resistors`
- ✅ `DBG-14` No UART TX/RX pair of an MCU, SoC or FPGA reaches a header or test points · `dbg/dbg_14.rs`,
  `dbg-14_uart_console`
- ✅ `DBG-16` LEDs on the board, none driven by an MCU pin (directly, through a resistor or through one transistor)
  (≈ `DBG-3`) · `dbg/dbg_16.rs`, `dbg-16_heartbeat_led`
- ✅ `DBG-17` Header (or test point set) with SWDIO and SWCLK but not the MCU's reset or SWO · `dbg/dbg_17.rs`,
  `dbg-17_swd_without_reset`
- ✅ `DBG-18` I2C bus (`NET-4`) or SPI bus (by pin names) with lines that reach no test point or header ·
  `dbg/dbg_18.rs`, `dbg-18_bus_access`
- ✅ `TEST-1` Report table per IC of the pins that connect to nothing (no net, a net of their own, a no-connect flag),
  outputs first · `test/test_1.rs`, `test-1_unconnected_pins`
- ✅ `TEST-2` Two or more test points on one net, nets joined by 0 Ω, net ties and jumpers counted as one, per board side
  from the layout (without one: an estimate) · `test/test_2.rs`, `test-2_duplicate_test_points`
- ✅ `TEST-4` Rail or ground with no test point on it or on a net joined to it by 0 Ω · `test/test_4.rs`,
  `test-4_rail_test_points`
- ✅ `TEST-5` Bring-up line (UART TX/RX and SWD of an MCU by name, I2C, SPI) with no test point or header pin ·
  `test/test_5.rs`, `test-5_bring_up_test_points`
- ✅ `SHORT-1` Two-terminal part with both ends on one net, transistor with G-S, D-S or B-E on one net · `short/short_1.rs`,
  `short-1_shunted_parts`
- ✅ `SHORT-2` Chain of passives that leads back to its start through nodes nothing else uses; a translator's two sides or
  a load switch's IN/OUT on one net · `short/short_2.rs`, `short-2_name_collision`
- ✅ `SHORT-3` Fitted 0 Ω, jumper, net tie or switch across another fitted part; two fitted links from one net to two rails
  (per variant) · `short/short_3.rs`, `short-3_fitted_options`
- 🚧 `SHORT-4` Resistors in series from a rail to a ground: 0 Ω, above `max_current` (50 mA), or above a power rating the
  Value field states · `short/short_4.rs`, `short-4_low_resistance`. Missing: the package's power rating (part data, `CFG-5`)
- ✅ `SHORT-5` Supply pin on a ground, ground pin or negative supply pin on a positive rail, by pin name · `short/short_5.rs`,
  `short-5_supply_pins_swapped`
- 🚧 `SHORT-6` Bidirectional or tri-state IC pin straight on a rail or ground · `short/short_6.rs`, `short-6_io_tied_to_rail`.
  Missing: input pins of parts with configurable IO (`NET-7`)
- ✅ `SHORT-7` IO pins of MCUs, SoCs, FPGAs tied together with no other driver (I2C lines left out) · `short/short_7.rs`,
  `short-7_shorted_ios`
- ✅ `SHORT-11` Two push-pull outputs on one net (fitted parts) · `short/short_11.rs`, `short-11_output_conflict`
- ✅ `SHORT-12` P and N pins of one pair on one net; labels of both halves on one net · `short/short_12.rs`,
  `short-12_pair_halves_tied`
- ✅ `WIRE-1` Labelled net with a single pin, naming a `WIRE-2` look-alike · `wire/wire_1.rs`, `wire-1_single_pin_nets`
- ✅ `WIRE-2` Net names equal once case, separators, a leading `+` and the active-low marker style are normalised ·
  `wire/wire_2.rs`, `wire-2_similar_names`
- ✅ `WIRE-11` Auto-named net with more than `max_pins` (4) pins or pins on several sheets · `wire/wire_11.rs`,
  `wire-11_unnamed_nets`
- ✅ `WIRE-13` Output whose net reaches no input, looking through `max_hops` (3) series parts · `wire/wire_13.rs`,
  `wire-13_output_to_nowhere`
- ✅ `WIRE-14` Ground-named pin on a net that is no ground (or a ground only by such pins) · `wire/wire_14.rs`,
  `wire-14_ground_pin_not_ground`
- ✅ `NAME-1` Active-low net names in several marker styles · `name/name_1.rs`, `name-1_inverted_signal_styles`
- ✅ `NAME-2` Differential pairs in several naming styles; two halves of one pair in two styles · `name/name_2.rs`,
  `name-2_diff_pair_styles`
- 🚧 `NAME-4` UART nets named by one end, or by both ends and joining two TX or two RX pins, by pin name · `name/name_4.rs`,
  `name-4_uart_names`. Missing: pins named by their port only (`NET-12`)
- 🚧 `NAME-5` Gaps in designator series (per sheet block) on a first revision by the title block, or an unstated one ·
  `name/name_5.rs`, `name-5_designator_gaps`. Missing: the project setting that turns it on for later revisions (`CFG-2`)
- ✅ `NAME-6` Parts outside their sheet's series (page × 100 or × 1000); flat numbering on a multi-page design ·
  `name/name_6.rs`, `name-6_per_sheet_designators`
- ✅ `NAME-7` No rail named `+xVy` in strict mode · `name/name_7.rs`, `name-7_no_strict_power_names`
- ✅ `NAME-9` Numbered net family out of order against an IC's GPIO numbers · `name/name_9.rs`, `name-9_io_order`
- ✅ `NAME-10` Net on an active-low pin (marker or inversion bubble) without a marker · `name/name_10.rs`,
  `name-10_active_low_unmarked`
- 🚧 `NAME-11` Negative rail with its sign from a marker only or none; negative supply pins on a rail read positive ·
  `name/name_11.rs`, `name-11_negative_rail_names`. Missing: rails a negative regulator feeds (power sources, `NET-5`)
- ✅ `NAME-12` Unannotated designators, one designator placed twice for one unit · `name/name_12.rs`, `name-12_designators`
- ✅ `NAME-13` Power net name not in the `+<voltage>_<source or group>` form, an adjustable rail accepted as
  `+<name>_ADJ` · `name/name_13.rs`, `name-13_power_net_form`
- ✅ `DRV-5` N-channel FET inverter (source on ground, drain pulled up) with its gate on an IC output's net: no gate
  resistor · `drv/drv_5.rs`, `drv-5_inverter_gate_resistor`
- ✅ `DRV-6` Two MOSFETs in series through a middle net of gate-drive passives only (ends no ground) with their body
  diodes the same way · `drv/drv_6.rs`, `drv-6_back_to_back`. Missing: the thresholds of both FETs (part data, `CFG-5`)
- ✅ `DRV-7` Switching node (a converter's, or a discrete half bridge's midpoint) with no series RC to a ground or rail,
  fitted or DNP · `drv/drv_7.rs`, `drv-7_half_bridge_snubber`
- ✅ `DRV-9` Relay coil switched by a transistor or IC output with no diode, TVS or RC across the coil or the switch
  (solid-state relays left out; an IC's `COM` pin on the coil supply counts) · `drv/drv_9.rs`, `drv-9_relay_flyback`.
  Missing: a relay no switch drives is not judged (KiCad's relay pins are unnamed, so the coil is found by its switch)
- ✅ `DRV-12` BJT switch (emitter on a rail or ground) with its base on an IC output's net, pre-biased parts left out by
  part number or description · `drv/drv_12.rs`, `drv-12_base_resistor`
- ✅ `DRV-14` Motor, solenoid or transformer switched by a transistor with no freewheel diode, TVS or RC across the load
  or the switch · `drv/drv_14.rs`, `drv-14_inductive_loads`. Missing: loads behind connectors (the project file, `CFG-2`)
- ✅ `DRV-17` LED or LED string with both ends straight on a rail, ground, IC pin or transistor: no resistor or current
  limit · `drv/drv_17.rs`, `drv-17_led_resistor`. Missing: LEDs of more than two pins (RGB, addressable)
- ✅ `GND-3` Analog ground joined to the digital, signal or power grounds by zero or by two or more parts (net tie,
  jumper, 0 Ω, ferrite, inductor, an IC with pins on both) · `gnd/gnd_3.rs`, `gnd-3_split_ground_joints`. Missing: a
  project saying the grounds are one plane by naming only (`CFG-2`)
- ✅ `GND-7` Chassis or earth net joined to no signal ground (floating); connector shell pins or mounting-hole pads
  straight on a signal ground · `gnd/gnd_7.rs`, `gnd-7_chassis_ground`
- ✅ `SEQ-5` Rail above `min_voltage` (50 V) with capacitors to ground and no resistor chain (an LED with its resistor
  counts) to discharge them; the capacitance and stored energy in the message · `seq/seq_5.rs`, `seq-5_bleeder`
- ✅ `LEAK-1` Two or more resistors in series from a rail to a ground (no switch, no regulator feedback tap) drawing
  more than `max_current` (100 µA) · `leak/leak_1.rs`, `leak-1_rail_dividers`
- ✅ `LVL-4` BSS138-pair shifter (`NET-4`) with both sides pulled to one rail, the source side to a higher voltage than
  the drain side, or a side pulled above its devices' supply · `lvl/lvl_4.rs`, `lvl-4_translator_pull_ups`
- ✅ `LVL-7` Part (not a regulator or load switch) with power-input pins on two or more rails: no bank data says which
  supply its pins follow · `lvl/lvl_7.rs`, `lvl-7_several_rails`. Missing: bank data from the library or part data
  (`NET-7`), and reporting the level checks on such pins as not run (`DIAG-2`) once those checks exist
- ✅ `LVL-9` BSS138-pair shifter whose gates are on no rail, or above the low side's rail (its devices' supply, else its
  pull-up rail) · `lvl/lvl_9.rs`, `lvl-9_gate_reference`
- ✅ `PIN-3` Connector pin handing out a regulated rail (or a USB, barrel or battery input passed on to a header) that
  reaches on-board power pins through passive links only, no load switch or eFuse; through a fuse on every way a
  suggestion · `pin/pin_3.rs`, `pin-3_unprotected_outputs`
- ✅ `PIN-4` Connector or battery pin bringing power in that reaches a part's power pins with no fuse on the way (a
  load switch or eFuse counts as the protection) · `pin/pin_4.rs`, `pin-4_unfused_inputs`. Missing: exempting
  self-limiting sources (a USB host port) by the project file (`CFG-2`)
- ✅ `PIN-6` Power input reaching a switching regulator with no ferrite, inductor, bulk (polarized) capacitor or
  capacitor of its own before the regulator's input net · `pin/pin_6.rs`, `pin-6_unfiltered_inputs`
- ✅ `RAIL-1` Power-input pins on a net that joins nothing else (an unconnected pin, a label alone), on a signal net,
  or on a rail no source reaches (folded into `RAIL-5`) · `rail/rail_1.rs`, `rail-1_unpowered_pins`. Missing: the pins of
  a power unit never placed (the importer keeps only placed units' pins)
- ✅ `RAIL-5` Rail with power-input pins and no source: none on it and none behind a ferrite, inductor, fuse, diode,
  switch, jumper, net tie, transistor or resistor ≤ `max_feed` (100 Ω) · `rail/rail_5.rs`, `rail-5_unsourced_rail`
- ✅ `RAIL-18` Rail driven by two or more regulators (output pins, or a buck's inductor from its switching node) ·
  `rail/rail_18.rs`, `rail-18_parallel_regulators`. Missing: parts made for paralleling (LT3080) need part data (`CFG-5`)
- ✅ `RAIL-19` Analog supply pin (`VDDA`, `AVDD`, `VREF+`) on the net of digital supply pins, or behind 0 Ω, jumpers or
  net ties only · `rail/rail_19.rs`, `rail-19_unfiltered_analog_supply`
- ✅ `LIB-14` Unit of a multi-unit symbol not placed, with its floating pins · `lib/lib_14.rs`, `lib-14_unplaced_units`
  (schematics only: the netlist importer keeps no unit per library pin yet)
- ✅ `LIB-15` IC symbol without power pins (by type or name, hidden ones count) · `lib/lib_15.rs`, `lib-15_no_power_pins`
- ✅ `LIB-19` Hidden pin not grouped with a visible pin of the same meaning (`strict`: every hidden pin) · `lib/lib_19.rs`, `lib-19_hidden_pins`
- ✅ `LIB-29` Placed symbol carrying a `ki_` field, which KiCad's schematic parity reports on the footprint · `lib/lib_29.rs`, `lib-29_placed_ki_fields`
- ✅ `LIB-30` Placed symbol whose `mx3:` Datasheet link references an MPN field it lacks or misses one it has (blank fields count) · `lib/lib_30.rs`, `lib-30_datasheet_link`
- ✅ `LIB-31` Footprint's SMD or through-hole attribute disagrees with its pads (thermal vias, shell pegs left out) · `lib/lib_31.rs`, `lib-31_mount_attribute`
- ✅ `MUX-1` Interface signal on a pin named for another (SCL/SDA, MOSI/MISO, D+/D-, CANH/CANL), UART TX meeting TX ·
  `mux/mux_1.rs`, `erc_analysis/src/names/signals.rs`, `mux-1_swapped_signals` (alternates from part data with `NET-12`)
- ✅ `LOGIC-3` High fan-out: one driver on 8 inputs, a clock on 3 · `logic/logic_3.rs`, `logic-3_fan_out`
- ✅ `LOGIC-7` Open-collector or open-emitter outputs alone on a net with no pull-up or pull-down · `logic/logic_7.rs`,
  `logic-7_open_drain` (by KiCad pin types; open drain by part data and MCU pins in open-drain mode with `NET-7`)
- ✅ `LOGIC-8` Polarity mismatch by name, with the sense of the function word · `logic/logic_8.rs`,
  `erc_analysis/src/names/signals.rs`, `logic-8_polarity`
- ✅ `ANA-3` Shunt (resistor below `max_shunt` = 1 Ω) whose ends reach a current-sense amplifier's sense inputs (by
  name, directly or through one series resistor each) with no capacitor across them and no RC at the output ·
  `ana/ana_3.rs`, `ana-3_shunt_filters`
- ✅ `ANA-4` Shunt with an end on a rail or ground where a sense input sits too: suggest a net tie · `ana/ana_4.rs`,
  `ana-4_shunt_kelvin`
- ✅ `ANA-10` Op-amp channel (pins by name, KiCad's `~` output) whose output reaches its inverting input through no
  resistor, capacitor, inductor, diode or transistor, or reaches only the non-inverting one · `ana/ana_10.rs`,
  `ana-10_opamp_feedback`
- ✅ `ANA-11` Op-amp channel with an input connected to nothing, both inputs on rails, or a follower with its input on
  a supply rail (an estimate: output swing is part data) · `ana/ana_11.rs`, `ana-11_unused_channels`
- ✅ `ANA-12` Comparator channel with no resistor from the output to the non-inverting input and no hysteresis pin ·
  `ana/ana_12.rs`, `ana-12_comparator_hysteresis`
- ✅ `ANA-16` Op-amp gain network resistors outside 1 kΩ-1 MΩ (`min_resistance`, `max_resistance`), feedback
  capacitors below 1 pF (`min_capacitance`) · `ana/ana_16.rs`, `ana-16_gain_resistor_range`
- ✅ `ANA-21` Op-amp input whose DC path (resistors, inductors, ferrites, ties) reaches no rail, ground, connector or
  driving pin while a capacitor (or a transformer, an estimate) sits on it · `ana/ana_21.rs`, `ana-21_dc_return`
- ✅ `ANA-22` Divider from a rail to a ground feeding an op-amp input (directly or through one resistor) with no
  capacitor to ground · `ana/ana_22.rs`, `ana-22_bias_divider_caps`
- ✅ `CLK-3` Crystal of four pins or more with two connected and the others connected to nothing; with the board
  file, crystal footprint pads beyond the symbol's pins with no net · `clk/clk_3.rs`, `clk-3_crystal_case_pads`
- ✅ `CLK-5` Active-low reset input by name (`NRST`, `~{RESET}`, `RUN`, `CHIP_PU`; an MCU's reset) with no pull-up
  and no push-pull driver; internal pull-ups wait for part data · `clk/clk_5.rs`, `clk-5_reset_pull_ups`
- ✅ `CLK-6` Reset net with a switch on it or one series resistor away and no capacitor to ground (≈ by `CLK-7`) ·
  `clk/clk_6.rs`, `clk-6_reset_buttons`
- ✅ `CLK-7` Active-low reset net with no capacitor to ground · `clk/clk_7.rs`, `clk-7_reset_capacitors`
- ✅ `CLK-14` Reset net with a push-pull output and another driver (bidirectional or open-drain pin, connector,
  switch, a second output) · `clk/clk_14.rs`, `clk-14_push_pull_reset`
- ✅ `CLK-15` Reset net shared by an MCU, SoC or FPGA and other parts' reset inputs · `clk/clk_15.rs`,
  `clk-15_shared_reset`
- ✅ `CLK-18` Clock driver (oscillator output, `MCO`/`CLKOUT` pin, an IC output on a `CLK` net; bus clocks left out)
  straight into two or more loads · `clk/clk_18.rs`, `clk-18_clock_fan_out`
- ✅ `IO-1` Input pins (pin type) on a net nothing drives: no output, bidirectional or open-drain pin, no IC pin of
  unknown role, no rail, and no resistor, inductor, ferrite, crystal, FET channel or switch to a driven net (a
  fixpoint over the board); a connector or test point is no source; pins with a no-connect flag left out ·
  `io/io_1.rs`, `io-1_drive_sources`, `io-1_inputs`
- ✅ `IO-6` IO-1 net a test point, a connector (on it or one series part away) or a switch reaches: a touch sensor
  (≈ `IO-1`) · `io/io_6.rs`, `io-6_touch_inputs`
- ✅ `IO-7` Switch to a rail or ground with a fitted pull to that same level on its signal side · `io/io_7.rs`,
  `io-7_button_pulls`
- ✅ `IO-8` Switch to a rail or ground with no pull to the other level, and an open-drain output that is no flag or
  I2C line on an MCU net with no pull-up: the firmware needs an internal pull (errata that rule internal pulls out
  wait for part data, `CFG-5`) (≈ by `IO-7`) · `io/io_8.rs`, `io-8_internal_pulls`
- ✅ `IO-10` IO-1 net with a connector pin on it or one series part away: driven only from off the board (≈ `IO-6`) ·
  `io/io_10.rs`, `io-10_connector_inputs`
- ✅ `IO-11` MOSFET (pins G, S, D) whose gate, or a net one series resistor away, has no resistor to the source or the
  off level, and no push-pull output of a non-MCU IC drives it · `io/io_11.rs`, `io-11_gate_pulls`
- ✅ `IO-15` Interrupt, fault or power-good output by name, open-drain by pin type (or an IC pin whose type does not
  say push-pull), on a net with no pull-up and no push-pull driver · `io/io_15.rs`, `io-15_open_drain_flags`
- ✅ `IO-16` Signal net with fitted pull-up and pull-down, with the divided voltage; nets reaching an analog input by
  name, an amplifier, regulator or load switch are dividers on purpose · `io/io_16.rs`, `io-16_pull_up_and_down`
- ✅ `USB-1` Type-C receptacle CC pin (by contact number or name) with no resistor of 5.1 kΩ ± 20 % (`rd`,
  `tolerance`) to a ground and no CC pin of an IC on its net; a CC pin with a pull-up (a source's Rp) left to `USB-8` ·
  `usb/usb_1.rs`, `usb-1_no_rd`
- ✅ `USB-4` USB connector shell pins connected to nothing, on a net reaching the signal ground only through an
  inductor, ferrite, resistor or capacitor, or reaching no ground; a shell on a ground of its own (chassis) is a bond ·
  `usb/usb_4.rs`, `usb-4_shield`
- ✅ `USB-9` Type-C receptacle with CC1 and CC2 on one net or joined by 0 Ω links · `usb/usb_9.rs`, `usb-9_cc_tied`
- ✅ `USB-10` Type-C plug (symbol says plug) with resistors to ground on both CC (A5) and VCONN (B5) ·
  `usb/usb_10.rs`, `usb-10_plug_rd`
- ✅ `USB-11` Type-C receptacle with A6/B6 or A7/B7 not on one net (0 Ω links and an IC both rows reach, a mux,
  count as joined) · `usb/usb_11.rs`, `usb-11_one_orientation`
- ✅ `USB-16` Type-C receptacle with VBUS or GND contacts connected to nothing, on several nets, or GND on no ground ·
  `usb/usb_16.rs`, `usb-16_vbus_gnd_pins`
- ✅ `CONN-2` Connector pin on the same net as a logic pin of an MCU, SoC, FPGA or logic IC, nothing in series;
  differential pairs, USB data, multi-gigabit and MIPI lanes (by net, pin or net class name) left out ·
  `conn/conn_2.rs`, `conn-2_gpio_protection`
- ✅ `CONN-4` Fitted connector with connected pins and none on a ground · `conn/conn_4.rs`, `conn-4_no_ground`
- ✅ `CONN-8` Micro HDMI (type D by symbol or footprint) with a TMDS line on pin 1, HPD on 19 or a rail on 18: the
  type A pinout · `conn/conn_8.rs`, `conn-8_micro_hdmi_pinout`
- ✅ `CONN-10` Connector with at least 10 signal pins (`min_signals`) and more than 6 per ground
  (`max_signals_per_ground`), or a signal pin more than 8 pins from the nearest ground (`max_distance`) ·
  `conn/conn_10.rs`, `conn-10_few_grounds`
- ✅ `CONN-16` Connector shell, shield or mounting pins connected to nothing (a no-connect flag included) or only to
  each other · `conn/conn_16.rs`, `conn-16_floating_shell`
- ✅ `CONN-17` Connectors of one footprint (else part number) with a pin on a rail on one and on a ground or signal on
  the other · `conn/conn_17.rs`, `conn-17_look_alike_pinouts`
- ✅ `HS-4` Differential pair (by net name; rails left out) whose lines carry different fitted parts by class, value
  and footprint; a USB D+ pull-up to a rail left out (`HS-6`) · `hs/hs_4.rs`, `hs-4_pair_asymmetry`
- 🚧 `HS-7` USB connector D+ (D-) pin reaching an IC pin named for the other line through up to 3 series resistors,
  ferrites, inductors or ties (`max_hops`) · `hs/hs_7.rs`, `hs-7_usb_dp_dm_swapped`. Missing: chokes and analog
  switches in the path (signal following, `NET-10`), the warning for parts with a swap feature (part data, `CFG-5`)
- ✅ `HS-9` Common-mode choke (four pins) with two or more nets on a USB 3, PCIe, SATA, HDMI, DisplayPort or FPGA
  transceiver lane (net or pin names, Type-C SuperSpeed contacts) · `hs/hs_9.rs`, `hs-9_choke_on_lanes`
- 🚧 `HS-15` Fitted part on a MIPI D-PHY lane (net or pin names) that is no connector and has no lane pin of its own ·
  `hs/hs_15.rs`, `hs-15_mipi_lane_parts`. Missing: the waiver for D-PHY rated parts (part data, `CFG-5`)
- ✅ `MEM-1` CMD or DAT pin of an SD socket or eMMC (by name) whose line (net and one series resistor away) has no
  pull-up to a rail, or only ones outside 10k-100k (`min_pull_up`, `max_pull_up`); a socket's CMD and DAT0-3 connected
  to nothing too · `mem/mem_1.rs`, `mem-1_sd_pull_ups`
- 🚧 `MEM-3` SD or eMMC CLK line with a pull-up; a socket's card-detect or write-protect pin on a signal net with no
  pull · `mem/mem_3.rs`, `mem-3_clk_and_detect_pulls`. Missing: MCU pins the project marks as pulled (`CFG-2`)
- ✅ `MEM-8` ZQ pin of a DRAM or controller with no resistor, several, one to no ground, off 240 Ω ± 1 %
  (`zq_resistance`, `tolerance`; a stated tolerance looser than 1 %), or shared with another ZQ pin · `mem/mem_8.rs`,
  `mem-8_ddr_zq`
- 🚧 `MEM-10` DRAM with a reset pin (DDR3, DDR4) whose RESET or CKE line has no pull-down to a ground ·
  `mem/mem_10.rs`, `mem-10_ddr_reset_cke`. Missing: controller pins the project marks as driven low from power-up
  (`CFG-2`)
- ✅ `ETH-3` MDIO net (pin name) whose line has no pull-up to a rail, or only ones outside 1k-10k (`min_pull_up`,
  `max_pull_up`) · `eth/eth_3.rs`, `eth-3_mdio_pull_up`
- ✅ `SER-14` Two resistors of 50-70 Ω (`min_half`, `max_half`) in series between lines reaching one transceiver's
  CANH and CANL, with no fitted capacitor from the centre to a ground · `ser/ser_14.rs`, `ser-14_can_split_termination`
- 📋 Drawing style (`DRAW`), from the drawing facts (`NET-21`) and the drawing geometry (`NET-26`); the rules behind them
  are in [docs/drawing-guide.md](docs/drawing-guide.md):
  - 📋 `DRAW-1` Ground symbol not pointing down
  - 📋 `DRAW-2` Positive supply symbol not pointing up
  - 📋 `DRAW-3` Pin, wire end, label or sheet pin off the 1.27 mm grid
  - 📋 `DRAW-4` Wire end or pin on the middle of a wire without a junction
  - 📋 `DRAW-5` Diagonal wire segment
  - 📋 `DRAW-6` Wire on top of another wire, or of zero length
  - ✅ `DRAW-7` Wire through a symbol body, a field or a label
  - 📋 `DRAW-8` Reference or value reading vertically on a rotated part
  - ✅ `DRAW-9` Text overlapping text, a symbol body or a wire
  - 📋 `DRAW-10` Stacked labels not aligned
  - 📋 `DRAW-11` Net label written vertically
  - 📋 `DRAW-12` Symbol with its inputs facing right and outputs left
  - 📋 `DRAW-13` Sheet symbol with inputs on the right or outputs on the left
  - 📋 `DRAW-14` Connector not at the sheet's edge
  - 📋 `DRAW-15` Decoupling capacitor drawn far from its pin
  - 📋 `DRAW-16` Drawing fills too little of the sheet, or runs into the frame or title block
  - 📋 `DRAW-17` Drawing not centred on the sheet
  - 📋 `DRAW-18` Sheet too dense for its paper size
  - 📋 `DRAW-19` Title block without title, revision or date, or an unresolved variable
  - 📋 `DRAW-20` Sheets with different revisions
  - 📋 `DRAW-21` Mixed paper sizes, or a sheet larger than A3
  - 📋 `DRAW-22` Reference designator hidden on a placed part
  - 📋 `DRAW-23` DNP in the value or a field without the DNP attribute
  - 📋 `DRAW-24` Text smaller than 1.27 mm
  - 📋 `DRAW-25` Sheet without a meaningful name, or two sheets with one title
  - 📋 `DRAW-26` Calculated parts without a note giving the calculation (candidates only)
  - 📋 `DRAW-27` Colour set by hand on wires, labels or text (off by default)
  - ✅ `DRAW-28` Label not lying on its wire, or justified against its side
  - ✅ `DRAW-29` Pin joined directly to another pin
  - ✅ `DRAW-30` Several power symbols of one rail on one pin group of a part
  - 📋 `DRAW-31` Section without a heading (candidates only)
  - ✅ `DRAW-32` Free-standing text, or a note of no kind by box colour or prefix
  - 📋 `DRAW-33` Note laid out as a plain-text table (candidates only)
  - ✅ `DRAW-34` Items closer than their clearance margins (`drawing.clearance.*`; tight or sparse spacing between parts)
  - ✅ `DRAW-35` Capacitor between a rail and ground drawn horizontal
  - ✅ `DRAW-36` Near-miss alignment within a window, under the snap distance (`drawing.align.*`)
  - 📋 `DRAW-37` Note box naming a part with no leader to it (candidates only)
  - 📋 `DRAW-38` Leader line crossing a wire, part, label or text
  - 📋 `DRAW-39` Group of related nets labelled in three or more places with no bus (`drawing.bus_hint.*`)
  - ✅ `DRAW-40` Tie wiring much longer than needed where the routing cost finds a cheaper drawing (`drawing.route.*`),
    its candidates dropped when they would crowd or near-miss anything else drawn (`DRAW-7`, `DRAW-9`, `DRAW-34`, `DRAW-36`)
  - ✅ `DRAW-41` Wire bending right at a pin or power symbol (`drawing.pin_lead`)
  - ✅ `DRAW-42` Touching items too close in colour (`drawing.colour.pair_min`, `berc check --theme`)
  - ✅ `DRAW-43` Sentence starting with a lower-case letter
  - ✅ `DRAW-44` Two sections of a sheet closer than the section gap (`drawing.section_gap`)
  - ✅ `DRAW-45` Section headings just off a shared row or column (`drawing.section.snap`)
  - ✅ `DRAW-46` Leader into a small part off centre, not diagonal or clipped (`drawing.leader.*`)
  - ✅ `DRAW-47` Run-on note text (`drawing.note.item_words`, `.item_marks`)
  - ✅ `DRAW-48` Block (parts sharing a `Block` field) with no note on its sheet (`drawing.block.reach`)
  - ✅ `DRAW-49` Placeholder left in a note, a text or a field (`x V`, `TBD`, `???`, an empty `Max current:`)
  - ✅ `DRAW-50` `See N12` reference to a note the notes file lacks (`drawing.notes`, a path setting)
  - ✅ `DRAW-51` Block name that contradicts its parts (DC-DC on an LDO, LDO with an inductor)
- ✅ `DIAG-1` Parts on an I2C bus in no known role are analysis notes in the report, not findings · `erc_analysis/src/i2c.rs`
- ✅ `DIAG-2` Every catalogue check reported as ran, not run (the missing need, why, and what would enable it) or
  planned; each check declares its needs, availability is worked out per board before the run from the analyses
  (part class coverage, rails, rail voltages with coverage, variant, drawing) · `erc_checks/src/{meta,ctx,engine}.rs`
- ✅ `DIAG-3` One `Finding` across checks: catalogue id, severity (project override), confidence (certain, estimate
  when it rests on an assumed fact, candidate), subjects with names, variant, facts with their sources, fingerprint,
  link to the detail page, fix, locations; overlapping checks fold into one finding (`also BOM-5`) · `erc_checks/src/finding.rs`
- ✅ `DIAG-4` Findings sorted worst first and grouped by category in catalogue order · `erc_checks/src/engine.rs`, `report.rs`
- ✅ `DIAG-5` The catalogue and its detail pages embedded in the library: `list()` (every check, implemented or
  planned), `explain(id)`, the not-run hints; a test holds each registered check's id, category, severity and tier to
  its catalogue line · `erc_checks/src/catalogue.rs`, `tests/catalogue.rs`
- ✅ `DIAG-6` Test schematics as the spec: `<id>_<slug>.kicad_sch` with an `.expect.toml` of findings (exact) and
  hand-written not-run assertions (a subset); one test runs the engine on all of them, and fails on a schematic without
  expectations or a check no schematic shows firing (`BLESS=1` rewrites the findings, keeps the not-run blocks) ·
  `test_schematics/cases/tests/schematics.rs`

- 📋 `DIAG-7` Level checks from the signal-level database (`NET-27`): `LVL-2` (a driver's VOH/VOL against the
  receiver's VIH/VIL across families and rails), `LVL-3` (I2C thresholds that make a translator unnecessary) and
  `LVL-10` (a driver's high above the receiver's limit), keyed by the family a pin's part or net class names

## Configuration and waivers (`CFG`)

- 🚧 `CFG-1` Thresholds: in `erc_checks` each check declares its own with a default (`CheckMeta::params`), and
  `Config` overrides them and severities per project; the project file that sets them is `CFG-2`
- 🚧 `CFG-2` Project file: `<name>.berc.toml` beside the `.kicad_pro`, else `berc.toml`, read by `Project::open`
  (`erc_checks/src/project_file/`); errors name the file and key, unknown keys are report notes. `[nets]` voltage or
  range per net name, ranked above the name in the power analysis (`ProjectNets`); `[derating]` factors per part class
  and technology with defaults in code (`Ctx::derating`); `[checks]` disabled, severity, thresholds; `[drawing]` shared
  settings; `--set` wins. Docs: `docs/project-file.md`. Missing: currents, net kinds, bus speeds, power states,
  connectors, `[parts.map]` and `[pins.map]`, `[intent]`, directive labels as a second source, `berc init`
- 🚧 `CFG-3` Waivers: `[[waiver]]` by fingerprint with who, date, reason, optional expiry, board and input hash
  (`Finding::input_hash`, `finding::input_hash`); applied after the run, shown as waived and out of the verdict; stale
  (input hash changed), expired and unmatched waivers are report notes; `berc waive` appends one; SARIF suppressions.
  Missing: one-click waiver in the app, voting (disagree first)
- ✅ `CFG-9` Parts snapshot `parts.lock.toml` (crate `erc_parts`): per MPN of the fitted parts in every variant the
  facts the checks use (value, source, rank, time) and the footprint reviews of each (library footprint hash, MPN) pair,
  sorted, one line per fact; `Project::open` reads it (`[parts] lock` in the project file), `BOM-20` reports MPNs it
  lacks; `berc parts refresh` writes it from a `Source` (`--from FILE`, `--check`); keys in `erc_parts::keys`. The mx3
  part store is a source behind the cargo feature `mx3` (`erc_parts::mx3::Mx3Source` on mx3_api_lab's client:
  `params/by_mpn`, `fp/review/check`, `fp/review/accept`), the default without `--from`; URL and token found as the
  mx3 command line finds them, the token never printed; tested against `erc_fake_mx3`. An MPN with the maker named
  beside it (`Mfg` beside `MPN`, `Mfg1` beside `Mpn1`) is its own entry: the source is asked by MPN and maker (mx3
  through its company synonyms) and the entry records the part chosen, or the makers to choose from (`makers`); an MPN
  without a maker is asked and checked as before
- ✅ `CFG-10` Units of positions and lengths in messages and fixes: `mm` (default), `mil` or `in`, so the numbers
  match the editor's coordinate display; `[report] units` in the project file, `berc check --units` over it, and the
  `units` argument of the cxx bridge's `berc::check`. One formatter (`erc_checks::Units`) writes them all; item names
  and the JSON `Location.at` stay in millimetres · `erc_checks/src/units.rs`, `draw-34_too_close`
- 📋 `CFG-4` File-based config format for open source (RON?)
- 📋 `CFG-5` Custom rules for parts in the database
- 📋 `CFG-6` Selection constraints in the part database's `required` entries: one typed vocabulary of passive parameters
  with `max`, `min`, `range`, `any`, `not`, `prefer` and `at` (pin voltage, hot, cold), conditions on project intent
  (`vibration`, `audio`, `automotive`, `environment`) and the datasheet source each constraint cites; node facts on pins
  (function, source current, accuracy) from which checks derive limits; generic pin profiles by name (`SET`, `SS`, `NR`,
  `RT`, `XIN`) marked as assumptions
- 📋 `CFG-7` Series table: the meaning of a passive series (Murata GRM/GCM/GCJ, KEMET T491/T520, Panasonic EEE-FK/OS-CON,
  ERJ-P/ERJ-S, Vishay CRCW/TNPW/WSL, Coilcraft XAL/MSS, ...) as TOML data in `mpn_decode`, shared with the lab's part store: technology
  and series-typical figures (leakage formula, derating, lifetime, TCR, noise index by value and case, pulse,
  anti-sulfur, AEC-Q200, termination, core, shielding, Isat definition) with the datasheet each row came from
- 📋 `CFG-8` Class figure table: per part class (reference, op-amp, ADC, DAC, LDO, switcher, oscillator, PLL, clock
  buffer, resistor, capacitor, ...) which figures it has (noise density, a resistor's current noise as noise index × DC,
  offset, drift, initial accuracy, bandwidth, slew, jitter, PSRR, resolution, leakage), how each is referred through a
  stage and how stages combine on it (RSS for noise and jitter, sum for offset and drift, minimum for bandwidth), and
  the grade bands per class, as TOML data

## Reports and calculators (`RPT`)

- 📋 `RPT-1` Decoupling capacitance per net, derated at working voltage
- 📋 `RPT-2` Quiescent / consumption current for a chosen power state
- 📋 `RPT-3` DC-DC: input and output caps, inductor value, saturation current
- 📋 `RPT-4` DC-DC power MOSFET losses
- 📋 `RPT-5` Rail sensitivity, e.g. battery on 3V3 actually going down to 3 V or lower
- 📋 `RPT-6` Voltage dividers: ratios, coefficients, multi-resistor HV dividers with max voltage
- 📋 `RPT-7` Divider with a cap: bandwidth
- 📋 `RPT-8` Zener in parallel with a voltage divider: offset graph
- 📋 `RPT-9` Filter characteristics
- 📋 `RPT-10` Op-amp: gain, mode, rail-to-rail, leakage, offset; derive transfer function
- 📋 `RPT-11` Shunt voltages with optional amplifier: resulting values and current ranges
- 📋 `RPT-12` Resistance between two nets through connectors, resistors, FETs, switches, zeners
- 📋 `RPT-13` Programmer report: GPIOs tied to power or input/output only, direction, drive strength, alternate
  configs, configurable I2C addresses, hw debounce
- 📋 `RPT-14` Logic ICs: truth tables across several ICs
- 📋 `RPT-15` Test points vs nets: power nets and buses without a test point
- 🚧 `RPT-16` Netlist change report between revisions. Done: `berc diff --nets A B` between two files (any two
  designs, nets matched as pin sets: renamed, removed, added, net class changes, text or JSON). Missing: between two
  git refs · `better_erc/src/diff.rs`, `erc_model/src/netcmp.rs`, `berc/tests/diff.rs`
- 📋 `RPT-17` BOM change report
- 📋 `RPT-18` Revision page: group net changes, add descriptions
- 📋 `RPT-19` Revision resistor calculator (table → alpha / numeric value)
- 🚧 `RPT-20` Batch mode: run checks, generate reports and pictures from the command line. Done: `berc check
  PROJECT` on a directory or design file (the importer registry picks KiCad, KiCad netlist, Altium, OrCAD, PnP) with
  `--variant`, `--only`, `--format text|json|sarif|md`, `--baseline`, `--fail-on`, `--require`; exit codes 0 clean,
  1 findings at or above `--fail-on`, 2 usage or import error, 3 a required need unavailable; the library entry
  `erc_checks::project` (`check_path`, `Project`, `CheckRun`, `Verdict`, typed `CheckError`). Missing: pictures
  (`just netlists` exports SVGs, berc does not); `--state` waits for power states (NET-8) · `erc_checks/src/project.rs`,
  `berc/src/main.rs`, `berc/tests/check.rs`
- 📋 `RPT-21` Mark findings as found by hand-written rules or by AI
- 📋 `RPT-26` Passive calculators: leakage at a voltage and temperature per technology, electrolytic life with ripple
  self-heating (10 K rule wet, ×10 per 20 K polymer), resistor drift budget (TCR, load life, VCR), NTC self-heating,
  pulse energy of a capacitor discharge or inrush against a pulse curve; library functions shared by the PAS and RATE
  checks, exposed in Python
- ✅ `RPT-22` Report of a run: design summary, every check ran / not run / planned, findings, candidates, notes,
  timing; JSON with a versioned schema (read back by `from_json`) and a text rendering (coloured on request) ·
  `erc_checks/src/report/mod.rs`
- ✅ `RPT-23` Baseline delta: a run compared with a previous JSON report marks each finding new or unchanged (by board
  and fingerprint, repeated fingerprints counted) and lists the fixed ones; with `berc check --baseline` only new
  findings fail · `Report::compare` in `erc_checks/src/report/mod.rs`
- ✅ `RPT-24` SARIF 2.1.0 output for GitHub code scanning: rule ids = catalogue ids with title and detail page as
  help, error/warning/suggestion → error/warning/note, results at the schematic file and symbol line (`sexpr::Lines`,
  `UnitPlacement::line`), partial fingerprints, baseline states, not-run checks as notifications · `erc_checks/src/report/sarif.rs`
- ✅ `RPT-25` Markdown report for a pull request comment: counts, baseline delta, findings table, fixed findings,
  candidates, not-run checks and notes folded · `erc_checks/src/report/markdown.rs`
- ✅ `RPT-27` Short finding ids: each finding gets the shortest prefix (3 characters at least) of a base32 hash of its
  board, fingerprint and state that is unique in the run (`BOM-14 #2s5`), the same while the finding is; in the
  text, JSON and Markdown reports and the cxx bridge; findings that share a fingerprint are told apart by message and
  locations, identical ones by order, so no two share an id; `berc check --only '#2s5'` and `berc waive DESIGN '#2s5'` find
  it · `erc_checks/src/short_id.rs`

## Views (`VIEW`)

- 🚧 `VIEW-1` Nets tab: power rails with their voltage, grounds, switching nodes, all nets with node count · `tabs/nets.rs`
- 🚧 `VIEW-2` I2C tab: the I2C findings, and the buses with net names, pull-ups, nodes and segments as text · `tabs/i2c.rs`
- 🚧 `VIEW-3` Style tab: the BOM and LIB findings · `tabs/style.rs`
- 🚧 `VIEW-4` Inputs tab: input and power input pins per symbol with the parts using it · `tabs/inputs.rs`
- 📋 `VIEW-5` One-pin nets and unnamed nets, click to see where they go
- 📋 `VIEW-6` Signal tracing: pick a net, follow it through parts (needs `NET-10`)
- 📋 `VIEW-7` Power diagram
- 📋 `VIEW-8` I2C device map
- 📋 `VIEW-9` Block diagram: collapse sections into black boxes, virtual harnesses
- 📋 `VIEW-10` Board-to-board diagram and connector analyzer
- 📋 `VIEW-11` Reverse/flip insertion visualiser: which net lands where
- 📋 `VIEW-12` List of interfaces
- 📋 `VIEW-13` Schematic viewer from the netlist (floating nodes placed input to output), or on top of the imported schematic
- 📋 `VIEW-14` Power state view: shade parts that are off
- 📋 `VIEW-15` Parasitics and internal circuitry (transformers, transistors, passives, IC pins)
- 📋 `VIEW-16` Alterations: parts recognised as MCUs, pins converted to tristate, changes from config files
- 📋 `VIEW-17` Pedantic review mode: each net with its parts, expanded to the whole interface, power domains
  coloured, voltages / currents / frequency shown (derived or entered), approve or reject, comments by audience
  (to/from firmware, mechanics, EE)
- 📋 `VIEW-18` Highlight the selected net in KiCad, or in the browser for Altium 365
- ✅ `VIEW-19` Footprint review tab: a library symbol's footprint drawn over its datasheet drawing, Accept writes
  the review hash into the symbol (`TOOL-8`, `TOOL-9`). The symbol from a board's or project's list (`fp::todo`,
  those to review first, Next to review) or a symbol library (`.kicad_sym`, `.kicad_symdir`, a `sym-lib-table`
  nickname), each row with its status; its footprint the library footprint its `Footprint` field names, a symbol
  without one or not found refused with the reason. A `.kicad_mod` alone or a board footprint is a preview,
  Accept disabled with the reason; a board footprint is compared with its library file. The datasheet from the
  symbol's `Datasheet` field's file, a local library search command
  (queries from the datasheet file name, a part name in its URL, the `Mpn` fields, the value), or a file picker;
  read and drawn by hayro (pure Rust) on its own thread, the PDF standard fonts from Liberation or egui's font; a
  page search by words finds the land pattern page. Scale by a ruler along a dimension (or the page's own
  `SCALE: 20X`), its ends snapping to the drawing's lines from the PDF's vector paths (line ends, crossings, onto a
  line; each coordinate on its own on a level ruler; Alt: free), the dimension's number between its ends offered
  as a chip (`D`), footprint moved, turned, mirrored, opacity, blink, blend mode (normal, multiply, screen,
  difference: a wgpu shader reading the page), the page itself invertible (white-ish on black, `I`, a setting for
  the default too). Three views, one at a time (a radio choice, `C` cycles through them), each what the board
  makes on that layer filled in its one colour: copper (pads, copper graphics, vias; red), mask (the openings
  only; pink), paste (the apertures only; gray); holes and pad numbers over every view; back pads (the back
  side in the same views), courtyard, fab, silk and board edge each by its checkbox; colours are settings only,
  no picker in the tab. Accept disabled with its reason
  until a row with MPNs and a footprint is picked, a part source is set (`parts_source`) and the scale is set on the
  page shown, asks first with its dry run (what the review covers, alone or by family, the references, the MPNs
  left out; Enter records, Esc not; the symbol's `Footprint` for an override as a checkbox, a warning per file
  whose KiCad lock file is held, naming it), records the review in the part source and refreshes the board's parts
  snapshot (`fp::accept`), reads the list again, copies the hash, keeps the review. The list is a board's footprint
  hashes and covers (`fp::todo`), the board's copy shown, or a symbol library's symbols (`fp::check_libraries`). Found datasheets in a panel of their own, the first
  opening by itself; another part opens its own datasheet or closes the last one. Keys for each step, each a
  setting and named in a help line: F full width, R the ruler at one end and the other, Z zoom on each ruler end
  to place it exactly and back to type its length (the ruler snapped level unless Shift or the setting; S: a box in the middle of the canvas, the number large), T turn, X mirror, B blink, C copper/mask/paste, I invert. Four
  modes on a bar above the canvas, each with its key, the one on highlighted and named first in the help line:
  Move (`M`), Scale (`R`; back to Move once the scale is set), Measure PDF (`E`: the ruler on the drawing's lines)
  and Measure footprint (`G`: the ruler on the pads' centres and the side middles of rect and roundrect pads); a
  measurement goes into the review note as `M1 = 1.234 mm`, an end moved changes its value, the ruler shows dx and
  dy; Esc, `M` or a mode's key again go back to Move; the scale's ruler waits while measuring. Mask and paste openings of each pad drawn by their margins; a package's vias (round plated pads,
  thermal vias) drawn as vias, in the hash as pads. Settings in `config.toml`
  (`[footprint_review]`), usage signals `app fp-review ...` · `better_erc_app/src/tabs/footprint_review/`,
  `better_erc_app/src/settings.rs`
- ✅ `VIEW-21` Footprint review notes: a note field above the canvas (Enter over the canvas gives it the keyboard, a
  pie slot too), Enter or Add appends the note to a Markdown file (a setting, `footprint-review-notes.md` beside the
  project or library by default) with the symbol, the footprint, the datasheet as the document library names it (`tpm
  d DS13560 rev6`: number and revision, else the words that open it, else the file; the name command a setting, `tpm
  lib open --json`), the page, the time and the text; a measurement goes in only by its button (`+ note` beside the ruler's label and
  beside the 3D view's measurement, a row in the Measure section) as `M1 = 1.234 mm`, numbered as added (`VIEW-19`) · `better_erc_app/src/tabs/footprint_review/notes.rs`, `mode_tests.rs`
- ✅ `VIEW-22` Footprint review, select and save as DXF: a fifth mode, Select (V), picks the PDF's own pieces (each
  subpath: line, polyline, arc or curve, closed shape; a click toggles one, inside a filled shape counts, a drag
  selects by box, Shift adds), drawn highlighted; Save DXF (W, a button, a pie slot) writes them as R12 ASCII (LINE,
  ARC, CIRCLE, POLYLINE, written here) in the footprint's mm, its origin and rotation the footprint's placement, so
  KiCad's Import Graphics at 0, 0 drops it over the pads; Béziers on a circle become arcs and circles, others
  polylines within a tolerance (a setting); the file `<symbol>-p<page>-<n>.dxf` beside the notes file, its name
  appended to the note; disabled with why until there is a selection, a scale on the page and a footprint (`VIEW-19`,
  `VIEW-21`) · `better_erc_app/src/tabs/footprint_review/prims.rs`, `dxf.rs`, `mode_tests.rs`
- ✅ `VIEW-23` Footprint review, the 3D model and Measure model: the 3D key (`3`, a setting) swaps the canvas between
  the page and the footprint's STEP models, read on a worker thread (`fp::model::for_view`: the paths resolved and
  each model analysed as `berc fp model` does, `TOOL-12`) and placed by KiCad's transform over a 1.6 mm board with
  the front pads' copper, in vhrd_egui's `ve_view3d` (V3D-1: offscreen wgpu, orbit camera, CPU picking, SpaceMouse on
  six axes). Measure model (`O`, a sixth mode) picks two faces or edges and measures on their exact B-rep kinds
  (`erc_step::measure`): plane to plane, angle, axis to axis (pitch), plane to axis, plane to point, diameter, edge
  length, point to point; drawn on the view and written into the review note as `M3 = 1.270 mm (pitch, axis to axis)`
  (`VIEW-21`); the face or edge under the pointer named at the top. A 3D model section in the side panel, pie slots for
  both keys, usage signals `app fp-review model view 3d|page`, `model loaded`, `model measure`. Tests on a synthetic
  STEP written by `erc_step::write`, picking without a GPU and one render on it; a real file through `BERC_MODEL3D_STEP` ·
  `better_erc_app/src/tabs/footprint_review/model3d.rs`
- ✅ `VIEW-24` Footprint review, the 3D model's views over the PDF: top, bottom, front, back, left and right views of
  the model (`VIEW-23`'s, read on its worker thread) over the datasheet page at the drawing's scale, each the
  silhouette (the projected triangles unioned by `i_overlay`) filled, outlined, with the edges seen from that side
  (hidden ones cut on a depth raster). The fill through the blend pass in every mode (normal, multiply, screen,
  difference; overlapping triangles mix in once), its own opacity and blink; colours are settings. Each view placed
  on its own (the top view first on the footprint, the others in the middle of the canvas), moved, turned and
  mirrored as the footprint is: the model view key (`K`, a setting, the mode bar, a pie slot) shows the next view,
  and Move, the arrows, `T`, `X`, `B`, the puck and the Placement section act on what the pointer is over, else what
  it was last over (`VIEW-37`; the moves switch `Q` of `VIEW-27` is gone). Measure footprint (`G`) snaps to the views' outline corners and edge ends. A Model views section in the
  side panel; usage signals `app fp-review model views moves|show|blend ...`. Tests on boxes for every side and
  hidden edges, the keys and snaps on the synthetic STEP, a real datasheet and model on the GPU through
  `BERC_MODEL_VIEWS` · `better_erc_app/src/tabs/footprint_review/modelviews.rs`
- ✅ `VIEW-27` Footprint review, the shaded 3D model over the PDF: one switch for how the model is shown, Silhouettes
  (`VIEW-24`'s six views, as they were) or 3D (`L`, a setting; a segmented button in the Model views section and the
  mode bar, a pie slot), and one for what moves, Footprint or Model (`Q`; in Silhouettes the view picked, in 3D the
  shaded model), both always in sight with their keys in the help line. In 3D, ve_view3d renders the model's parts
  (no board, no pads) shaded with an orthographic camera at the page's mm scale into a picture around the model's
  origin, which the blend pass mixes into the page in every blend mode (`blend.rs` samples it as a layer), with the
  model views' opacity and blink; placed like a view (first on the footprint, seen from the top), moved, turned (`T`)
  and mirrored (`X`). The SpaceMouse's tilt, rock and twist (as `ve_view3d::nav_turn` takes them, vhrd_egui SPM-9) and Ctrl+drag in Move turn it; when they let go it
  finishes onto the nearest of the 24 axis-aligned orientations, eased over the settings' snap time (`model_snap`;
  Alt held or snap off: the free angle). `K` turns it to the next side; Turn to buttons in the section. Sitting on
  a side, Measure footprint (`G`) snaps to that side's silhouette corners turned with it. The calibrate step now
  asks for all six motions (the puck turns the model). Usage signals `app fp-review model look|3d side|3d snap ...`.
  Tests: the sides and quarter turns found again, the picture agreeing with the silhouettes for every side and
  quarter, a screen turn in a turned or mirrored picture; on the GPU, L and Q, the body's edge at the page mm, the
  corner snap, the puck's turn landing, K, Ctrl+drag with and without Alt; a real drawing through
  `BERC_MODEL_VIEWS` (`3d:` and `turn:`) · `better_erc_app/src/tabs/footprint_review/solid.rs`
- ✅ `VIEW-28` Footprint review, hide the overlays for a moment: `H` hides the footprint over the page and shows it
  again, `J` the model (its silhouettes or the 3D model), `Space` held hides both until it is let go (all three
  settings); their places are kept, and a hidden one gives the measuring ruler nothing to snap to. The mode bar shows
  each as a checkbox with its key (Over the page: Footprint · H, Model · J, hold Space: the page alone, lit while held),
  the help line names the keys. Usage signals `app fp-review hide footprint|show model ...`. Test: the pad's pixel
  gone and back, the snap gone, J, Space held and let go · `better_erc_app/src/tabs/footprint_review/mod.rs`,
  `mode_tests.rs`
- ✅ `VIEW-29` Footprint review, Measure across: a mode of its own (`Y`, a setting; in the mode bar and the Measure
  section) whose ruler measures from the footprint to the drawing. Each end snaps to whichever is nearer, the
  footprint's features (pad centres and side middles, the model's corners as Measure footprint has them) or the
  drawing's lines (ends, crossings, lines), each within its own reach; when both are in reach Ctrl takes the other.
  Each end shows what it snapped to (`pad centre`, `line end`, `free`), the ruler never levels (that would pull an end
  off its feature), and its `+ note` writes `M1 = 1.118 mm (pad centre to line end)`. The mode bar keeps the room of
  its "back to Move" hint in every mode, so the canvas no longer jumps when a mode wraps it. Test: a pad centre to a
  line end with both ends named and the note, the nearer source and Ctrl's other, one in reach ·
  `better_erc_app/src/tabs/footprint_review/mod.rs`, `geometry.rs`, `mode_tests.rs`
- ✅ `VIEW-30` Footprint review, see-through 3D: X-ray (`U`, a setting; in the mode bar beside 3D, in the Model views
  section and in the 3D view's own right-click menu, all one switch) shows the model see-through in the 3D view and
  in the 3D model over the page: ve_view3d's X-ray (vhrd_egui V3D-4) fades the faces and draws every edge, those
  behind a face thinner and solid or dashed (`hidden_edges`, a setting; Thin or Dashed in the Model views section),
  so the inside shows for real. The edges are the model's B-rep edges from erc_step, not the triangles' sides; in the
  3D view a hidden edge picks too. Usage signals `app fp-review xray on|off`. Tests: on the GPU, the leads' inner
  edges under the body drawn over the page and the body faded; the 3D view's body faded from the mode bar's
  switch · `better_erc_app/src/tabs/footprint_review/solid.rs`, `model3d.rs`
- ✅ `VIEW-31` Footprint review, files changed on disk read again: the tab watches every file it read (`notify`,
  inotify on Linux, on the files' directories so a save by rename is seen): the board and its schematics, the library
  tables, the symbol libraries, the footprint files (`FpTodo::files`, `LibCheck::files`), the 3D models and the
  datasheet. A change is read again by itself once the file stays quiet (300 ms), and picking a symbol or a board
  footprint looks at the files first. Reload (`F5`, a setting, and a button) reads everything again, and a line
  says what and when. The view is kept (page, scale, placement, 3D camera, filters), and the review status
  follows the file. A file's stamp (length, time, content hash) decides, so what Accept wrote reloads nothing. An
  overridden footprint is reviewed from its library file (`TodoEntry::placed_file`), with a note when the board's
  copy differs. Usage signals `app fp-review reload|reload changed`. Tests: stamps, debounce and real events on a
  temp folder; in the tab, a footprint changed on disk shown with its new pad and a stale review by Reload, F5,
  picking it again and the watcher alone; Accept reloading nothing; an override read from its library ·
  `better_erc_app/src/tabs/footprint_review/watch.rs`, `reload_tests.rs`, `better_erc/src/fp/todo.rs`
- ✅ `VIEW-32` Footprint review round 8: in Move a press drags what is under it (`grab.rs`): the footprint, a
  silhouette view or the 3D model, each hit in its own frame against its extent; where two overlap the moves switch's
  pick (`Q`) wins (since `VIEW-37` the one the pointer was last over), else the topmost; the empty page pans. A double click puts the footprint's origin under the
  pointer, a double right click the 3D model's, the view not panned. Hovering outlines what a press would pick and the mode bar
  names it (`drag: the footprint`). Hidden ones are never picked or dragged, and while the moves switch's pick is
  hidden the keys, turn, mirror and the puck move the one shown (the switch shows it, the other disabled with why;
  the choice comes back when it is shown); Ctrl+drag turns only a shown model. The model onto the footprint as KiCad
  places it (`Home`, a setting; a button in the mode bar and in the Model views section): at the footprint's origin
  with its turn, seen from its side (the bottom for a footprint in bottom view), the model entry's offset, scale and
  rotation already in the model's parts; in Silhouettes that side's view shown and picked, in 3D the shaded model
  turned onto it. The model's own opacity, apart from the footprint's (Model opacity in the View section beside
  Footprint opacity and in the Model views section, one value; `model_opacity`, a setting, at first). Perspective (vhrd_egui V3D-5): the 3D view's camera
  orthographic or perspective with the field of view (`view_3d_projection`, `fov_deg`, settings; in the 3D model
  section and the view's own menu, one value), and over the page a Perspective switch for the 3D model (the mode bar,
  disabled with why in Silhouettes, and the Model views section) that says the page's mm scale holds at the board
  plane only; its picture is `1 + tan(fov / 2)` times the model's reach so the nearer parts fit, and Measure
  footprint has no model corner to snap to while it is on. Fixed: Move
  only turned the 3D model after the window lost its focus with the puck turned (spacenavd sends to the focused
  window only, so the client kept the last deflection): the puck counts as at rest from a lost focus until it
  reports again; Ctrl is read once per frame, and while it makes a drag turn the model a line on the canvas says so.
  Tests: a lost focus with the puck twisted and with Ctrl held, then a drag that moves; the two opacities apart; on
  the GPU, Home on a turned, mirrored footprint in Silhouettes and 3D (a model point landing on the footprint's), a
  press on each, on both with either pick, on the empty page, a hidden model never dragged and the keys moving the one
  shown; perspective's top edge nearer by the eye's distance, orthographic again, the 3D view's camera from the
  section's switch and the settings with its size kept · `better_erc_app/src/tabs/footprint_review/grab.rs`, `puck.rs`, `modelviews.rs`, `mod.rs`, `panel.rs`,
  `solid.rs`
- ✅ `VIEW-33` 🐛 fixed: the SpaceMouse moved the 3D model and the page at once (a slide always has some twist in
  it). The puck drives one thing (`PuckMoves`, `Tab` switches): on *the page* its slide pans the view and nothing on
  the page moves or turns; on *a thing* it drives what is under the pointer, as a drag picks it, else what the
  pointer was last over (`VIEW-37`): its slide moves it, and tilt, roll and twist turn it when it is the shaded 3D model; the page
  stays. The thing is picked as the puck leaves rest and kept until it rests again, so moving it away from under the
  pointer never hands the motion to another. Push and pull zoom the view in both. The pie's centre names the thing
  (`Move 3D model`), the controls and the help line say what the puck moves. Tests: page, Q's pick, the thing under
  the pointer kept · `puck.rs` (`puck_nav`, `puck_target`), `puck_tests.rs` (`the_puck_drives_one_thing`)
- ✅ `VIEW-34` Footprint review, the puck carries what a drag holds: while a mouse drag in Move holds the footprint, a
  silhouette view or the 3D model, the puck pans and zooms the page (whatever `Tab` switched it to) and the held thing
  is moved by as much as the page point under the pointer moved, so the same spot of it stays under the pointer at
  the page's scale, the way an item held while scrolling stays in hand; the wheel's zoom does the same. Letting go
  drops it there. A ruler end held by a drag already follows the pointer. Test: held in both puck switches, a slide
  and a pull keep it under the pointer, the page panned under it, dropped where it was carried · `mod.rs` (`held`,
  `carry`), `puck.rs` (`puck_nav`), `puck_tests.rs` (`the_puck_carries_what_a_drag_holds`)
- ✅ `VIEW-35` Footprint review, the footprint's centre: the centre cross drawn with long thin arms along the
  footprint's own X and Y, turned and mirrored with it (`centre_cross_px`, a setting, 40 screen points; Settings →
  Footprint centre), and while the footprint moves (a drag, the arrows, the puck, carried by the puck under a drag)
  its centre snaps to the drawing's lines as a ruler end does (a line's end, two lines crossing, else onto a line,
  within the line snap's reach), the target drawn as the ruler's. The move keeps where it would be unsnapped, so a
  drag or a run of arrow presses pulls it off once out of reach; anything else that moves it starts afresh. On by
  default (`centre_snap`, a setting, how it starts); `.` and *Centre snap* in the mode bar switch it, the help line
  says which; Alt held frees a move. Usage signals `app fp-review centre snap on|off`. Tests: a drag onto the
  dimension's corner and the target shown, the arrows along the line, Alt, the key and the button; the puck onto a
  line and free with Alt · `centre.rs`, `mod.rs`, `puck.rs`, `mode_tests.rs`
  (`the_footprint_centre_snaps_to_the_drawing`), `puck_tests.rs` (`the_puck_snaps_the_footprint_centre`)
- ✅ `VIEW-36` 🐛 fixed: the "3D model · side" name over the page was drawn over the corner of the picture the model
  is rendered in (the model's reach all round, `1 + tan(fov / 2)` times that in perspective), far from the model.
  Now the model's box (its parts' bounds) is projected through the picture's camera and its placement onto the
  screen, and the name sits just over that box's top left corner, following its place, turn and zoom; a silhouette
  view's name over the top left corner of its outline box on screen (`label_corner`). Test: on the GPU, the name at
  the body's corner, and at its new corner after a quarter turn · `solid.rs`, `modelviews.rs`
- ✅ `VIEW-37` Footprint review, no selection to make: `T`, `X`, `B`, the arrows, the SpaceMouse and the Placement
  section act on what the pointer is over (the footprint, a silhouette view, the 3D model), else on what it was last
  over (`FootprintReview::aimed`), marked by a dashed outline while the pointer is off the canvas; the aim follows
  the pointer only as it moves, so a view the model view key just showed stays aimed; where two overlap the one
  last over wins. The moves switch (`Q`, its segmented button, its pie slot, the View picked chips) is gone; hiding
  one (`H`, `J`) reaches the other. Tests: keys on the footprint and the model, the empty page, off the canvas,
  the puck off the canvas · `grab.rs`, `modelviews.rs`, `puck.rs`, `solid.rs`, `puck_tests.rs`
- ✅ `VIEW-38` Footprint review, projections on a right click: a right click on the 3D model or a projection opens
  Add projection (top, bottom, front, back, left, right) once egui's double click time is over, so a double right
  click still brings the model (`VIEW-32`); the side picked is added under the pointer and aimed at, a drag places
  it. On a projection the menu also offers Remove this view. The projections are one list (`ModelViews::views`, at
  most `VIEWS_MAX`, a side may repeat), drawn in both looks over the 3D model and saved with the row's view; the
  Model views section's chips add or take off each side. Tests: add, place, remove, Escape and double right click;
  the per-datasheet view keeps them · `projmenu.rs`, `modelviews.rs`, `grab.rs`, `perdoc_tests.rs`
- ✅ `VIEW-26` Footprint review, datasheets by MPN: a table in the Datasheet section with each `Mpn` field of the
  symbol, the library document that covers it (mx3_api_lab's `by_mpn`, `/lib/by_mpn`, over the mx3 connection and
  this computer's library folders, `mx3lib.rs`; one lookup per MPN per session, on a worker thread) and its review
  state from the part source's reviews (reviewed, reviewed elsewhere, stale, not yet). Each document shows how it
  was found (`link`, `source`, `name`, or the coverage ways `cover`, `family`, `pattern`, `text`,
  P2527#25nov-1839); a document taken back (`mx3 lib uncover`) is not among the answers. A click opens the
  document with its review's view, else the page search; an MPN without a document says why and fetches it
  (`library_fetch`, `mx3 lib fetch --mpn`), then asks again. Usage signals `app fp-review mpn datasheet|fetch`.
  Tests on a fake lookup and fetch, and on mx3_api_lab's client against `erc_fake_mx3`, one per coverage way ·
  `better_erc_app/src/tabs/footprint_review/mpndocs.rs`, `mx3lib.rs`
- ✅ `VIEW-39` Footprint review, `mx3:` datasheet links: a `Datasheet` field `mx3:${Mpn1} ${Mpn2}` (mx3's
  handler of KiCad's Show Datasheet, mx3 `docs/kicad-datasheet.md`) makes the library search ask for the part
  numbers it names first, its references filled from the symbol's fields; a path or URL field searches as before.
  The reader is `erc_parts::mpn::mx3_link_mpns` · `better_erc_app/src/tabs/footprint_review/mod.rs` (`field_queries`),
  test `an_mx3_datasheet_link_searches_its_part_numbers`
- 🚧 `VIEW-20` Footprint review on a SpaceMouse, through spacenavd (vhrd_egui `ve_spacemouse`, pure Rust): the puck
  pans the page in screen points (one speed at every zoom) and zooms the view about the pointer, or moves the
  footprint (`P` switches); a tap of the left button lays the ruler, of the right one switches what the puck
  moves; held, pie menus with the canvas' actions (left: page and ruler, right: footprint, both: Accept and Next
  to review), each slot named with its key, a disabled one saying why; Accept's question answered by the taps.
  Keys and slots are one set of actions; new keys `A` Accept, `N` Next to review. The mapping is the shared
  `spacemouse.toml` through ve_spacemouse's settings panel (vhrd_egui SPM-5: Calibrate…, where each value comes
  from, Save to every folder or this project); the old `[spacemouse]` of `config.toml` moves there once at start
  (`settings::move_spacemouse`, tests on a copy of a real file through `BERC_SPACEMOUSE_COPY`). Tests on a fake
  spacenavd socket. Missing: a try on the device · `better_erc_app/src/tabs/footprint_review/puck.rs`,
  `puck_tests.rs`, `settings.rs`, README "With a SpaceMouse"

- ✅ `VIEW-25` The footprint review's side panel on vhrd_egui's property-panel widgets (`ve_theme::props`, vhrd_egui
  THM-17): a pane whose bar keeps Accept and Next to review in sight while the sections scroll; the sections fold and
  say on their header what they hold (the symbol, the datasheet and page, the layer and blend, the scale, the last
  measurement, the placement, the review status, the notes file, the SpaceMouse): Symbol and footprint (the open
  buttons, the symbol list with its status column, the symbol's and the footprint's facts), Datasheet and page (the
  page search's hits as one choice), View (copper, mask or paste and the blend as one choice each, the layers and
  blink and invert as chips, opacity as a number to drag), Ruler and scale, Measure (new: start a measuring ruler,
  its length and dX, dY, what went into the note), Placement (new: the position in mm as X and Y fields, the
  rotation in degrees), Review, Notes (new: the notes file and the last note), SpaceMouse, Settings. Nothing the old
  panel had is lost; each disabled control says why · `better_erc_app/src/tabs/footprint_review/panel.rs`, the panel
  rendered by `panel_tests.rs`

## App (`APP`)

- ✅ `APP-1` egui app with tiles, tabs shown and hidden from the side panel, menu bar, debug window; on the
  vhrd_egui stack (egui/eframe 0.36, wgpu renderer) since P2503 · `better_erc_app/src`
- 📋 `APP-2` Sidebar with view switching; netlist load and watch status in a status bar
- 📋 `APP-3` `better_erc --version` with version, git SHA and commit time like `berc` (the app has no command line
  options at all yet), so `just deploy` can check the installed app and not only that it is on PATH

- ✅ `APP-4` The vhrd look in the whole app: `ve_theme::setup` (IBM Plex, the brand's dark and light styles, following
  the system's choice) with the phosphor icon fonts behind it; the tab list keeps each name on one line and a design's
  path no longer pushes Close out of sight. The PDF and canvas colours stay settings. Every tab rendered in dark and
  light by `main_window/look_tests.rs` · `better_erc_app/src/main_window.rs`
- ✅ `APP-5` The colours follow the desktop theme (vhrd_egui THM-18, `ve_theme::Look`): omarchy's accent in both
  styles, its background and text in the style of its mode, a theme switch shown at once; no desktop theme, the
  brand's. The menu bar's *Colours* menu chooses the desktop theme, the brand or a fixed accent, says which theme and
  file it follows, and saves the choice in the settings file (`colors`). The SpaceMouse pie takes the same accent.
  Tested with a synthetic Tokyo Night: the colours and the menu, pictures with `BERC_LOOK_SNAPSHOT` ·
  `better_erc_app/src/main_window.rs`, `main_window/menu_bar.rs`, `settings.rs`, `main_window/look_tests.rs`
- ✅ `APP-6` The app starts from the desktop's launcher: `deploy/better_erc.desktop` (Exec `better_erc`, the icon,
  `StartupWMClass=better_erc`) and the 256 px icon, installed by `just install` (`just launcher`: into
  `~/.local/share/applications` and the hicolor icons, then the desktop database), as vhrd_egui's app template does.
  The window carries the app id `better_erc` (`APP_ID`), so the dock groups it with the launcher; the saved state
  stays where it was (`STORAGE_NAME`). A test keeps the file's class, icon and command on the app id ·
  `better_erc_app/deploy/better_erc.desktop`, `src/main.rs`, `src/lib.rs`, `justfile`
- ✅ `APP-7` The menu bar starts with the shared brand strip (vhrd_egui THM-19, `ve_theme::topbar::Brand`): the
  app icon (`assets/icon-256.png`, decoded with `ve_basics::load_icon`), the "Better ERC" wordmark and the
  version badge, which opens the app menu (vhrd_egui BAS-4) — about, build, and *Reset storage to defaults…*,
  which puts the tabs layout and the debug window's flag back to their defaults ·
  `better_erc_app/src/main_window.rs`, `main_window/menu_bar.rs`

## Tools (`TOOL`)

- ✅ `TOOL-1` PnP compare between two files; on the board model it compares any two layouts (two PnP files, two
  boards, a board and its PnP file) by reference: position, rotation modulo 360, side, value, package, with
  tolerances; a board against a PnP file in the PnP frame (origin page or aux, y up, footprints excluded from
  position files left out); `berc diff --pnp A B` with each side's footprint and test point count, text or JSON,
  exit 1 on a difference · `erc_model/src/placecmp.rs`, `better_erc/src/diff.rs`, `berc/tests/diff.rs`
- ✅ `TOOL-15` `berc diff --pnp --exclude-dnp` and `--exclude-from-bom`: the board side also without its `dnp` and
  `exclude_from_bom` footprints, as the PnP file was exported; the summary line and JSON `excluded` count what was left
  out · `erc_model/src/placecmp.rs`, `better_erc/src/diff.rs`, `berc/tests/diff.rs`
- ✅ `TOOL-16` `berc probe-access PROJECT [--format json]`: per net and board side, the pads a hand probe reaches it
  at (pads with copper and mask there; one series part away as `series`): test points; connectors from a pad pitch of
  `--connector-pitch-min` 1.27 mm, USB, HDMI, RJ45, card, FPC and coax never; two-terminal passives from
  `--passive-size-min` 0402; other parts from a lead pitch of `--part-pitch-min` 0.65 mm; never a pad under a body
  (QFN, DFN, SON, LGA, BGA, an exposed pad). Also its pad count, rail or ground, and its vias with the sides they
  reach ([docs/probe-access.md](docs/probe-access.md)) · `better_erc/src/probe.rs`, `better_erc/src/probe/part_pad.rs`,
  `better_erc/tests/it/probe.rs`, `better_erc/tests/it/probe_parts.rs`
- ✅ `TOOL-17` `mx3:` datasheet links in `berc fp todo`: an entry's `datasheet` is the link with the symbol's fields
  filled in (`mx3:E-1`), a reference with no field left as it is; paths and URLs as written. No check reads the
  `Datasheet` field, so the checks take `mx3:` links as any other text; no export writes a Datasheet column ·
  `better_erc/src/fp/{todo,library}.rs`, `erc_parts/src/mpn.rs`, `berc/tests/fp.rs`
- 📋 `TOOL-2` Schematic vs layout match (catalogue `LAY-1`)
- ✅ `TOOL-3` Readable git diffs: `berc textconv` prints a `.kicad_sch` / `.kicad_pcb` as sorted text without UUIDs
  or coordinates (`--with-geometry` adds them), and a `.kicad_pro` as dotted-path settings with named lists and
  KiCad-default-looking settings folded per section, the fold line itself carrying no count so a newer KiCad's
  extra defaults don't move it (`--all` shows them); a few comma-joined settings KiCad rebuilds from a set, not a
  sequence (`schematic.used_designators`), are sorted naturally so a plain re-save alone never reorders them. A
  `.kicad_sch`'s `lib_symbols` print each library symbol's fields (`Datasheet`, `Footprint`, `Mpn1`, ...) as readable `Name=value` lines, a hash for the rest (pins, graphics, sub-symbols); for git's
  `diff.kicad.textconv` · `berc/src/sch.rs`, `pcb.rs`, `pro.rs`, README "Readable git diffs"
- ✅ `TOOL-4` `berc` CLI basics: `--version` with version, git SHA (`-dirty`) and commit time (`berc/build.rs`); shell
  completion for bash, zsh and fish (`COMPLETE=bash berc`, file paths completed), told in `--help`; colour in help
  and errors only on a terminal and never with `NO_COLOR`; `textconv` output always plain (git colours the diff).
  No progress bar for `textconv` (one file in milliseconds); `berc check` and `checks list` show a spinner on stderr
  after two seconds, only on a terminal · `berc/src/main.rs`, `berc/src/progress.rs`, `berc/tests/cli.rs`
- ✅ `TOOL-5` The catalogue from the shell: `berc explain ID` (the detail page section of any catalogue check as plain
  text or Markdown) and `berc checks list` (every catalogue id, `--tier`, `--status ran|not-run|planned` with
  `--project`, text or JSON); completion of check ids, categories, needs and the variants of the design in the
  current directory, each with a help text · `berc/src/main.rs`, `berc/src/complete.rs`, `erc_checks::list_for`
- 🚧 `TOOL-6` The library facade: crate `better_erc` re-exports `erc_model`, `erc_kicad`, `erc_import`,
  `erc_analysis` and `erc_checks`, with the run entry (`Project`, `check_path`, `CheckRun`, `Verdict`) and the report
  types at the top and `diff::pnp`; berc and the app depend on it alone. Missing: `Workspace` and a watching
  `Session` (architecture 5.2), queries, waivers · `better_erc/src/lib.rs`
- 📋 `TOOL-7` Drawing house style: `berc` measures the drawing habits of every schematic under a folder (power and
  ground orientation, grid, label alignment and scope, field and label direction, text sizes, paper size, fill and
  centring, title blocks, notes, connectors at the edge, DNP, hand-set colours) and prints the table of
  [docs/drawing-guide.md](docs/drawing-guide.md#house-style-measured), per sheet with `--sheets`; on `NET-26`
- ✅ `TOOL-8` Footprint review on (footprint hash, MPN) pairs: a versioned review hash (`fp1:` and 16 hex digits)
  of what a review checks against the datasheet (pads with every property, copper, mask, paste, courtyard and
  `Edge.Cuts` graphics, zones and keepouts, clearance and mask settings; not silk, fab, texts, the 3D model or the
  placement), over a canonical text that a re-save, a reorder or a placement never changes (100 nm grid, sorted
  items, arcs and polygons in one form, symmetric pads by their shape, KiCad's left-out defaults left out);
  `berc fp hash FILE.kicad_mod` and `berc fp hash BOARD.kicad_pcb REF` print it, `--canonical` the text. A review is
  kept in the part source (`Source::accept`, `FileSource` writes its file, `Mx3Source` records it in mx3's
  `PART-6` store), covering MPNs alone or families by decoding (`Cover::family_of`: scheme and `case_eia`/`package`), and
  the parts snapshot holds per library footprint hash and MPN the covering reviews (`CFG-9`). A board footprint is
  reviewed as the library footprint it names (`fp::reviewed`, through `--footprints` and the `fp-lib-table`; as
  placed, marked so, when no library file is found), in check, todo, accept, the parts snapshot and the app. `berc fp check
  [PROJECT]` judges each board footprint from the snapshot (`fp::pairs::judge`): ok when a review of its hash now
  covers every MPN of its part in every variant it is fitted in; changed, other version, not in lock, partial,
  uncovered, no MPN, no symbol, not fitted and board-only (not failures); a board copy that differs from its library
  footprint its own finding, never signed, naming the settings it differs in (`fphash::differences`: the
  footprint's and each pad's margins, clearance, thermal relief, zone connection; other pads, graphics, zones
  counted); the board setup's margins said once, as no footprint's difference; `--details` the covering reviews; no snapshot: exit 2 naming `berc parts
  refresh`. `berc fp check --lib LIB --from FILE` judges every symbol of a symbol library that names its MPNs,
  its library footprint's hash against the source's reviews: ok, changed, other version, partial, uncovered,
  missing, unjudged (no `--from`), no MPN and no footprint (not failures). `berc fp todo [PROJECT]` (`fp::todo`):
  one entry per library footprint hash and cover (a family, else one MPN) with its MPNs and references, review order
  (changed, other version, uncovered), then what can't be reviewed yet (not in lock, unknown MPN, no MPN), reviewed
  ones with `--all`; the text one line per footprint hash (`FpTodo::by_footprint`) with its entries under it and
  the facts its parts differ in (`fp::FactTable`); JSON with the covering and earlier reviews (`covered_by`, `other`, `reviews`), the library
  footprint file and hash, the datasheet and the files read. `--symbols` and `--footprints` put libraries ahead of
  the tables. Nothing is stored on symbols: the `Footprint_Review` field and its review lines are gone, not
  migrated · `erc_model/src/fphash.rs`, `erc_parts/src/source.rs`, `erc_parts/src/lock.rs`,
  `better_erc/src/fp/pairs.rs`, `check.rs`, `library.rs`, `todo.rs`, `berc/tests/fp.rs`, README "Footprint review"
- ✅ `TOOL-9` `berc fp accept PROJECT REF... --from FILE`: a review of the references' one review hash recorded in
  the part source (`fp::accept` through `Source::accept`), then the project's parts snapshot refreshed. Covers by
  default every MPN of their parts, each by its family where it decodes, else alone (an MPN the source lacks with no
  family left out, named); `--mpn` and `--family-of` pick instead. `--hash --footprint-id` reviews a footprint by
  hash (a library footprint). Where it was made: `--doc NO@REV`, `--pdf`, `--page`, `--by`, `--note`; `--dry-run`,
  `--format json`. Refused, recording nothing: footprints that differ, a footprint without a symbol, a part without
  an MPN, an MPN no reference carries, a family of an MPN that decodes into none, a malformed hash · `better_erc/src/fp/accept.rs`,
  `berc/tests/fp.rs`, README "Accepting a review"
- ✅ `TOOL-10` Placed footprint overrides, shown rather than resolved silently: `berc fp check` and `berc fp todo`
  name a board footprint placed under a different `Lib:Name` than its symbol's own `Footprint` field (a library
  migration half done, or a deliberate per-instance override), naming both (`FpEntry::footprint_overridden`,
  `TodoEntry::overridden`); a footprint placed with no library nickname at all is not an override, a legitimate
  case `library_footprint` already fell back on. The app's Footprint Review tab reviews the footprint as the board
  places it, the override noted on the canvas rather than left unsaid. `berc fp accept --footprint LIB:NAME` (and the app's Accept confirmation, a checkbox offering the placed
  one) also sets the library symbol's own `Footprint` to it, through `IMP-19`'s writer, into the library and every
  schematic copy; refused when references of more than one symbol are accepted together, one value can't hold for
  several. A setting lists the library nicknames a symbol and its footprint may be in (`--allow NICKNAME`,
  repeatable, an exact name or a `*` prefix; the app's `[footprint_review] allowed_libraries`), default none (no
  rule); `berc fp check --lib` and `berc fp todo` report any other
  (`SymbolEntry::symbol_library_disallowed`/`footprint_library_disallowed`) · `better_erc/src/fp.rs`,
  `better_erc/src/fp/todo.rs`, `better_erc/src/fp/library.rs` (`lib_allowed`), `berc/src/main.rs`,
  `better_erc_app/src/tabs/footprint_review/mod.rs`, `better_erc_app/src/settings.rs`, `berc/tests/fp.rs`
- ✅ `TOOL-11` Where a footprint review was made, kept with the review in the part source: the document number and
  revision, the PDF's blake3 from the document library's catalog (mx3_api_lab's `/lib/docs`, VIEW-26), the page,
  the scale, the footprint's placement, the reviewer (a setting), the day and the review note. The review tab's
  Accept asks which MPNs the datasheet covers, alone or by family: those in the PDF's text or covered by a review
  made on it, not one a review on another datasheet covers; none of them in the text: every one not covered yet.
  A board's list has one row per footprint hash: under the picked row the families and MPNs still to review and
  how their parts differ (the facts of the parts snapshot whose values differ, one line per MPN; the shared ones
  folded), so one Accept covers every variant a footprint does not care about. Opening a
  reviewed row opens the recorded PDF (by its hash, else its document number, resolved against this computer's
  library folders) and restores page, scale and placement; a review of an earlier hash or a PDF not found is
  said. Each datasheet keeps
  its own view per row (page, zoom, scale, placements, ruler, note), saved with the tab: switching datasheets and
  back finds each as it was left; a review recorded since wins · `better_erc_app/src/tabs/footprint_review/recorded.rs`,
  `rows.rs`, `docview.rs`, `docindex.rs`, `perdoc_tests.rs`, README "Where a review was made"
- ✅ `TOOL-12` `berc fp model PROJECT|LIBRARY|FILE [NAME...]`: each footprint's 3D models read and measured
  against it (`fp::model`). Each `(model ...)` entry resolved (`IMP-21`), read (`IMP-20`, a file shared by footprints
  read once) and placed with KiCad's transform (scale, then rotation about x, y, z by the negated angles, then the
  offset; on a board the side's flip, the footprint's rotation and position: `placement`, `board_placement`), held to
  0.01 mm against `kicad-cli pcb export step` on a board with offset, turned, scaled and back-side models. Reported in
  KiCad's 3D frame of the footprint (y up): the unit, parts, faces and reader warnings; extents, height above the
  board and depth below it; the model's middle against the pads'; how far it reaches out of the courtyard (every
  vertex against the courtyard's outline); the leads on the pads (the bottom 0.2 mm seen from below, counted on a
  grid against each pad's copper). Findings `LIB-22` to `LIB-28` (missing, out of the courtyard, a pad without a
  lead, scaled, not in mm, an odd angle, no model shown); text or `--format json`, `--details` for each pad and every
  warning, exit 1 on a warning. The footprint outline module (pad copper, graphics) moved from the app into the
  library (`fp::outline`) for it · `better_erc/src/fp/model.rs`, `better_erc/src/fp/outline.rs`,
  `better_erc/tests/model.rs`, `berc/tests/fp_model.rs`, `erc_step/src/write.rs`, README "3D models against the
  footprint"
- ✅ `TOOL-13` `berc place-fields PROJECT [--sheet NAME] [--write]`: the fix side of `DRAW-9` and `DRAW-34` for symbol
  fields. Each symbol whose shown fields overlap something or come closer than the clearance margins gets the first
  layout that clears them, judged by the checks' own pair tests (a wire through a column and the sheet frame counted
  too): rating fields touching a power symbol hidden in place (closeness alone does not move a column that fits); a
  column (Reference, Value, the rest top to bottom), upright, justified toward the body, its lines one pitch apart
  whatever the text size; for a
  packed two-pin part (R, C, D, L, FB; its column does not fit in the gap to a neighbour's body or settled fields)
  Reference and Value at its ends, the rest hidden, beside a horizontal part's axis or centred above and below a
  vertical one where clear; a column shortened by its last rating fields; else the least bad, in up to three passes
  over a sheet (`erc_checks::place`). Only a rating that holds its default is ever hidden: a resistor's
  Package and Power, a capacitor's Package, Dielectric and Voltage, at the project's `DEFAULT_R_PACKAGE`, `DEFAULT_R_POWER`,
  `DEFAULT_C_PACKAGE`, `DEFAULT_C_DIELECTRIC` and `DEFAULT_C_VOLTAGE` text variables (`FieldDefaults`); a rating
  without its variable is never hidden.
  `drawing.fields.hide_defaults=always` hides every shown default rating first (`plan_default_hides`), then the
  placer runs on the design without them. The layout follows the `drawing.fields.*` settings (pitch, body gap, step,
  gap_max, ends_raise; declared on `DRAW-34`): a column or packed part's ends clear of everything but off that
  style (a column slid off the middle of its side counts) is placed again where it conflicts no more, on its own side first. Sides by part: a horizontal two-pin part
  above, below, right, left; others right first; a one- or two-pin part tries every slide on a side before the next;
  a column above or below is centred on the body. A two-pin part counts as packed when its centred column across
  its axis overlaps a neighbour's body, or something settled on both sides. Field text is never turned. What still overlaps is reported per check once the
  sheet is placed. Written with a formatting-preserving edit of each field's `(at ...)` and justify, `(hide yes)`
  where the file's version keeps it, the symbol's `fields_autoplaced` dropped (`erc_kicad::fields`); the counts before
  and after come from the edited files read again (`Project::reopen_with`) · `erc_checks/src/draw/place.rs`,
  `erc_kicad/src/fields.rs`, `better_erc/src/place.rs`, `better_erc/tests/place.rs`, README "Placing fields"
- ✅ `TOOL-19` `berc fix datasheet-links PROJECT [--write] [--symbols DIR]`: the fix of `LIB-30`. A placed symbol's
  stale `mx3:` link becomes `mx3:` and a reference to each of its MPN fields (`erc_parts::datasheet::link_of`); a
  `lib_symbols` copy whose `Datasheet` is an `mx3:` link takes the library symbol's text. Dry run by default;
  `--write` refuses while KiCad holds the `.kicad_pro` or a `.kicad_sch` (`erc_kicad::lock`) ·
  `better_erc/src/datasheet.rs`, `berc/tests/check.rs`, README "mx3: Datasheet links"
- 🚧 `TOOL-20` better_erc inside KiCad: crate `better_erc_cxx`, a cxx bridge whose `berc::check(project, edited, units)` runs
  every check on the design with the editor's unsaved sheets in place of their files (`Project::open_edited`) and
  returns the violations no waiver covers as plain structs; errors and panics reach C++ as `rust::Error`. A KiCad
  fork links it into eeschema and shows the violations as ERC markers · `better_erc_cxx/src/lib.rs`,
  `erc_checks/src/project.rs`

## Code generation (`GEN`)

- ✅ `TOOL-14` `berc fields sync PROJECT [--write]`: the display fields of resistors and capacitors from
  `parts.lock.toml` (`CFG-9`): `Voltage` and `Power` the lowest rating over all MPNs of a part (whole mW below
  1 W, V; stated as `BOM-12` reads them, shared code in `erc_checks::component`), `Dielectric` the worst code (the
  order `BOM-12` uses), `Package` the case every MPN shares. A field equal to the board default (`DEFAULT_*` text
  variables) is removed; a part without the field and off the default gets one, placed as `place-fields` places a
  symbol's fields; only those fields change.
  An MPN without the fact, or MPNs that disagree on `Package`, leave the field alone and are listed. Dry run by
  default; the `.kicad_sch` edit keeps every other byte (`erc_kicad::fields::edit_values`). After `--write` the
  `BOM-12` display findings are gone on the same snapshot · `erc_checks/src/fields_sync.rs`,
  `better_erc/src/fields.rs`, `better_erc/tests/it/fields_sync.rs`, README "Display fields from the snapshot"
- 📋 `GEN-1` GPIO init from the netlist: embassy, RTIC, raw registers
- 📋 `GEN-2` Clock config
- 📋 `GEN-3` PCB revision aware code, BSP-like crates
- 📋 `GEN-4` Config of what to generate and where

## Collaboration and commercial (`BIZ`)

- 💡 `BIZ-1` Net by net review: approval, vote, seen by
- 💡 `BIZ-2` Previous revisions: who reviewed what, likes and dislikes
- 💡 `BIZ-3` Advanced reports in a paid tier
- 💡 `BIZ-4` Paid tier with more parts in the database
