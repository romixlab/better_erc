# The board model

Every importer of better_erc fills one board model, the crate `erc_model`, and every analysis and check reads it. This page is for anyone who reads a design from Rust or works on an importer: it shows what the model holds, how each fact keeps its source, and how the KiCad reader builds the model the way KiCad itself would. The other importers are on [their own page](importers.md).

## Reading a KiCad project into the model

The KiCad reader, the crate `erc_kicad`, turns a project into a `Design`. A short program that lists the nets of a board and how many pins each connects:

```rust
use better_erc::model::{DirFiles, ImportOptions};

let files = DirFiles("hw/board".into());
let imported = better_erc::kicad::project::read(&files, "board.kicad_pro", &ImportOptions::default())?;
let board = &imported.design.boards[0];
for net in &board.nets {
    println!("{} {}", net.name, net.pins.len());
}
```

`imported.notes` lists what the reader read past: an element of a newer format it does not know, something missing, something invalid, something known but not kept. Nothing is silently dropped and nothing panics.

To see the whole model as text, run the dump example on any project or sheet:

```console
$ cargo run -p erc_kicad --example dump -- test_schematics/sources/i2c-10_non_equal_pull_ups.kicad_sch
...
net /SCL class = Default @ sch i2c-10_non_equal_pull_ups.kicad_sch note "effective net class"
part R601 field Value = 3K0 @ sch i2c-10_non_equal_pull_ups.kicad_sch
part R601 flag dnp = no @ sch i2c-10_non_equal_pull_ups.kicad_sch
part R601 lib Device:R sheet / symbol Device:R
pin R601 2 name "" unit 1 net /SCL
...
```

Each line is one fact. The part after `@` is where the fact came from, the subject of the next sections.

## Designs, boards and ids

A `Design` is one board, or several boards joined through connectors (`links`). A `Board` holds its contents in arenas indexed by small integer ids:

| Arena | Id | What it holds |
|---|---|---|
| `sheets` | `SheetId` | a sheet instance with its page number and title block revision; a sheet file used twice is two instances, the root first |
| `symbols` | `SymbolId` | a library symbol as embedded in the schematic: pins with number, name, electrical type, alternates |
| `parts` | `PartId` | one designator with all its units, fields, flags (DNP, in BOM, on board) and per-variant overrides |
| `pins` | `PinId` | a pin instance on a part, with its net, no-connect flag and chosen alternate |
| `nets` | `NetId` | a net with its full name (`/MCU/SWDIO`, `+3V3`, `Net-(R1-Pad2)`), kind and net class |
| `labels` | `LabelId` | local, global and hierarchical labels, sheet pins, power symbols, directive labels |
| `variants`, `net_classes` | `VariantId` | KiCad 10 variants; net classes with their rules, patterns and assignments |

Adjacency goes both ways: a net lists its pins, a part its pins, and a pin names its net, so a query costs the degree of the node. Names live in one place and are built through the board: `Board::pin_name` gives `R1.2`, `Board::sheet_path` gives `/MCU/`.

The board also holds the project settings (text variables, ERC and DRC severities and exclusions, design rules), the `Layout` read from the board file, and the sheets' drawn `geometry` for the drawing checks. `SourceInfo` says what the board was read from: the tool (`kicad`, `kicad-netlist`, `altium`, `altium-pdf`, `orcad`, `pnp`), its version and the files.

### The layout

The `Layout` keeps geometry in integer nanometres, so it compares exactly. It holds the layer table, stackup and setup, the footprints with their pads, tracks and arcs, vias, zones and rule areas, the board graphics (the outline is what is drawn on the outline layer) and texts.

A layer has a `LayerRole` and the name its file gives it. The role says what it is for, whatever tool drew the board: copper with its `Depth` in the stack (`Depth::TOP`, the inner ones by number, `Depth::BOTTOM`), solder mask, paste, silk, courtyard and fabrication drawing of one `Side`, the outline, or other. Code compares roles and never names: `track.layer.role`, `pad.on(role)`, `pad.on_side(LayerKind::Mask, Side::Front)`, `via.on(role)`, `zone.on(role)`. Messages print the `Layer`, which gives the file's own name. `Layout::copper()` lists the copper layers from top to bottom. The entries of a pad's or zone's layer list are `LayerSet`s, because KiCad names several layers by one word (`*.Cu`). The names of KiCad's layers are known in one place, `erc_model::layer::kicad`.

