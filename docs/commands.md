# Commands

This page lists every command of the `berc` command line tool with its options and examples. It is written from the definitions in the program, so it matches what `berc COMMAND --help` prints.

Three commands answer most questions:

- `berc check` runs the checks on a design. [Your first check](start.md) shows it on a demo board.
- `berc net` and `berc part` tell what a net or a part is connected to. [Where a net goes](net-lookup.md) explains their output.
- `berc explain` prints what a check looks for and why, without a design.

`PROJECT` is a directory with one design in it, or a design file. Commands that take it use the current directory when you leave it out. Colours appear only in a terminal, and never when the environment variable `NO_COLOR` is set.

<!-- berc:commands (written by `just book` from the definitions in the program) -->

## berc check

Run the checks on a design, for CI: text, JSON, SARIF or Markdown, exit code by severity.

PROJECT (default: the current directory) is a directory with one design in it (its .kicad_pro) or a design file: .kicad_pro, .kicad_sch, a KiCad netlist, Altium EDIF, OrCAD pstxnet, a board alone (.kicad_pcb, IPC-2581, ODB++), a PnP file.

```sh
berc check [OPTIONS] [PROJECT]
```

- `[PROJECT]`: The design: a directory or a file; default `.`
- `--board <FILE>`: The board of the design, from a file of any tool (IPC-2581, ODB++, a placement file, a .kicad_pcb), for a schematic or netlist that comes without it; in place of the design's own board
- `--variant <V>`: Check this variant (DNP and field overrides applied) instead of the base design
- `--state <S>`: Only what holds in this state, by its name, or with these switches changed, each with its own --state (`berc states` lists both); switches given are checked as a state of their own
- `--only <CAT,ID>`: Only these check ids and categories, comma-separated (`I2C,BOM-5`); a finding id (`#k3f`, as the report prints it after a finding) keeps only that finding
- `--set <NAME=VALUE>`: A setting over its default, repeatable: `drawing.clearance.part=2`, `drawing.clearance.spacing=sparse`, `I2C-9.min_pull_up=1000`
- `--theme <THEME.json>`: A KiCad colour theme (`colors/*.json`), repeatable: what `DRAW-42` looks at the sheets on
- `--format <FORMAT>` (`text`, `json`, `sarif`, `md`); default `text`
- `--baseline <REPORT.json>`: A previous JSON report (`--format json`): findings are marked new or unchanged, the fixed ones listed, and only new findings fail the run
- `--fail-on <FAIL_ON>`: Findings of this severity or worse make the exit code 1 (`error`, `warning`, `suggestion`); default `error`
- `--units <UNITS>`: Units of positions and lengths in messages, to match the editor's coordinate display; over the project file's `[report] units` (default mm)
- `--require <NEED>`: Data that must be there on every board, else exit code 3 (repeat or comma-separate)
- `--related`: List what a finding's message names besides its subjects (the default): a dim `related:` line in text, the subjects cell in Markdown, `relatedLocations` in SARIF
- `--no-related`: Leave the related parts, pins and nets out of text, Markdown and SARIF; JSON always has them
- `--merge`: Show findings of one check that say the same as one block, with every finding named in it (the default); text and Markdown only
- `--no-merge`: Show every finding in full in text and Markdown; JSON and SARIF always have every finding
- `--linked`: List what the linked boards have by themselves too, not only its count per board; JSON always has it

Exit codes: 0 nothing at or above --fail-on, 1 findings at or above --fail-on (with --baseline: new ones only), 2 usage or import error, 3 a --require'd need is not available.

Each finding carries its id (`#k3f`): the same while the finding is, unique in the run.

Text and Markdown show findings of one check that say the same as one block: the message once, then every finding with its id and what differs. --no-merge shows each one in full.

A finding that follows from another is under it, as `leads to`, and is not counted by itself; the finding above has the highest severity of both. The exit code judges every finding by its own severity.

```sh
berc check
berc check hw/board --no-merge
berc check hw/board --only '#k3f'
berc check hw/board --format sarif --no-related
```

## berc waive

Accept a finding for this project: append a [[waiver]] to its project file.

FINDING is a finding id as the report prints it (`#k3f`), a check id with subject names that pick one finding (`I2C-1 R5`, `BOM-14 "part R9"`), or a full fingerprint as the JSON report gives it (`I2C-1:net /SDA|part R5`). The design is checked first; the waiver keeps the finding's input hash, so it goes stale when what was judged changes. Written to `<name>.berc.toml` beside the design, else `berc.toml`, created when neither exists.

```sh
berc waive [OPTIONS] --reason <REASON> <PROJECT> <FINDING> [SUBJECTS]...
```

- `<PROJECT>`: The design: a directory or a file
- `<FINDING>`: A finding id (`#k3f`), a check id, or a full fingerprint
- `[SUBJECTS]...`: Subject names that pick the finding among the check's (`R5`, `/SDA`, `part R5`)
- `--reason <REASON>`: Why the finding is acceptable on this design
- `--who <WHO>`: Who accepts it; default: `git config user.name`
- `--expires <DATE>`: The last day it applies (`2027-06-30`)
- `--variant <V>`: The variant the finding is in
- `--all`: Waive every finding that matches, not only one

Exit codes: 0 written, 1 no finding or several match (without --all), 2 usage, import or write error.

