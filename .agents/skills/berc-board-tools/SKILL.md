---
name: berc-board-tools
description: Use when asking where a net goes or what a part is connected to with `berc net` and `berc part`, working out circuit figures with `berc calc` (dividers, filters, converters, losses), reviewing KiCad changes in git with `berc textconv`, comparing two designs with `berc diff`, finding what a hand probe reaches with `berc probe-access`, seeing a whole design as blocks with the harnesses between them with `berc blocks`, listing parts and pins as JSON with `berc parts list`, or reading a SPICE netlist or a schematic as one circuit with `berc circuit`.
---
# Ask berc about a board

<!-- Blocks between `berc:from` lines are written by `just skills-text` from the code and the book; edit their source, not this file. -->

These commands read a design and answer a question. None of them changes a design; `berc circuit convert` writes the file it is given.

## Rules

- Ask `berc net` and `berc part` before tracing a connection through a `.kicad_sch` by hand.
- For many parts use one `berc parts list --format json`, not `berc part` in a loop.
- Every figure of `berc calc` names its sources. Quote a figure with its tolerance, and pass on "unknown" as it is.

## The whole design as blocks

Start here on a design you do not know: it says what the parts of a board are and what runs between them.

<!-- berc:from command blocks -->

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

<!-- berc:from-end -->

## Where a net goes

<!-- berc:from command net -->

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

<!-- berc:from-end -->

## What a part is connected to

<!-- berc:from command part -->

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

<!-- berc:from-end -->

## Every part and pin

<!-- berc:from command parts list -->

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

<!-- berc:from-end -->

## Figures of the circuits

<!-- berc:from command calc -->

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

<!-- berc:from-end -->

What it works out:

<!-- berc:from features RPT-1 RPT-3 RPT-4 RPT-5 RPT-6 RPT-7 RPT-8 RPT-9 RPT-10 RPT-11 RPT-19 -->

- Decoupling capacitance per net, derated at working voltage.
- DC-DC: input and output caps, inductor value, saturation current.
- DC-DC power MOSFET losses.
- Rail sensitivity, such as a battery on 3V3 going down to 3 V or lower.
- Voltage dividers: ratio, coefficient, tap voltage, and the highest voltage a chain of resistors takes.
- Divider with a capacitor: corner frequency, pass-band gain, gain and phase over frequency.
- Zener in parallel with a voltage divider: offset graph.
- RC and LC filters: corner frequencies, pass-band gain, resonance and its peak, gain and phase over frequency.
- Op-amp: gain, mode, rail-to-rail, leakage, offset, transfer function.
- Shunt voltages with optional amplifier: resulting values and current ranges.
- Revision resistor calculator (table to alpha or numeric value).

<!-- berc:from-end -->

## Compare two designs

<!-- berc:from command diff -->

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

<!-- berc:from-end -->

## Readable git diffs of KiCad files

<!-- berc:from command textconv -->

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

<!-- berc:from-end -->

<!-- berc:from section git-diffs.md#set-it-up -->

1. Tell git how to convert KiCad files, once per computer:

    ```sh
    git config --global diff.kicad.textconv "berc textconv"
    ```

2. Tell git which files to convert, in each repository with KiCad files or [circuit files](https://berc.vhrd.tech/book/circuit-format/). Commit this as `.gitattributes`, or put it in `.git/info/attributes` for yourself only:

    ```gitattributes
    *.kicad_sch diff=kicad
    *.kicad_pcb diff=kicad
    *.kicad_pro diff=kicad
    *.circuit   diff=kicad
    ```

The stored files do not change: only what git shows you does. [Installation](https://berc.vhrd.tech/book/install/) covers installing `berc`.

<!-- berc:from-end -->

## Where a probe reaches

<!-- berc:from command probe-access -->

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

<!-- berc:from-end -->

## Which commands ran on this PC

<!-- berc:from command usage -->

How often each command ran on this PC, from the local usage record.

Every run appends a line to $BERC_USAGE_FILE, else $XDG_STATE_HOME/berc/usage.tsv, else ~/.local/state/berc/usage.tsv; nothing is sent anywhere. BERC_USAGE=off records nothing. Commands never run show 0, so unused ones stand out.

```sh
berc usage
```

<!-- berc:from-end -->

## More

- [references/net-lookup.md](references/net-lookup.md): how to read the answers of `berc net` and `berc part`
- [references/calculations.md](references/calculations.md): each calculation and its inputs
- [references/probe-access.md](references/probe-access.md): what counts as access, the JSON

<!-- berc:covers RPT-16 RPT-17 RPT-18 RPT-30 TOOL-1 TOOL-3 TOOL-15 TOOL-16 TOOL-26 TOOL-27 TOOL-29 -->

## A circuit from a netlist or a schematic

<!-- berc:covers IMP-22 TOOL-32 -->

The text form names every device, its terminals and its values. `docs/circuit-format.md` describes it.

<!-- berc:from command circuit show -->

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

<!-- berc:from-end -->

<!-- berc:from command circuit part -->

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

<!-- berc:from-end -->

<!-- berc:from command circuit convert -->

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

<!-- berc:from-end -->