`Layout::states` says which kinds of data the file states, as a set of `BoardData`: a placement file states `Positions` alone, a KiCad board nearly all. What a file does not state is unknown, never "none there".

Footprints link to parts by their schematic UUID path, KiCad's own link, so a re-annotation does not break it. A footprint without a path, or whose path names no symbol, links by designator. The KiCad reader adds a `Conflict` note where the path and the designator disagree.

## Facts: every value keeps its source

No attribute in the model is a bare value. A field, a part's value, a DNP flag, a pin's electrical type and a net class are each a `Fact<T> { value, source, rank, at, note }`:

- `source` is a `Provenance`: where the fact came from (see the table below).
- `rank` orders sources; each kind of source has a default rank that a user can override.
- `at` is when the source said it. Design files carry no time: their time is their commit.
- `note` says why, such as "from the Value field".

| Source | Default rank |
|---|---|
| a person (`Manual`) | 1000 |
| the better_erc project file | 900 |
| design files: schematic, netlist, board, pick-and-place file, KiCad project, a PDF's bookmarks | 800 |
| a PDF fact reconstructed by position or drawing | 750 |
| the part vendor's own data | 700 |
| a datasheet, the part database, the lab's part store | 600 |
| a distributor | 500 |
| an unreviewed language-model extraction | 300 |
| an analysis rule (`Derived`) | 200 |
| a default (`Assumed`) | 100 |

A `Facts<T>` keeps one fact per source, and a source that states the attribute again replaces only its own fact. `Facts::resolve` gives what a check sees: the highest rank, the newest on a tie, with its source. `Facts::disagreements` lists the facts that differ from the resolved one, so a conflict between sources is reported rather than silently chosen.