```sh
berc waive hw/board I2C-1 R5 --reason "pull-up on the mating board"
berc waive hw/board 'BOM-14:part R9' --reason "DNP in every variant" --expires 2027-06-30
```

## berc explain

Explain a check of the catalogue (implemented or planned).

```sh
berc explain [OPTIONS] <ID>
```

- `<ID>`: The catalogue id (`I2C-3`)
- `--format <FORMAT>` (`text`, `md`); default `text`

## berc place-fields

Move symbol fields that overlap something into a column beside their body (DRAW-9, DRAW-34).

Each placed symbol whose shown fields overlap text, a body, a wire or the sheet edge, or come closer than the drawing.clearance margins, gets the first that clears them: rating fields touching a power symbol hidden in place; a column (Reference, Value, the rest) on the first side where it hits nothing (above first for a horizontal two-pin part, else right); Reference and Value at the ends of a packed two-pin part, the rest hidden; a column shortened by its last rating fields. Text stays upright. The layout follows the drawing.fields settings (line pitch 2 mm, 0.635 mm from the body, on 0.25 mm steps); a column clear of everything but off that style is placed again, and fields more than 2 mm from their body too. Bodies, wires, labels, power symbols and notes never move. A dry run by default; --write edits the .kicad_sch files in place.

```sh
berc place-fields [OPTIONS] [PROJECT]
```

- `[PROJECT]`: The design: a directory with one .kicad_pro, or the .kicad_pro; default `.`
- `--sheet <NAME>`: Only this sheet: its name in the parent sheet or its file
- `--write`: Edit the .kicad_sch files in place; without it nothing is written
- `--set <NAME=VALUE>`: A setting over its default, repeatable: `drawing.clearance.text=0.5`, `drawing.clearance.spacing=sparse`, `drawing.fields.pitch=2.54`

Exit codes: 0 planned (or written), 2 usage, read or write error; nothing is written when any file fails to edit or is open in KiCad.

A written file differs only in the moved fields' (at ...) and justify, the hidden fields' (hide yes), and its moved symbols lose (fields_autoplaced yes), so KiCad keeps the new places. Close the schematic in KiCad before --write: a sheet that KiCad has open, by its own lock file or that of the root schematic, is refused.

```sh
berc place-fields
berc place-fields hw/board
berc place-fields hw/board --sheet power --write
```

## berc arrange

Propose a placement of a sheet's blocks that draws more of the nets between them as wires and buses (DRAW-39, DRAW-58).

Each sheet is reduced to blocks (ICs, connectors, sheet symbols, wired groups of more than DRAW-52.parts_max parts) and the signal nets between them. Nets that travel together become buses. The blocks are placed in columns from several starts (drawing.arrange.starts) improved over drawing.arrange.passes rounds, the pins of each sheet symbol are ordered by their partners, and each net between neighbours is routed on the grid. A net to more than drawing.arrange.places_max places keeps its labels. Read-only: nothing is written.

```sh
berc arrange [OPTIONS] [PROJECT]
```

- `[PROJECT]`: The design: a directory with one .kicad_pro, or the .kicad_pro; default `.`
- `--sheet <NAME>`: Only this sheet: its name in the parent sheet or its file
- `--format <FORMAT>` (`text`, `json`); default `text`
- `--svg <FILE>`: Write an SVG preview of the proposal: to FILE for one sheet, else one file per sheet beside it
- `--set <NAME=VALUE>`: A setting over its default, repeatable: `drawing.arrange.starts=16`, `drawing.arrange.places_max=5`

Exit codes: 0 arranged, 2 usage or read error.

```sh
berc arrange hw/board
berc arrange hw/board --sheet mcu
berc arrange hw/board --sheet matrix --svg matrix.svg
berc arrange hw/board --format json --set drawing.arrange.starts=16
```

## berc probe-access

Where a probe reaches each net of a board, by side: the pads a hand probe touches, and the vias.

Test points and connectors count by their part class, fitted or not, as for the DBG and TEST checks, and so do pads KiCad marks as test points. A connector of a shielded or fine-pitch kind (USB, HDMI, RJ45, card socket, FPC, coax) never counts, any other only with a pad pitch of at least --connector-pitch-min.

Of other parts, the pads of a two-terminal passive (resistor, capacitor, inductor, ferrite, diode, LED, fuse) count from --passive-size-min up, and the leads of any other part from a pitch of --part-pitch-min: SOT, SOIC and 0.65 mm TSSOP by default. A pad under the part's body never counts: QFN, DFN, SON, LGA and BGA packages (by the footprint name), and a surface-mount pad enclosed by the others (an exposed pad).

Pads that do not count are listed with why. A pad is on a side when it has copper and a mask opening there: an SMD pad on its footprint's side, a through-hole pad on both. Access one series part (resistor, ferrite, net tie, jumper) away shows as `series`. Each net lists its vias with the outer sides they reach; `hwb pcb tent-vias` reads the JSON to open vias for hand probing.

```sh
berc probe-access [OPTIONS] [PROJECT]
```

- `[PROJECT]`: The KiCad project: a directory, its .kicad_pro, .kicad_sch or .kicad_pcb; default `.`
- `--connector-pitch-min <MM>`: A connector counts only with its pads at least this far apart, mm (the nearest two, centre to centre); default `1.27`
- `--passive-size-min <SIZE>`: A two-terminal passive's pads count only from this case size up (imperial code, from the footprint name; a footprint without one: its pad centres at least 0.8 of that size's length apart); default `0402`
- `--part-pitch-min <MM>`: Any other part's pads count only with its leads at least this far apart, mm (the nearest two of different numbers, centre to centre); default `0.65`
- `--format <FORMAT>` (`text`, `json`); default `text`

