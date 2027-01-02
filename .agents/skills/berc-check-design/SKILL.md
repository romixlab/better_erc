---
name: berc-check-design
description: Use when running `berc check` on a design, reading its findings, getting a "not run" check to run, listing the states of a product with `berc states`, tuning the berc.toml project file, waiving findings, linking boards, or setting up CI with a baseline. Not for drawing style (berc-schematic-drawing) or parts.lock.toml (berc-parts-footprints).
---
# Check a design with berc

<!-- Blocks between `berc:from` lines are written by `just skills-text` from the code and the book; edit their source, not this file. -->

`berc check` reads the design files itself and runs every check of the catalogue that has its data. A check without its data never guesses: it is listed under "Not run" with what would enable it.

## Rules

<!-- berc:from guidance -->

Every finding is work to do, whatever its severity: warnings and suggestions too,
and the drawing ones (DRAW, WIRE, NAME) as much as the electrical ones.
Fix its cause in the design (`berc explain ID` says how; `berc place-fields` moves crowded fields).
Waive only what is right as it is, and say in the waiver why it is right.
Do not add a baseline, raise a threshold or turn a check off only to pass.

<!-- berc:from-end -->

- Never invent the reason of a waiver, and never put a person's name on one they did not agree to. Ask when the design does not say why it is right.
- A stale waiver is judged again, not renewed.
- Give the design its missing data before turning a check off.
- A finding id such as `#ttq` is for the next command only. Store the fingerprint from the JSON report instead.

## List the states of the product first

The checks look at the product only in its listed states: Off, All on, and those in the project file. A board that sleeps, runs from its battery or works without a module has faults that show in no other state. So before the findings are read:

1. Run `berc states`. It lists the switches, the states, and the switches that no state changes yet (`SEQ-10`).
2. Find out from the design documents and the firmware which combinations the product is really used in. Ask when they do not say.
3. Write each with `berc states set`, with a `--description` that says when the product is in it.
4. Do not add every combination, and do not add one that never happens only to silence `SEQ-10`: waive that with the reason.

<!-- berc:from command states -->

The states of a product and its switches: linked boards, sources, supplies.

Without a command it lists them, with what each switch takes down and the switches that no state changes yet. `set` and `remove` write the states to the project file (berc.toml).

```sh
berc states [OPTIONS] [PROJECT]
berc states <COMMAND>
```

- `[PROJECT]`: The design: a directory with one design in it, or a design file; default `.`
- `--variant <V>`: The variant whose fitted parts count
- `--all`: Name the parts that lose their supply with a switch too, not only how many they are; JSON always does
- `--format <FORMAT>`: How to show them (`text`, `json`); default `text`

A state is the set of switches that are not in their usual position: a linked board detached, a source absent, a supply off. The checks run in the states listed here, and in no other combination. Every project has Off (every source absent) and All on.

Exit codes: 0 shown or written, 2 usage or read error, or a switch the design does not have.

```sh
berc states hw/board
berc states set sleep supply:+3V3_SENS --description 'firmware stops the sensors'
berc states set on-battery source:J1 --volts VBAT=3.0..4.2 --project hw/board
berc states set bare board:display
berc states remove sleep
berc states --format json | jq '.switches[].key'
```

<!-- berc:from-end -->

<!-- berc:from command states set -->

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

<!-- berc:from-end -->

<!-- berc:from command states remove -->

Remove a state from the project file.

```sh
berc states remove [OPTIONS] <NAME>
```

- `<NAME>`: The state's name
- `--project <PATH>`: The design: a directory with one design in it, or a design file; default `.`

<!-- berc:from-end -->

`--state` of `berc check` and `berc calc` tries a combination without writing it: `--state source:J1 --state supply:+3V3_SENS`.

## Run the checks

<!-- berc:from command check -->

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

<!-- berc:from-end -->

A board file without its schematic (`.kicad_pcb`, IPC-2581, ODB++) runs the checks that its data allows; the others are listed as not run. `--board FILE` adds a board file of any of these tools to a schematic or netlist.

