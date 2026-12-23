---
name: berc-board-tools
description: Use when asking where a net goes or what a part connects to with `berc net` / `berc part`, getting divider voltages and other circuit figures with `berc calc`, reviewing KiCad file changes in git with `berc textconv`, comparing two designs' nets or placements with `berc diff`, finding which nets a hand probe reaches with `berc probe-access`, or listing the parts and pins of designs as JSON with `berc parts list`.
---
# berc board tools

Commands beside the checks. None runs a check unless `--findings` is given.

## Where a net goes, what a part connects to

```sh
berc net USB_VBUS_S                  # names, pins by group, passives on it and what is behind them, rails
berc net U301.PD2 hw/board --depth 2 # a pin as REF.PIN (number or name) names its net
berc net HUB_EN --sch                # the net drawn top to bottom; --ascii for plain characters
berc part U301 --pins 'PA*'          # value, MPNs, footprint, rails, each pin with net and other ends
berc part R303 --findings --json     # also the findings that name it (as slow as berc check)
```

- Net name: full name (`/MCU/USB_VBUS_S`), label on any sheet, last part of name, or `REF.PIN`. Exact match first, then case, then part of name.
- `--depth N` (default 1) follows that many two-pin passives; tree stops at rails and grounds. Passives named as checks see them: pull-up, pull-down, series, decoupling, filter.
- `--pins` takes glob (`PA*`), exact pin number, or part of name, alternate or net (`usart`).
- `--variant V` applies variant's DNP. `--json` = `--format json`, schema version in output.
- Exit 2 when nothing or several things match: give fuller name. Use these to answer "what is on this net" before reading `.kicad_sch` by hand.

## Circuit figures

```sh
berc calc hw/board                               # every calculation, everything powered
berc calc --list                                 # calculations and their inputs; reads no design
berc calc --only divider --part R12              # one calculation, circuits with R12 (also --net N)
berc calc --only divider --set top=5.25          # input over design's value; needs exactly one --only
berc calc --state sleep --format md > calc.md    # a power state of the project file; also json (schema 1, base units)
```

Each figure = nominal, then lowest and highest over tolerances, with source of every value. Resistor without stated tolerance assumed 5 %, marked so. Figure that cannot be worked out shows `unknown` with reason, never zero. `--all` lists entries with no known figure too. Linked boards count as one circuit. Details: `docs/calculations.md`.

## Readable git diffs of KiCad files

```sh
git config --global diff.kicad.textconv "berc textconv"
```

and in repo's `.gitattributes` (or `.git/info/attributes` for yourself):

```gitattributes
*.kicad_sch diff=kicad
*.kicad_pcb diff=kicad
*.kicad_pro diff=kicad
```

`git diff`, `git log -p`, `git show` and lazygit then show parts, values, fields, nets, settings, one fact per line. Moves and reorders give no diff. Use to review KiCad change before describing or committing it.

- `berc textconv FILE` prints text directly; `--with-geometry` adds positions, rotations, wires, tracks; `--all` shows `.kicad_pro` settings folded away as KiCad 10.0.6 defaults.
- `git diff --no-textconv` shows raw file once.
- `git diff --stat` counts raw lines whatever textconv shows.
- Leave `diff.kicad.cachetextconv` off. If someone turned it on, clear after berc upgrade: `git update-ref -d refs/notes/textconv/kicad`.

## Compare two designs

```sh
berc diff --nets A B          # any designs with nets: KiCad project/schematic, netlist, Altium EDIF/WireList, OrCAD, Smart PDF
berc diff --pnp A B           # PnP files (KiCad, Altium, Allegro CSV), .kicad_pcb, or projects with a board
```

- `--nets` matches nets by set of pins they connect, so renamed nets pair up. Lists renamed, removed, added nets and net class changes. Use to compare schematic with vendor's Smart PDF or netlist from another tool.
- `--pnp` compares position, rotation, side, value, package per reference. Board compared with PnP file first brought into PnP frame: `--origin page` (default) or `aux` (KiCad's `--use-drill-file-origin`), y up. `--exclude-dnp` and `--exclude-from-bom` match fab output. `--tolerance MM` and `--rotation-tolerance DEG` allow slack.

## Probe access

```sh
berc probe-access hw/board                       # table per net: top, bottom (yes / series / -), vias, pads to touch
berc probe-access hw/board --format json         # schema 1; ignore unknown fields and kinds
berc probe-access hw/board --passive-size-min 0603 --part-pitch-min 1.27 --connector-pitch-min 2.54
```

Needs `.kicad_pcb`. Counts test points and connectors (fitted or not), pads marked `pad_prop_testpoint`, two-terminal passives 0402 and up, leads of other parts at 0.65 mm pitch or more. Never counts USB, HDMI, RJ45, card, FPC/FFC and coax connectors, pads under QFN/DFN/SON/LGA/BGA/CSP bodies, or enclosed thermal pads. One series resistor, ferrite, net tie or jumper away counts as `series` (net tie counts as direct). Run on layout before ordering boards; nets with `-` on both sides need test point or opened via.

## List parts and pins

```sh
berc parts list hw/board                                   # one line per part
berc parts list hw/*/*.kicad_pro --format json > parts.json   # many designs, each part with its pins
```

JSON (schema 1): `designs[].parts[]`, each entry same as `berc part REF --json`: `reference`, `value`, `class`, `symbol`, `mpns`, `footprint`, `dnp`, `pins[]` with `pin`, `name`, `etype`, `net`, `use` (`supply`, `chip_select`, ...), `active_low`, `no_connect`. Use one call, never `berc part` in a loop. Design that fails to read has `error`, exit code 2, others still listed.

## Command usage on this PC

`berc usage` counts runs per command from local record (`$BERC_USAGE_FILE`, else `$XDG_STATE_HOME/berc/usage.tsv`, else `~/.local/state/berc/usage.tsv`); nothing sent anywhere. `BERC_USAGE=off` records nothing.

## Where to read more

- `docs/net-lookup.md`, `docs/calculations.md`, `docs/git-diffs.md`, `docs/probe-access.md`, `berc diff --help`