Exit codes: 0 listed, 2 usage or read error, no board file.

```sh
berc probe-access hw/board
berc probe-access hw/board --format json
berc probe-access hw/board --passive-size-min 0603 --part-pitch-min 1.27
```

## berc net

Where a net goes: its names, its pins with their types, the passives on it and what is behind them, its rails.

Pins are grouped as ICs, other parts, connectors, passives and test points. The tree follows resistors, capacitors, inductors, ferrites, diodes, fuses, net ties and jumpers --depth deep, naming each as the checks see it (pull-up, pull-down, series, decoupling, filter); it stops at rails and grounds. The rails are those of each IC on the net and behind its resistors, ferrites, inductors, fuses and links; parts on rails that share none are flagged. No check runs unless --findings.

```sh
berc net [OPTIONS] <NAME> [PROJECT]
```

- `<NAME>`: The net: its full name (`/MCU/USB_VBUS_S`), a label drawn on any sheet or the last part of its name (`USB_VBUS_S`), or a pin as REF.PIN with the pin's number or name (`U301.55`, `U301.PD2`); case and then a part of the name are tried when nothing matches exactly
- `[PROJECT]`: The design: a directory with one design in it, or a design file; default `.`
- `--depth <N>`: How many two-pin passives deep the tree goes; 0 shows no tree; default `1`
- `--sch`: Draw the net top to bottom in place of the pin list and the tree: the net as a vertical line, each pin and passive on a row of its own, the net behind a passive as a short branch, rails and grounds as end symbols
- `--ascii`: Draw with plain ASCII instead of box-drawing characters
- `--variant <V>`: The variant whose fitted parts count (DNP is marked by it)
- `--findings`: Run the checks and add the findings that name it (slower: every check runs)
- `--format <FORMAT>`: Text for a person, JSON for a program (`text`, `json`); default `text`
- `--json`: The same as --format json

Exit codes: 0 shown, 2 usage or read error, no net or several match the name.

```sh
berc net USB_VBUS_S
berc net /MCU/USB_VBUS_S hw/board --depth 2
berc net U301.PD2
berc net usb_vbus --findings
berc net HUB_EN --sch --depth 2
berc net HUB_EN --format json
```

## berc part

A part's value, MPNs, footprint and rails, and each pin with its type, net and the net's other ends.

The other ends of a signal net show as REF.PIN for ICs, connectors and other parts, as REF for passives and test points; a rail or ground shows its kind only (`berc net` lists its pins). No check runs unless --findings.

```sh
berc part [OPTIONS] <REFERENCE> [PROJECT]
```

- `<REFERENCE>`: The part's reference (`U2101`); case is ignored when nothing matches exactly
- `[PROJECT]`: The design: a directory with one design in it, or a design file; default `.`
- `--pins <PATTERN>`: Only the pins whose number, name, alternate or net match: a glob with `*` and `?` (`PA*`), else the number exactly or a part of the rest (`usart`); case is ignored
- `--variant <V>`: The variant whose fitted parts count (DNP is marked by it)
- `--findings`: Run the checks and add the findings that name it (slower: every check runs)
- `--format <FORMAT>`: Text for a person, JSON for a program (`text`, `json`); default `text`
- `--json`: The same as --format json

Exit codes: 0 shown, 2 usage or read error, no part or several match the reference.

```sh
berc part U2101
berc part U301 hw/board --pins 'PA*'
berc part U301 --pins usart
berc part R303 --findings --format json
```

## berc calc

What the circuits do in figures: divider voltages and the like, with tolerances and where each number is from.

Each calculation finds its circuits itself. A figure shows its value with the lowest and highest it takes over the tolerances, or says why it is unknown. Linked boards are one circuit. --list names the calculations with their inputs. No check runs.

```sh
berc calc [OPTIONS] [PROJECT]
```

- `[PROJECT]`: The design: a directory with one design in it, or a design file; default `.`
- `--list`: List the calculations with their inputs and read no design
- `--only <NAME>`: Only this calculation; give it again for more
- `--part <R>`: Only circuits with this part, by its reference
- `--net <N>`: Only circuits with this net, by its full name or its last part
- `--state <S>`: The state the figures hold in, by its name, or the switches changed in it, each with its own --state; without it everything is on. `berc states` lists both
- `--variant <V>`: The variant whose fitted parts count
- `--set <KEY=VALUE>`: An input of the one calculation in --only; --list shows them
- `--all`: Show the circuits without a known figure too, not only their number and what they lack. --part and --net do so by themselves, and JSON always has them
- `--format <FORMAT>`: How to show them (`text`, `json`, `md`); default `text`

Exit codes: 0 shown (also when there is no such circuit), 2 usage or read error, or a name the design does not have.

```sh
berc calc
berc calc --list
berc calc hw/board --only divider --part R12
berc calc --only divider --set top=5.25 --net VBUS_SENSE
berc calc --state sleep --format md > calculations.md
berc calc --state source:J1 --state supply:+3V3_SENS
berc calc --format json | jq '.sections[].entries[] | {title, figures}'
```