`Provenance::is_estimate` marks the sources a finding can only estimate from: an assumption, or a PDF fact reconstructed from where things are drawn. See [How certain a finding is](engine.md#how-certain-a-finding-is).

Identity is structure, not a fact: designators, net names, sheet paths and pin numbers are plain fields.

## Values

A part's `value` is stated by the importer from the tool's convention, with a note naming the field. `Value` is that text parsed into a `Quantity` with a `Unit` (Ω, F, H, V, A, Hz, W), or kept as text.

A bare number with a multiplier, such as `10k` or `100n`, has no unit of its own. `Value::parse` keeps it as text, and `Value::parse_as` reads it in a unit that the part class decided elsewhere, so the model never guesses a resistor from the letter `k`.

`Value::read(text, unit)` reads the whole field into a `Reading`. First comes the value: multipliers p to G, RKM notation (`4k7`, `2R2`, `3V3`), a sign, fractions such as `1/4W`. What follows it is read too: a tolerance (`1%`, `±5 %`), ratings with their own unit (`50V`, `0.1W`), a ceramic dielectric (`X7R`, `C0G`) and, after `@`, a ferrite's test frequency (`600R@100MHz`).

What parses but is odd becomes a `ValueWarning`: trailing text, an unexpected unit, a decimal comma, extra spacing, a small `r`, a redundant `R` (`10kR`), or the unit as a separate word (`4k7 Ohm`). The check [BOM-10](checks/bom/bom-10.md) reports these.

`ESeries` is the IEC 60063 preferred number series, E3 to E192. `ESeries::of(value)` gives the smallest series that holds a value (`None` for `5k` or `4.8k`), and `contains` tests one series in any decade.

## Part classes

`PartClass` (`erc_model::class`) says what kind of part a designator is:

- passives: resistor, capacitor (with `polarized`), inductor, ferrite bead;
- semiconductors: diodes with their kind, BJTs with their polarity, MOSFETs with their channel;
- connectors and switches with their kind, relays, crystals and oscillators;
- regulators with their kind, load switches, level translators with their class, isolators;
- MCUs, SoCs, FPGAs, memories, transceivers with their kind, op-amps and comparators, logic with its family;
- fuses, batteries, transformers, net ties and jumpers, test points, fiducials and mounting holes;
- `Transistor`, `Ic` or `Unknown` where the kind is not known.

A kind the source does not tell is `None`, never a guess. `PartClass::value_unit` gives the unit a value is read in: Ω for a resistor or ferrite, F, H, Hz for a crystal, A for a fuse, V for a Zener or TVS. The analysis `erc_analysis::class` decides each part's class, as [the engine page](engine.md#how-part-classes-are-decided) describes.

## Boards: layers, and what a file states

`Board::layout` is the board file: footprints, pads, tracks, vias, zones with their fills, the stackup and the graphics, in nanometres (`erc_model/src/layout.rs`). A design without a board file has none.

**Layers have a role, not a name.** A `Layer` is a `LayerRole` and the name that the source gives it. The role says what the layer is for and on which side: `Copper(Depth)`, `Mask(Side)`, `Paste(Side)`, `Silk(Side)`, `Courtyard(Side)`, `Fab(Side)`, `Outline` or `Other`. A `Depth` is the place of a copper layer in the board, from the top to the bottom. Checks compare roles and use the name in messages only, so a board from any tool is checked alike. The names `F.Cu` and `Edge.Cuts` are read in one place, `erc_model::layer::kicad`.

**A file says what it states.** `Layout::states` lists the kinds of `BoardData` the source gives: pads, nets, copper, fills, mask, paste, stackup, drills, via covers, courtyards, texts and the others. What is missing there is unknown, not absent: a placement file has no tracks because it never has them. `Silk` is the silkscreen as a drawing, and `PartSilk` says that each shape of a part is with its footprint. A check names the data it needs in its `needs`:

| Need | The check runs when |
|---|---|
| `Need::Layout` | there is a board, if only with positions |
| `Need::Board(BoardData::Copper)` | the source states that kind of data |
| `Need::Schematic` | the parts and nets come from a schematic or netlist, not from the board file |
| `Need::CurrentFills` | every zone is filled, and as the board is now |

A check whose need is not met is "not run", with the reason and what would give the data.

## The copper of a board

`Ctx::copper` gives one `BoardCopper` for each board, shared by all checks (`erc_analysis/src/board/`). It builds the graph of a net when a check first asks for it. Lengths are in nanometres as `f64`.

| Call | Gives |
|---|---|
| `net(net)` | the copper of a net as a graph: pads, vias, pours and the places where tracks meet, joined by links |
| `path(net, from, to)` | the shortest way between two pads: its length, its stretches by layer and the holes between them |
| `delay(&path)` | its delay in ps, `None` without the stackup |
| `branches(&path)`, `Branch::is_stub`, `Branch::meets_again` | what leaves the way, whether it ends at no pad, and whether it comes back to the way |
| `order(&path)` | the pads along the way, each with how far along it is and how far off the way |
| `planes(&path)` | the plane above and below each stretch, with the gaps in it, or `NotFilled` |
| `crossing(&gap)` | whether a gap is a slot, a split between two nets or the end of the plane |
| `plane_changes(&path)` | the holes after which the way runs along other planes |
| `vias_near(at, radius)`, `to_edge(pour, at)` | vias close by, and the distance to the edge of a pour |
| `along(net, within)` | the tracks of other nets that run beside those of a net |
| `stacked(net, within)` | the same on the layers above and below, up to the next copper that shields them |
| `close_to(net, other, within)` | the tracks of a net near the copper of another, on any layer with no plane between, or `NotFilled` |
| `under(net, &outline, side, &noisy)` | the tracks of a net under a part with no plane between, or `NotFilled`; a pour of a noisy net is no plane |
| `screened(a, b, at, &but)` | whether a plane lies between two layers at a place |
| `reach(pad, pad)` | from pad edge to pad edge along the copper, straight where none joins them |
| `through_pour(net, node, from, to)`, `neck(..)` | where a current enters and leaves a pour, and a place between that is narrower than it needs |
| `net_mm2(net)` | the copper of a net on all layers, mm² |
| `joined(pad)` | the tracks, vias and pours at a pad |
| `edge(pad, layer)` | the length of a pad's edge, and over how much of it copper of its net goes on |
| `to_spread(pad)` | the first via or pour along the tracks of a pad, and how far it is |
| `copper_around(net, layer, at, radius)` | the area of a net's copper near a place, mm² |
| `loop_through(&pads)` | the area and the length of a current loop through pads |

`solder` in the same folder needs no graph: `Openings` holds what is open in the mask or the stencil of a side, and `Aperture` the area and aspect ratio of one paste opening.

`Rim::of(layout)` is the edge of the board with its cutouts. `ahead(from, way)` tells how far the board goes on from a place in a direction, and `None` where the outline does not close around the place.

Where a zone has no fill, or an old one, the geometry never guesses. `planes` returns `NotFilled` with the names of the zones. A way or a loop that leads through the outline of such a zone says so in `by_outline`. A check reports neither, and writes a note.

## Fast nets

`Ctx::fast_nets` says which nets are fast (`erc_analysis/src/fast.rs`). They come from the recognised interfaces, the outputs of clock parts, the part data of Ethernet PHYs and transformers, and the `speed` of a net in the project file. No check looks for fast nets by name.

- `iter` and `get` give a `FastNet`: its role (clock, pair or data), its link and the reason it counts. `FastNet::reason` is the text for a finding, `Ctx::fast_source` its source.
- `pairs` and `pair_of` give the differential pairs. A pair with parts in series has one on each side of them.
- `groups` are the lines that one clock or strobe samples, with that clock.
- `bundle_of` tells what a net belongs to: its bus, else its pair, else the net alone. A check groups by it to say what is the same on all lines once.
- `Link::limits` gives the impedance, the skew and the length an interface allows, each with the document it is from. A limit that no document at hand sets is `None`.

`LAY-26` (`erc_checks/src/lay/lay_26.rs`) uses all of this and is the example to copy.

## Variants: what is fitted

A `View` is a board as one variant mounts it. `Board::view(variant)` makes one, and `View::base` is the design without a variant. Its `fitted`, `in_bom`, `field` and `value_text` apply the variant's DNP flags and field overrides (KiCad 10 variants, OrCAD per-variant BOMs). Analyses and checks that care about what is placed read the view, not the board. The symbol that a variant draws a part with (KiCad after 10) is in `PartVariant::symbol`; the board's pins and nets stay those of the base symbol.

## Pin maps: pins and pads with other numbers

A KiCad symbol made after version 10 can say which pad of each footprint a pin goes to, and a placed symbol can pick another map or move single pins. The importer applies the map: a part's pins have the numbers of their pads, as in KiCad's netlist, and a pin on two pads is two pins. `SymbolDef` keeps the numbers as drawn, with the maps, and `SymbolDef::pads_of` leads from one to the other. Two pins that a map sends to one pad stay two pins of that number, each with its net ([LIB-16](checks/lib/lib-16.md)).

## The canonical dump

`dump::write` renders a design as text, one fact per line, sorted and deterministic, as in the example above; `dump::read` reads it back to the same design. It is the golden-file format of the importer tests, so a parser change shows as a readable diff, and `import → dump → read → dump` must give the same text.

Entities with the same key, such as two `R?` or a pad number on both sides, carry `#2`, `#3` in canonical order. Coordinates and lengths are millimetres, rotations degrees.

## Comparing two designs

Two comparisons work on the model, behind the `berc diff` commands:

- `netcmp::compare` compares two boards' connectivity. Each net is the set of `designator.pin` it connects and nets match by that set, so renamed nets and changed net classes are listed whatever the names. It is the differential test's comparison and `berc diff --nets`.
- `placecmp::compare` compares two layouts' placements footprint by footprint: position, rotation (modulo 360), side, value and package, within optional tolerances. It is `berc diff --pnp`.

A board file counts from the page's top left corner with y down, a pick-and-place file from an origin with y up. So `placecmp::compare_boards` brings a board compared with a pick-and-place file into that file's frame first (`to_placement_frame`), as `kicad-cli pcb export pos` writes it:

- relative to `Origin::Page` (KiCad's default) or `Origin::Aux`, the board's auxiliary origin (`--use-drill-file-origin`);
- y negated, rotations unchanged;
- footprints marked `exclude_from_pos_files` left out, and with `PlaceOptions::exclude_dnp` and `exclude_from_bom` the DNP and BOM-excluded ones too, counted in `Excluded`.

## How the KiCad reader works

`erc_kicad::project::read`, also the `KicadImporter`, reads a project from its `.kicad_pro`, its root `.kicad_sch` or its `.kicad_pcb`. It joins the schematic hierarchy, the project file and the board (unless `ImportOptions::no_layout`) into one board; a board without a schematic is read alone, as a layout without parts. `KicadBoardImporter` of `erc_import` comes before it for such a board and makes [parts, pins and nets](importers.md#a-kicad-board-without-its-schematic) from the layout. `NetlistImporter` reads a `kicad-cli sch export netlist` file.

The reader's modules:

- `sexpr`: the s-expression reader every KiCad file goes through; zero-copy, iterative, never panics.
- `sch`: the sheet hierarchy and its connectivity, built by KiCad's rules (below).
- `pro`: the project file: net classes, text variables, variants, ERC and DRC severities and exclusions, design rules, bus aliases. Editor state such as viewports and plot settings is not kept.
- `netclass`: each net's effective net class as KiCad resolves it, written as the netlist writes it (`Usb,Wide,Default`).
- `pcb`: the board, KiCad 8 and 9 (nets by code through the net table) and 10 (nets by name).
- `netlist`: the KiCad netlist, read into the same model without geometry or labels. It is the oracle the schematic reader is tested against, and the importer for a board that exists only as a `.net`.

### Connectivity by KiCad's rules

`sch` builds every sheet instance with its own references, then joins:

- wires, junctions and pins by geometry;
- local labels per sheet instance, global labels and power symbols everywhere, KiCad 10 local power symbols per sheet;
- hierarchical labels through sheet pins;
- vector buses (`D[0..7]`), group buses (`CTL{EN RST}`, members `CTL.EN`), bus entries, and bus aliases from the sheets (KiCad 8) and the project file (KiCad 9 and 10);
- hidden power pins, no-connect flags and alternate pin functions.

Nets get KiCad's own names, such as `Net-(R1-Pad2)` and `unconnected-(U1-PA3-Pad12)`.

Where KiCad versions differ, the reader follows `ImportOptions::kicad_version`, by default the newest format among the sheet files. KiCad 8 does not join a junction to a wire passing through it, and gives a label on the crossing of two wires to one of them only; KiCad 9 and 10 do both. Before file format 20250318 (KiCad 10), a field value or pin name `~` means empty; since then it is the text `~`.

The reader follows KiCad 10's behaviour and does not copy bugs of older releases.

## The differential test against KiCad

`erc_kicad/tests/differential.rs` compares the reader's connectivity with kicad-cli's netlist of the same schematic. It compares net by net as pin sets, names included, for every KiCad version that can read the file, and net classes against KiCad 10. It runs on three sets:

1. The fixtures in `erc_kicad/tests/fixtures` (connectivity cases, a hierarchy with a sheet used twice and buses through sheet pins, local power symbols, bus aliases), against their committed netlists from KiCad 8, 9 and 10. `just kicad-fixtures` exports these again from KiCad's container images.
2. The test schematics in `test_schematics/sources`, through the installed kicad-cli.
3. Every KiCad project under `~/git/hw` (or `BERC_HW_DIR`) when that folder exists. `just test` compares a sample of six of them, `just test-full` (`BERC_HW_FULL=1`) all of them, and `BERC_DIFF_KICAD=8,9,10` adds the other KiCad versions through podman.

Exports are cached by a hash of the project files. Where an older KiCad release disagrees because of a bug, the test records the difference as known, with the release and the bug next to it. For example, kicad-cli 9.0.9 drops buses into the second instance of a repeated sheet.

Every fixture and test schematic also has a committed canonical dump in `erc_kicad/tests/golden`; `BLESS=1` rewrites them. `erc_kicad/tests/board.rs` reads one board saved by KiCad 8, 9 and 10 and checks that all three give the same geometry and nets and link to the schematic.

To see where the reader and KiCad differ on any project:

```sh
cargo run -p erc_kicad --example differential -- board.kicad_sch board.net [8|9|10]
cargo run -p erc_kicad --example dump -- board.kicad_pro
```