## Read the report

<!-- berc:from section start.md#check-a-design -->

Give `berc check` the folder of a project, its `.kicad_pro` file, or its root `.kicad_sch` file. Without a path, it checks the design in the current folder. Here is the start of what it says about the demo board:

```console
$ berc check sensor_node
sensor_node (kicad: 4 sheets, 29 parts, 45 nets)

RAIL - Rails and regulators
  error      RAIL-2 #3y9    +3V3 is named for 3.3 V but the divider R3 and R4 sets U2 to 3.933 V
                            net +3V3, part R3, part R4, part U2
                            U2 feedback reference = 800 mV (datasheet SLVSAG7F table 7.5 p. 5, PWM mode)
                            R3 = 470 kΩ (sch power.kicad_sch)
                            R4 = 120 kΩ (sch power.kicad_sch)
                            U2 output = 3.933 V (derived the reference of U2 (partdb builtin:ti/tps62130.toml TPS6213x) through its divider R3, R4)
                            +3V3 voltage by name = 3.3 V (derived voltage from the net name)
                            fix: resistors for the voltage the rail is meant to have, or a net name with the voltage they set
                            input in1:08019a4e3ef1a280
                            leads to error RATE-11 #89a: U3 (STM32G0B1KBT6) VDD/VDDA gets up to 4.069 V from +3V3, above its absolute maximum of 4 V
                            leads to warning RATE-11 #4x6: U4 (OPT4060DTSR) VDD gets up to 4.069 V from +3V3, above its operating maximum of 3.6 V
...
```

The first line says what was read: 4 sheets with 29 parts and 45 nets. Then come the findings, the worst first. A *finding* is one thing that a check has to say about your design.

This one is a real mistake, and KiCad's own electrical rules check does not see it, because every pin is connected to something allowed. Two resistors tell the converter U2 which voltage to make. With the values in the schematic it makes 3.9 V on a net that is called `+3V3`, and the board would damage its microcontroller at the first power-up.