## berc circuit show

Print a circuit in the text form.

```sh
berc circuit show [OPTIONS] <FILE>
```

- `<FILE>`: The circuit file, KiCad schematic, SPICE netlist or text form
- `--folder <DIR>`: Read included files and sheets anywhere in this folder, not only beside FILE and below
- `--edit <N>`: A circuit file as it was after this edit; 0 is the file as it was made
- `--no-drawing`: Leave out how it is drawn: symbols, places, wires, labels, texts and sheets

The source is known by its contents: a circuit file, a KiCad schematic, a SPICE netlist (.lib, .cir, .sp, .mod) or the text form (.toml). What a source holds and the circuit does not is named on stderr, with file and line.

Exit codes: 0 done, 1 done, but the circuit file is damaged and something is missing, 2 usage, read or write error.

```sh
berc circuit show models/loadswitch.lib
berc circuit convert loadswitch.kicad_sch loadswitch.circuit
berc circuit show loadswitch.circuit --edit 0
berc circuit show loadswitch.kicad_sch --no-drawing
```

## berc circuit part

Print the circuit inside a part, as its part file holds it.

```sh
berc circuit part [OPTIONS] [NAME]
```

- `[NAME]`: The part number or the name of the entry
- `--list`: List the parts with a circuit
- `--project <PATH>`: Read the part files of this design too: its directory, or a file in it. An entry there replaces the built-in one of its name

Exit codes: 0 done, 2 no such part, or a part without a circuit.

```sh
berc circuit part AOZ1375DI
berc circuit part TXS0102DCUR
berc circuit part --list
berc circuit part --project hw/board --list
```

## berc circuit convert

Write a circuit as a circuit file (.circuit) or in the text form (.toml).

A circuit file that is there gets the changes as one more edit, and what it was stays readable. Any other file that is there is only replaced with --force.

```sh
berc circuit convert [OPTIONS] <FILE> <TO>
```

- `<FILE>`: The circuit file, KiCad schematic, SPICE netlist or text form
- `--folder <DIR>`: Read included files and sheets anywhere in this folder, not only beside FILE and below
- `<TO>`: The file to write: .circuit or .toml
- `--force`: Replace a file that is there; a circuit file loses its earlier edits

The source is known by its contents: a circuit file, a KiCad schematic, a SPICE netlist (.lib, .cir, .sp, .mod) or the text form (.toml). What a source holds and the circuit does not is named on stderr, with file and line.

Exit codes: 0 done, 1 done, but the circuit file is damaged and something is missing, 2 usage, read or write error.

```sh
berc circuit show models/loadswitch.lib
berc circuit convert loadswitch.kicad_sch loadswitch.circuit
berc circuit show loadswitch.circuit --edit 0
berc circuit show loadswitch.kicad_sch --no-drawing
```

## berc states set

Add a state to the project file, or change it; the checks run in it from then on.

The switches given replace those of the state. A description or voltages that are not given stay as they are.

```sh
berc states set [OPTIONS] <NAME> [SWITCH]...
```

- `<NAME>`: The state's name
- `[SWITCH]...`: The switches changed in it: board:NAME detached, source:DESIGNATOR absent, supply:RAIL off
- `--volts <NET=V>`: A rail with another voltage in it, one value or a range (`+3V3=1.8`, `VBAT=3.0..4.2`), repeatable
- `--description <TEXT>`: What the state is, for people
- `--project <PATH>`: The design: a directory with one design in it, or a design file; default `.`

## berc states remove

Remove a state from the project file.

```sh
berc states remove [OPTIONS] <NAME>
```

- `<NAME>`: The state's name
- `--project <PATH>`: The design: a directory with one design in it, or a design file; default `.`

## berc blocks

The whole design as blocks with the harnesses between them, linked boards included.

Sheets, functions (an IC or connector with the parts that serve it) or parts are the blocks. The nets between two blocks are one harness: an interface, a bus, or so many signals. Parts that no block takes are listed with the reason. The Blocks page of the app shows the same diagram. No check runs on it.

```sh
berc blocks [OPTIONS] [PROJECT]
```

- `[PROJECT]`: The design: a directory with one design in it, or a design file; default `.`
- `--level <LEVEL>`: What a block stands for (`sheets`, `functions`, `parts`); default `sheets`
- `--open <BLOCK>`: Open this block into what it holds, by its title or its id in the JSON; repeatable, an outer block first
- `--variant <V>`: The variant whose fitted parts count
- `--supplies`: Show supplies as lines between blocks too, not only with each block; JSON always has them
- `--harnesses`: List every harness with its nets below the blocks; JSON always has them
- `--format <FORMAT>`: How to show it (`text`, `json`); default `text`

A harness is the nets that travel together between two blocks: an interface, a bus by name, or the other signals. Each block is shown with its line, its supplies (makes, takes) and the blocks it is connected to. The project file (berc.toml) can name blocks of its own in [blocks].

Exit codes: 0 shown, 2 usage or read error, or a block the diagram does not have.

```sh
berc blocks hw/board
berc blocks hw/board --level functions
berc blocks hw/board --open MCU --open Power
berc blocks hw/board --harnesses
berc blocks --format json | jq '.harnesses[] | {name, a, b}'
```

## berc diff

Compare two revisions of a design, or two designs: findings, nets, parts and BOM lines.

`berc diff DESIGN REVISION` tells what changed since a git revision, `berc diff DESIGN OLD NEW` what changed between two, `berc diff A B` what changed from design A to design B. --findings, --nets, --parts and --bom choose; without them all four are compared, with the linked boards. Git is only read: no checkout changes. A change is said once: the pins of a new part are listed with the part, not as changes of its nets.

--nets alone with two designs compares their own boards, without linked ones, and takes any with nets (a KiCad project or schematic, a netlist, Altium EDIF or WireList, OrCAD, an Altium Smart PDF). Each net is the set of pins it connects: nets match by their pins whatever their names, so a schematic and a PDF of the same board compare even where the PDF names nets per sheet.

--pnp: A and B are PnP files (KiCad, Altium, Allegro CSV), board files (.kicad_pcb) or KiCad projects with their board. A board compared with a PnP file is brought into the PnP file's frame first: from --origin, y up, without the footprints excluded from position files, and with --exclude-dnp and --exclude-from-bom also without those. The summary line of a side says how many were left out.

```sh
berc diff [OPTIONS] <DESIGN> <REVISION|DESIGN> [REVISION]
```

- `<DESIGN>`: The design: a file or a directory; with another design as the second argument the older of the two
- `<REVISION|DESIGN>`: The git revision to compare the design with (a commit, a branch or a tag), or another design, the newer one. An existing file or directory is taken as a design: name a branch called like one `refs/heads/NAME`
- `[REVISION]`: A second, newer git revision: compares the two and not the files on disk
- `--findings`: Compare what the checks find: both sides are checked by this berc, each with its own project file. Two JSON reports of `berc check` compare as they are
- `--nets`: Compare the nets: each net as the pins it connects; renamed, removed and added nets and net class changes
- `--parts`: Compare the parts: new and gone ones with their pins, and changed fields
- `--bom`: Compare the BOM lines: how many fitted parts are on each
- `--pnp`: Compare the placements only: each footprint's position, rotation, side, value and package by reference
- `--origin <ORIGIN>`: With --pnp: the origin the PnP file was exported from, for a board compared with one (`page`, `aux`); default `page`
- `--exclude-dnp`: With --pnp: leave the board's do-not-populate footprints out, as `kicad-cli pcb export pos --exclude-dnp` does
- `--exclude-from-bom`: With --pnp: leave the board's footprints marked exclude_from_bom out, for a fab output without them
- `--tolerance <MM>`: With --pnp: largest difference in x or y that counts as the same position, in mm; default `0`
- `--rotation-tolerance <DEG>`: With --pnp: largest difference in rotation that counts as the same, in degrees; default `0`
- `--format <FORMAT>` (`text`, `json`, `md`); default `text`

Exit codes: 0 the same, 1 different, 2 usage or import error, or a linked board that could not be compared.

```sh
berc diff hw/board HEAD
berc diff hw/board v1.0 v1.1
berc diff hw/board v1.0 --format md
berc diff old/board new/board --bom
berc diff --findings old.json new.json
berc diff --pnp board.kicad_pcb pos.csv
```

## berc checks list

Every check of the catalogue, implemented or planned; with --project what a run there does with each.

```sh
berc checks list [OPTIONS]
```

- `--tier <TIER>` (`easy`, `mid`, `hard`, `judgement`)
- `--status <STATUS>`: ran and not-run need --project (`ran`, `not-run`, `planned`)
- `--project <PROJECT>`: The design to tell ran from not run on
- `--format <FORMAT>` (`text`, `json`); default `text`

## berc checks compare

Compare the findings of another berc version with this one's, over one or more designs.

Runs `check` of the berc that --against names and this berc's own checks on each design, with the design's project file, and lists the findings gone and added per design, then their counts per check. Findings match by board and fingerprint, as with `berc check --baseline`: a new message or severity alone is no difference. For what a change to the checks does on real designs.

```sh
berc checks compare [OPTIONS] --against <BERC> [PROJECTS]...
```

- `[PROJECTS]...`: The designs: each a directory with one design in it, or a design file; default `.`
- `--against <BERC>`: The berc binary to compare with, usually an older version: a path, or a name on PATH
- `--variant <V>`: Check this variant instead of the base design
- `--only <CAT,ID>`: Compare only the findings of these check ids and categories, comma-separated (`I2C,BOM-5`); every check still runs
- `--jobs <N>`: How many designs to work on at a time; default `4`
- `--format <FORMAT>` (`text`, `json`); default `text`

Exit codes: 0 the same findings on every design, 1 findings gone or added, 2 usage error, or a design that one of the versions could not check (the others are still compared).

```sh
berc checks compare --against ~/old/berc hw/board
berc checks compare --against ~/old/berc hw/*/*.kicad_pro --format json
berc checks compare --against ~/old/berc hw/a hw/b --only I2C,BOM-5
```

## berc fp hash

Print the review hash of a footprint: a library file, or a footprint on a board by its reference.

The hash (`fp1:` and 16 hex digits) covers what a footprint review checks against the datasheet: pads, copper, mask, paste, courtyard and board-edge graphics, zones and keepouts, clearance and mask settings. Silk, fab, texts, the 3D model and the footprint's place on the board don't count, so a board copy has the hash of its library file. `berc fp accept` records a review of it.

```sh
berc fp hash [OPTIONS] <FILE> [REFERENCE]
```