Go on with [the report](https://berc.vhrd.tech/book/first/report/), which explains what each line of a finding means, or go straight to [the answers](https://berc.vhrd.tech/book/first/answer/) and correct it.

<!-- berc:from-end -->

<!-- berc:from section first/report.md#what-a-finding-says -->

With `--only` the report has just the checks you name. This is the finding about the 3.3 V supply again:

```console
$ berc check sensor_node --only RAIL-2
...
RAIL - Rails and regulators
  error      RAIL-2 #3y9    +3V3 is named for 3.3 V but the divider R3 and R4 sets U2 to 3.933 V
                            net +3V3, part R3, part R4, part U2
                            U2 feedback reference = 800 mV (datasheet SLVSAG7F table 7.5 p. 5, PWM mode)
                            R3 = 470 kΩ (sch power.kicad_sch)
                            R4 = 120 kΩ (sch power.kicad_sch)
                            U2 output = 3.933 V (derived the reference of U2 (partdb builtin:ti/tps62130.toml TPS6213x) through its divider R3, R4)
                            +3V3 voltage by name = 3.3 V (derived voltage from the net name)
                            fix: resistors for the voltage the rail is meant to have, or a net name with the voltage they set
                            input in1:08019a4e3ef1a280
...
```

A finding has these parts, from top to bottom:

- **Severity.** How bad it is when the finding is right: `error`, `warning`, `suggestion`, or `info`. A fifth one, `candidate`, marks something that better_erc suspects and cannot prove, so that a person looks at it.
- **Check ID.** `RAIL-2` is the check that reports it, made of a category and a number. The ID of a check never changes.
- **Finding id.** `#3y9` names this one finding. Use it to see only this finding (`--only '#3y9'`) or to waive it.
- **Message.** What is wrong on this design, with the values that were found.
- **Subjects.** The nets, parts, and pins that it is about, with their names from KiCad. Others that the message names follow as `related`.
- **Facts.** The values that the verdict rests on, and where each comes from: a sheet, a datasheet with its page, a default of the check, or a calculation. If a finding looks wrong, look here first.
- **Fix.** How such a mistake is usually corrected.
- **Input.** A short code for all the values above. A [waiver](https://berc.vhrd.tech/book/waivers/#when-a-waiver-stops-applying) keeps it, so that it ends when one of them changes.

<!-- berc:from-end -->

<!-- berc:from section first/report.md#read-the-summary-line -->

The last line of the numbers sums the run up:

```console
$ berc check sensor_node
...
1 error, 1 warning, 34 suggestions, 0 info, 1 candidate, 9 repeated on a sheet, 4 under their cause · checks: 591 ran, 119 not run, 1 planned · 300 ms
```

Findings shown under their cause are not in the counts: `under their cause` says how many there are. A drawing fault that a sheet has at several places is one finding with the places below it, and `repeated on a sheet` counts the others. `planned` counts the checks of the catalogue that are not written yet.

The exit code of `berc check` is 1 when any finding is an error by itself, and 0 otherwise. [Checks in CI](https://berc.vhrd.tech/book/ci/) shows how to change that limit.

<!-- berc:from-end -->

## Find out what a check is about

<!-- berc:from command explain -->

Explain a check of the catalogue (implemented or planned).

```sh
berc explain [OPTIONS] <ID>
```

- `<ID>`: The catalogue id (`I2C-3`)
- `--format <FORMAT>` (`text`, `md`); default `text`

<!-- berc:from-end -->

<!-- berc:from command checks list -->

Every check of the catalogue, implemented or planned; with --project what a run there does with each.

```sh
berc checks list [OPTIONS]
```

- `--tier <TIER>` (`easy`, `mid`, `hard`, `judgement`)
- `--status <STATUS>`: ran and not-run need --project (`ran`, `not-run`, `planned`)
- `--project <PROJECT>`: The design to tell ran from not run on
- `--format <FORMAT>` (`text`, `json`); default `text`

<!-- berc:from-end -->

## Findings that belong together

<!-- berc:from section first/report.md#when-one-mistake-causes-several-findings -->

Several checks can report what one mistake does. On the demo board, the wrong resistor gives the rail 3.9 V, and two parts on that rail are made for 3.3 V. These are three findings, but one mistake:

```mermaid
flowchart LR
    R["R4 has the wrong value"] --> A["RAIL-2: +3V3 gets 3.9 V"]
    A --> B["RATE-11: too much for U3"]
    A --> C["RATE-11: too much for U4"]
```

The report shows the finding that names the cause, with what follows from it below:

```console
$ berc check sensor_node --only RAIL-2,RATE-11
...
RAIL - Rails and regulators
  error      RAIL-2 #3y9    +3V3 is named for 3.3 V but the divider R3 and R4 sets U2 to 3.933 V
                            net +3V3, part R3, part R4, part U2
                            U2 feedback reference = 800 mV (datasheet SLVSAG7F table 7.5 p. 5, PWM mode)
                            R3 = 470 kΩ (sch power.kicad_sch)
                            R4 = 120 kΩ (sch power.kicad_sch)
                            U2 output = 3.933 V (derived the reference of U2 (partdb builtin:ti/tps62130.toml TPS6213x) through its divider R3, R4)
                            +3V3 voltage by name = 3.3 V (derived voltage from the net name)
                            fix: resistors for the voltage the rail is meant to have, or a net name with the voltage they set
                            input in1:08019a4e3ef1a280
                            leads to error RATE-11 #89a: U3 (STM32G0B1KBT6) VDD/VDDA gets up to 4.069 V from +3V3, above its absolute maximum of 4 V
                            leads to warning RATE-11 #4x6: U4 (OPT4060DTSR) VDD gets up to 4.069 V from +3V3, above its operating maximum of 3.6 V
...
```

Each line that starts with `leads to` is a consequence. The finding shown has the highest severity of all of them, and says so when its own is lower. Correct the cause first: the consequences go with it. A part that would not stand the right voltage either keeps a finding of its own, because the correction would not help it.

<!-- berc:from-end -->

<!-- berc:from section engine.md#how-certain-a-finding-is -->

A finding is `certain` when every fact it rests on comes from the design or a stated source. It is an `estimate` when one fact is assumed, such as a part class taken from the designator prefix, or reconstructed, such as a Smart PDF property bound to its part by where its popup is drawn. A Smart PDF's netlist, read from its bookmarks, is as certain as a netlist file.

A `candidate` is not a rule. It comes from a judgement check and is a list for a person or a language model to look at; it never counts as an error and never fails a run.

<!-- berc:from-end -->

## Get a check to run that lacks data

<!-- berc:from needs -->

| Need | Data | What to do |
|---|---|---|
| `rails` | power rails and grounds (NET-5) | name rails `+3V3`, `VDD_1V8`, grounds `GND`, or use power symbols and power pins |
| `rail-voltages` | rail voltages with their sources (NET-5) | set them under `[nets]` in the project file |
| `pin-roles` | what each pin is for (NET-7) | name the symbols' pins as the datasheet does, or set roles under `[parts.REF.pins]` in the project file |
| `pin-thresholds` | input thresholds and output levels (NET-7) | name the symbols' pins as the datasheet does, or set roles under `[parts.REF.pins]` in the project file |
| `pin-functions` | alternate and reset-time pin functions (NET-12) | give the MCU's full part number in its value or MPN field |
| `passive-tech` | what each passive is made of, with its parameters (NET-24) | add MPN fields, or `Dielectric` fields on the capacitors |
| `layout` | the board file | import the project with its .kicad_pcb |
| `board-positions` | where the parts are | import a board file, an IPC-2581 or ODB++ export, or a placement file |
| `board-pads` | the pads of the parts | import the board itself or its IPC-2581 or ODB++ export, not a placement file |
| `board-nets` | the nets of the pads and the copper | export the board with its netlist, or import the board itself |
| `board-copper` | the tracks and vias | import the board itself or its IPC-2581 or ODB++ export, not a placement file |
| `board-fills` | the copper of the filled zones | fill all zones (B in KiCad's board editor), save the board and import it again |
| `board-zones` | the settings of the zones and the rule areas | import the board from its own tool: exchange files carry only the finished copper |
| `board-mask` | the openings in the solder mask | export the board with its solder mask layers, or import the board itself |
| `board-paste` | the openings for the solder paste | export the board with its solder paste layers, or import the board itself |
| `board-silk` | the silkscreen | export the board with its silkscreen layers, or import the board itself |
| `board-fab` | the fabrication drawing of the parts | export the board with its assembly layers, or import the board itself |
| `board-courtyard` | the courtyards of the parts | export the board with its courtyard layers, or import the board itself |
| `board-outline` | the edge of the board | draw the board's edge on its own layer and export it with the board |
| `board-stackup` | the thickness of each layer of the stackup | enter the stackup in the board setup (KiCad: Board Setup, Physical Stackup) and save the board |
| `board-drills` | the drilled holes | import the board itself, or its IPC-2581 or ODB++ export with the drill layers |
| `board-via-fill` | how the vias are covered and filled | set tenting, plugging, filling and capping in the board setup (KiCad 10), or state it in the fab notes |
| `board-library` | the footprints' library names, attributes and 3D models | import the board from its own tool: exchange files do not carry library data |
| `board-texts` | the texts of the board as characters | import the board from its own tool: many exchange files draw their texts as lines without the words |
| `board-part-silk` | which part each shape of the silkscreen belongs to | import the board itself or its IPC-2581 export: an ODB++ job does not say it |
| `current-fills` | every zone filled, and no fill older than the copper around it | fill all zones (B in KiCad's board editor), save the board and import it again |
| `drawing` | labels, no-connect flags, sheet pins | import the .kicad_sch, not a netlist |
| `geometry` | the sheets as drawn: symbol boxes, wires, text extents (NET-26) | import the .kicad_sch, not a netlist or a PDF |
| `colour-theme` | KiCad colour themes, given with --theme | pass KiCad's colors/*.json with --theme |
| `ecad-project` | the KiCad project file: ERC and DRC rule severities and exclusions | import the schematic with its .kicad_pro |
| `part-db` | part data (CFG-5) | describe the part in a TOML file in `parts/` beside the project file |
| `parts-lock` | the parts snapshot, parts.lock.toml (CFG-9) | `berc parts refresh` writes parts.lock.toml |
| `libraries` | the KiCad libraries and 3D model files of this PC, read with --set libraries.read=yes | --set libraries.read=yes, or `read = "yes"` under `[libraries]` in the project file |
| `multi-board` | several boards joined through connectors (NET-13) | join boards through connectors in the project file |
| `boot-pins` | pins that choose the boot memory at reset (NET-12, CFG-5) | give the MCU's full part number in its value or MPN field |
| `kicad-report` | a JSON report of KiCad's own ERC or DRC on the design | write them beside the design with `kicad-cli sch erc --format json` and `kicad-cli pcb drc --format json --schematic-parity`, or let this run start kicad-cli with --set WIRE-19.run=yes |
| `adc-inputs` | inputs of an ADC, in an MCU or an IC of its own (NET-7, NET-12, CFG-5) | give the MCU's full part number in its value or MPN field, or name the inputs of an ADC as its datasheet does |
| `schematic` | the schematic or a netlist, not the board file alone | `berc check SCHEMATIC --board FILE` joins the two |
| `project:KEY` | a key of the better_erc project file (CFG-2), or a setting given with --set | `--set KEY=VALUE`, or the key in the project file |

<!-- berc:from-end -->

## The project file

<!-- berc:from section project-file.md#what-goes-in-it -->

| Table | What it holds |
|---|---|
| `[nets]` | the voltage, current, kind, speed, sleep level, impedance, source resistance, trickle charge, braking energy, and load of a net |
| `[states]` | the [states of the product](https://berc.vhrd.tech/book/project-file/#states-of-the-product), such as sleep or without the display board, that the checks run in |
| `[blocks]` | the [blocks of the block diagram](https://berc.vhrd.tech/book/project-file/#name-the-blocks-of-the-diagram) |
| `[intent]` | [what kind of board it is](https://berc.vhrd.tech/book/project-file/#say-what-kind-of-board-it-is), and what the design is for: its ambient temperature, environment, isolation voltage, field updates, timekeeping, sound, debouncing, and life |
| `[connectors]` | what a connector meets: its cable, hot plugging, ratings, self-test, and battery polarity |
| `[derating]` | how far below its rating a part must work |
| `[checks]` | checks to skip, severities and thresholds |
| `[drawing]`, `[grounds]`, `[i2c]`, `[libraries]` | settings shared by several checks and tools |
| `[report]` | the units messages are written in |
| `[parts]` | where the parts snapshot lives; pin roles of a part, see [Part internals](https://berc.vhrd.tech/book/part-internals/); the [RGMII delay](https://berc.vhrd.tech/book/project-file/#say-who-delays-the-rgmii-clocks) of an Ethernet PHY; the [functions of its pins](https://berc.vhrd.tech/book/project-file/#say-what-a-pin-does), and [what holds their lines](https://berc.vhrd.tech/book/project-file/#say-what-holds-a-line-from-inside-a-part) |
| `[functions]` | what the [pins of an IC](https://berc.vhrd.tech/book/project-file/#say-what-a-pin-does) do, by part number |
| `[internals]` | connector pinouts and modules of your own, see [Part internals](https://berc.vhrd.tech/book/part-internals/), and boards linked to this one, see [Linked boards](https://berc.vhrd.tech/book/linked-boards/) |
| `[bends]`, `[stiffeners]` | where a [flex board bends](https://berc.vhrd.tech/book/project-file/#say-where-a-flex-board-bends), and where something stiffens it |
| `[[waiver]]` | findings accepted on this design, see [Waivers](https://berc.vhrd.tech/book/waivers/) |

Datasheet facts of your own parts go in separate files, see [Part files of the project](https://berc.vhrd.tech/book/project-file/#part-files-of-the-project).

The sections below take them one at a time.

<!-- berc:from-end -->

<!-- berc:from section project-file.md#change-how-a-check-runs -->

The `[checks]` table turns checks off, changes their severity and sets their thresholds:

```toml
[checks]
disabled = ["NAME-5"]
severity = { "I2C-3" = "warning" }

[checks."I2C-9"]
min_pull_up = 2200
```

- `disabled` lists check IDs not to run.
- `severity` gives a check a severity over the catalogue's: `error`, `warning`, `suggestion` or `info`.
- `[checks."ID"]` sets the check's thresholds by the names it declares. Each check's page lists them under **Settings**, with their defaults.

A threshold given on the command line with `--set ID.NAME=VALUE` wins over the file. A check ID the catalogue does not have is a warning in the report.

<!-- berc:from-end -->

Before you waive a group of findings that are only true of another kind of board, state under `[intent]` what this board is: `stage`, `host_board`, `power`, `leakage` and `mounting`. The checks that follow a fact then report one severity lower and name it. State only what the person says or the design shows, never a fact chosen to quieten the report. A finding that can mean damage keeps its severity.

Every table and key, with examples: [references/project-file.md](references/project-file.md).

When a finding comes from a wrong reading of an IC's pin, such as `GPIO0` used as power good, state the function instead of waiving the finding: `GPIO0 = "power_good"` under `[parts.U4.functions]`, or under `[functions."TPS6213*"]` for every part of that number. The words are in [Say what a pin does](https://berc.vhrd.tech/project-file/#say-what-a-pin-does).

## Waive a finding

<!-- berc:from command waive -->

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

<!-- berc:from-end -->

<!-- berc:from section waivers.md#when-a-waiver-stops-applying -->

```mermaid
stateDiagram-v2
    [*] --> Applied: berc waive
    Applied --> Stale: a value that it judged changes
    Applied --> Expired: its last day is over
    Applied --> Unmatched: the finding is gone
    Stale --> Applied: waive again
    Expired --> Applied: waive again
    Unmatched --> [*]: remove the waiver
```

While a waiver is stale or expired, its finding counts again.

A waiver is keyed on the finding's fingerprint: the check ID and the sorted names of its subjects. The fingerprint does not change when a sheet is redrawn or parts move, only when the subjects change.

So a waiver could outlive what it judged. A capacitor accepted at 6.3 V on a 3.3 V rail would stay accepted after the rail became 5 V. To prevent that, checks that judge values (ratings, part data against requirements) give their findings an input hash: a hash of every value the verdict rests on, written `in1:` and 16 hex digits. `berc waive` stores it in the waiver.

A waiver with an input hash applies only while the finding's hash is the same. When any input changes, the waiver is stale, the finding counts again, and the report says so:

```text
project board.berc.toml: waiver of RATE-1:part C4 (Jane Doe, 2026-11-25) is stale, the finding stands: its inputs changed (in1:3f0c... then, in1:91aa... now)
```

A waiver also stops applying after its `expires` day. A waiver that matches no finding, because the finding was fixed or its subjects renamed, is listed as a note, so the file can be cleaned up. Only a check that ran can say so: a run with `--only` stays silent about the waivers of the other checks.

<!-- berc:from-end -->

## More

- [references/ci.md](references/ci.md): a CI job, baselines, output formats, exit codes
- [references/linked-boards.md](references/linked-boards.md): connectors, modules, and boards checked together
- [references/part-files.md](references/part-files.md): a part's class, limits and pins stated in the project's `parts/` folder

<!-- berc:covers IMP-1 IMP-3 IMP-4 IMP-5 IMP-12 IMP-13 IMP-14 IMP-25 IMP-26 CFG-9 CFG-10 CFG-11 CFG-13 CFG-14 CFG-15 RPT-22 RPT-23 RPT-24 RPT-25 RPT-27 RPT-28 RPT-29 RPT-32 TOOL-4 TOOL-5 TOOL-24 -->