- `<FILE>`: A library footprint (.kicad_mod) or a board (.kicad_pcb)
- `[REFERENCE]`: The footprint's reference, for a board
- `--canonical`: Also print the canonical text the hash is taken over, one line per pad, graphic and zone
- `--format <FORMAT>` (`text`, `json`); default `text`

Exit codes: 0 hashed, 2 usage or read error.

```sh
berc fp hash Lib.pretty/SOT-23.kicad_mod
berc fp hash board.kicad_pcb U3 --canonical
```

## berc fp check

Check every footprint of a board against the footprint reviews of its parts snapshot, or every symbol of a library.

Each board footprint's review hash (as `berc fp hash` prints it) and each MPN of its part (`Mpn1`, `Mpn2`, ..., in every variant it is fitted in) make a pair; parts.lock.toml (`berc parts refresh`) holds the reviews covering each pair. Ok when a review of the hash covers every MPN, by the MPN or by its family. A board copy that differs from its library footprint is reported too (the board was not updated from the library), and a footprint placed under another Lib:Name than its symbol's Footprint field names.

With --lib, the symbols of a symbol library instead: each symbol's MPNs against the reviews a part source (--from) holds for the library footprint its Footprint field names, so a library is checked before any board uses it.

```sh
berc fp check [OPTIONS] [PROJECT]
```

- `[PROJECT]`: The KiCad project: a directory, its .kicad_pro, .kicad_sch or .kicad_pcb. With --lib, the directory whose sym-lib-table and fp-lib-table are read besides the global ones; default `.`
- `--lib <LIB>`: Check every symbol of this symbol library instead of a board, repeatable: a .kicad_sym, a .kicad_symdir, a folder of them, or a nickname in the sym-lib-table
- `--from <FILE>`: With --lib: the part source whose reviews the symbols' MPNs are judged against, a file in the shape of parts.lock.toml
- `--symbols <DIR>`: A symbol library (.kicad_sym, .kicad_symdir) or a folder of them, searched before the sym-lib-table, each by its file name; repeatable
- `--footprints <DIR>`: A footprint library (.pretty) or a folder of them, searched before the fp-lib-table, each by its folder name; repeatable
- `--allow <NICKNAME>`: A library nickname symbols and their footprints may be in, repeatable: an exact name, or a prefix with a trailing `*` (`VHRD_*`). With --lib or in `berc fp todo`: any other library named is reported. None (the default): no rule
- `--details`: Also print the covered MPNs under each footprint or symbol, with the reviews that cover them
- `--format <FORMAT>` (`text`, `json`); default `text`

Exit codes: 0 every footprint ok (with --lib: every symbol ok, without an MPN or without a footprint), 1 any other status, a board copy that differs from its library footprint or a footprint placed under another Lib:Name than its symbol names, 2 usage or read error.

Statuses: ok (a review of the footprint's hash covers every MPN of its part), changed (an MPN is covered only by a review of another hash: the footprint differs from the one reviewed), other version, not in lock (run `berc parts refresh`), partial (some MPNs covered), uncovered, no MPN, no symbol (a footprint without a schematic symbol, not marked board-only). Board-only footprints and parts fitted in no variant don't fail the run.

With --lib, each symbol that names its MPNs is judged against the reviews --from holds for the footprint its Footprint field names: ok, changed, other version, partial, uncovered, missing (the footprint is not found), unjudged (no --from); symbols without an MPN or a footprint don't fail the run.

```sh
berc fp check
berc fp check hw/board --format json --details
berc fp check hw/board --footprints ~/kicad-library/footprints
berc fp check --lib symbols/Lib.kicad_symdir --footprints footprints --from parts.toml
```

## berc fp todo

List what a board's footprints need reviewed: one line per footprint and family or MPN.

Each board footprint hash with the MPNs of the parts placed with it, grouped by what one review covers: a family (an MPN scheme and its package segments, `yageo.rc case_eia=0402`) or an MPN alone. A review is of the footprint against the family's datasheet, recorded in the part store, so every board using the footprint with parts of that family gains from it.

```sh
berc fp todo [OPTIONS] [PROJECT]
```

- `[PROJECT]`: The KiCad project: a directory, its .kicad_pro, .kicad_sch or .kicad_pcb; default `.`
- `--symbols <DIR>`: A symbol library (.kicad_sym, .kicad_symdir) or a folder of them, searched before the sym-lib-table, each by its file name; repeatable
- `--footprints <DIR>`: A footprint library (.pretty) or a folder of them, searched before the fp-lib-table, each by its folder name; repeatable
- `--allow <NICKNAME>`: A library nickname symbols and their footprints may be in, repeatable: an exact name, or a prefix with a trailing `*` (`VHRD_*`). With --lib or in `berc fp todo`: any other library named is reported. None (the default): no rule
- `--all`: Also list the footprints and families reviewed
- `--format <FORMAT>` (`text`, `json`); default `text`

Exit codes: 0 nothing to review, 1 footprints to review or that can't be reviewed, 2 usage or read error.

One line per board footprint hash and family (or MPN reviewed alone), with the MPNs and references it stands for. Order: changed first (reviewed before, the footprint moved on), then other version, uncovered; then not in lock (refresh the snapshot), unknown MPN (the part source has no part of it) and no MPN, which need fixing before a review. --all lists the reviewed ones too; --format json always has every entry, with the hash, what a review covers and the datasheet.

```sh
berc fp todo
berc fp todo hw/board --format json
berc fp todo hw/board --all
```

## berc fp accept

Record a footprint review in the part source and refresh the parts snapshot.

The board footprints given were checked against a datasheet: their review hash now (one for all of them) is recorded as reviewed for their parts' MPNs, by family or alone, with where the review was made (document, PDF, page) and who made it. The project's parts.lock.toml is then written again from the source, so `berc fp check` finds them ok. Nothing is written into the schematic or the libraries, except the symbol's Footprint with --footprint.

```sh
berc fp accept [OPTIONS] <REFERENCES|--hash <HASH>> [PROJECT]
```

- `[PROJECT]`: The KiCad project: a directory, its .kicad_pro, .kicad_sch or .kicad_pcb; default `.`
- `[REFERENCES]...`: The board footprints reviewed, by reference: the review is of their library footprint
- `--symbols <DIR>`: A symbol library (.kicad_sym, .kicad_symdir) or a folder of them, searched before the sym-lib-table, each by its file name; repeatable
- `--footprints <DIR>`: A footprint library (.pretty) or a folder of them, searched before the fp-lib-table, each by its folder name; repeatable
- `--from <FILE>`: Record the review in this file, in the shape of parts.lock.toml, instead of the mx3 part store
- `--hash <HASH>`: A footprint by its review hash instead of board footprints (a library footprint, as `berc fp hash` prints it); needs --mpn or --family-of
- `--footprint-id <LIB:NAME>`: The `Lib:Name` of the footprint --hash names, for display
- `--mpn <MPN>`: Cover this MPN alone (one part), repeatable
- `--family-of <MPN>`: Cover this MPN's family (its scheme and package segments), repeatable
- `--footprint <LIB:NAME>`: Also set the symbol's Footprint to this (`Lib:Name`), in its library and every schematic copy: offered by `berc fp check` as the placed footprint, when it differs from what the symbol itself names. Nothing is recorded or written while KiCad has one of these files open
- `--doc <NO@REV>`: The datasheet's document number and revision, `DS30154@Rev16`
- `--pdf <b3:HEX>`: The datasheet PDF by the document library's content hash: `b3:` and its blake3 hex
- `--page <N>`: The datasheet page the land pattern is on, 1-based
- `--by <NAME>`: Who reviewed it; default the login name
- `--note <TEXT>`: A note kept with the review
- `--dry-run`: Show what would be recorded, record nothing
- `--format <FORMAT>` (`text`, `json`); default `text`

Exit codes: 0 recorded (or a dry run), 2 usage, read or source error; nothing is recorded when anything before the record fails.

Covers: every MPN of the references, each by its family where its MPN decodes into one (scheme and package, as `berc fp todo` lists it), else alone. --mpn and --family-of pick MPNs instead.

```sh
berc fp accept hw/board R1 R7 --from parts.toml --doc RC_Series@rev12 --page 4
berc fp accept hw/board U3 --from parts.toml --mpn TPS62840DLCR --dry-run
berc fp accept --hash fp1:0123456789abcdef --footprint-id Resistor_SMD:R_0402 --family-of RC0402FR-0710KL --from parts.toml
```

Part source: --from FILE. Without it, a berc built with the cargo feature mx3 asks the mx3 part store.

## berc fp model

Read each footprint's 3D models and measure them against the footprint.

Each `(model ...)` entry's file is found as KiCad finds it (`${VAR}` from the environment, kicad_common.json and a stock KiCad; a `.wrl` tries `.step` and `.stp` beside it), read (STEP only) and placed as KiCad places it: scale, rotation, offset. Then per model: the file's unit, parts and faces and what failed to read; the extents in x, y and z; the height above the board and the depth below it; the middle of the model against the middle of the pads; how far it reaches out of the courtyard; and whether the leads land on the pads (the model's bottom 0.2 mm seen from below, against each pad's copper).

Coordinates are KiCad's 3D frame of the footprint, mm: x right, y up (the footprint editor's y negated, as the model offset is written), z up from the board surface.

```sh
berc fp model [OPTIONS] [TARGET] [NAMES]...
```

- `[TARGET]`: A KiCad project (a directory, its .kicad_pro, .kicad_sch or .kicad_pcb), a footprint library (.pretty) or one footprint (.kicad_mod); default `.`
- `[NAMES]...`: Only these footprints: references on a board, footprint names in a library
- `--project <DIR>`: The project directory model paths and KIPRJMOD are resolved against; default the board's directory, or the directory a library is in
- `--details`: Also print each pad's share under a lead and every warning of the STEP reader
- `--format <FORMAT>` (`text`, `json`); default `text`

Exit codes: 0 no warning, 1 a warning on any model (not found or not read, out of the courtyard, a pad without a lead, scaled, turned by an odd angle), 2 usage or read error. Suggestions (no model, not in mm) don't fail the run.

Findings: LIB-22 model file missing or unreadable, LIB-23 model out of the courtyard, LIB-24 a pad without a lead, LIB-25 model scaled, LIB-26 model not in mm, LIB-27 model turned by an angle that is not a multiple of 90°, LIB-28 no model shown (berc explain LIB-24).

```sh
berc fp model hw/board
berc fp model hw/board U3 J1 --details
berc fp model ~/kicad-library/footprints/VHRD_Package_SO.pretty --format json
berc fp model Lib.pretty/SOT-23.kicad_mod
```

## berc parts list

List every part of one or more designs: symbol, class, MPNs, footprint, and with JSON each pin.

The JSON holds for each part what `berc part` reports: its library symbol, class, MPNs and footprint, and each pin's number, name, electrical type, net, use and no-connect flag. Each design is read once and no check runs, so a script over many designs needs one call. Parts not fitted are listed and marked DNP.

```sh
berc parts list [OPTIONS] [PROJECTS]...
```

- `[PROJECTS]...`: The designs: each a directory with one design in it, or a design file; default `.`
- `--variant <V>`: The variant whose fitted parts count (DNP is marked by it)
- `--jobs <N>`: How many designs to work on at a time; default `4`
- `--format <FORMAT>`: Text: one line per part; JSON: each part with its pins (`text`, `json`); default `text`

Exit codes: 0 listed, 2 usage error, or a design that could not be read (the others are still listed).

```sh
berc parts list hw/board
berc parts list hw/*/*.kicad_pro --format json > parts.json
berc parts list --format json | jq '.designs[].parts[] | select(.class == "MCU") | .mpns'
```

## berc parts refresh

Write parts.lock.toml again from a part source: the facts of every MPN on the board, the footprint reviews.

Every MPN field (Mpn1, MPN_2, ...) of the parts fitted in the base design or any variant, and each pair of a board footprint's review hash with the MPNs placed on it. The file goes beside the project, or where the project file's [parts] lock says; it is sorted, so its git diff shows what changed in the source. The checks read only this file.

```sh
berc parts refresh [OPTIONS] [PROJECT]
```

- `[PROJECT]`: The design: a directory with one design in it, or a design file; default `.`
- `--from <FILE>`: Take part data from this file, in the shape of parts.lock.toml (hand-filled facts, another board's lock), instead of the mx3 part store
- `--symbols <DIR>`: A symbol library (.kicad_sym, .kicad_symdir) or a folder of them, searched before the sym-lib-table, each by its file name; repeatable
- `--footprints <DIR>`: A footprint library (.pretty) or a folder of them, searched before the fp-lib-table, each by its folder name; repeatable
- `--check`: Write nothing; exit 1 when the snapshot is out of date (for CI)
- `--format <FORMAT>` (`text`, `json`); default `text`

Exit codes: 0 written or unchanged; 1 out of date (--check); 2 the design, the source or the file failed.

```sh
berc parts refresh boards/sensor --from parts.toml
berc parts refresh --check --from parts.toml
```

Part source: --from FILE. Without it, a berc built with the cargo feature mx3 asks the mx3 part store.

## berc fields sync

Write Voltage, Power, Dielectric and Package from parts.lock.toml: the worst over each part's MPNs.

Voltage and Power state the lowest rating over all MPNs of a part, Dielectric the worst code, Package the case they share (mW below 1 W, V). A rating text may round at most drawing.fields.rating_rounding_max percent (default 1). A field equal to the board default (the DEFAULT_C_PACKAGE, DEFAULT_C_VOLTAGE, DEFAULT_C_DIELECTRIC, DEFAULT_R_PACKAGE, DEFAULT_R_POWER text variables) is taken off the part; a part without the field and off the default gets one, placed as place-fields places fields. Only these fields change. An MPN without the fact leaves the field alone; it is listed. A dry run by default.

```sh
berc fields sync [OPTIONS] [PROJECT]
```

- `[PROJECT]`: The design: a directory with one .kicad_pro, or the .kicad_pro; default `.`
- `--write`: Edit the .kicad_sch files in place; without it nothing is written
- `--set <NAME=VALUE>`: A setting over its default, repeatable: `drawing.fields.rating_rounding_max=0.5`, or one for placing new fields (`drawing.fields.pitch=2.54`)

Exit codes: 0 planned (or written), 2 usage, read or write error, no parts.lock.toml; nothing is written when any file fails to edit or is open in KiCad.

Close the schematic in KiCad before --write: a sheet that KiCad has open, by its own lock file or that of the root schematic, is refused. Run `berc parts refresh` first.

```sh
berc fields sync
berc fields sync hw/board
berc fields sync hw/board --write
```

## berc usage

How often each command ran on this PC, from the local usage record.

Every run appends a line to $BERC_USAGE_FILE, else $XDG_STATE_HOME/berc/usage.tsv, else ~/.local/state/berc/usage.tsv; nothing is sent anywhere. BERC_USAGE=off records nothing. Commands never run show 0, so unused ones stand out.

```sh
berc usage
```


## berc textconv

Print a .kicad_sch, .kicad_pcb, .kicad_pro or .circuit as sorted, line-oriented text for git diff.

One fact per line, no UUIDs, no coordinates, so re-saving or reordering never shows as a change.
Set up once:

```text
.gitattributes:  *.kicad_sch diff=kicad
                 *.kicad_pcb diff=kicad
                 *.kicad_pro diff=kicad
                 *.circuit   diff=kicad
git config --global diff.kicad.textconv "berc textconv"
```

```sh
berc textconv [OPTIONS] <FILE>
```

- `<FILE>`: The KiCad or circuit file (git passes a temporary copy of each side)
- `--with-geometry`: Add positions, rotations, wires and tracks
- `--all`: .kicad_pro only: also show settings that look like KiCad's default, folded out by default

<!-- berc:commands-end -->
