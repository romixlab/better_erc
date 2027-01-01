# `WIRE-19` KiCad's own ERC or DRC has open errors

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-done">●</span> done | mid, depends on TOOL-3 |

**Data it needs:** graph, KiCad report.

<!-- berc:facts-end -->

**Looks at.** The JSON reports that KiCad's ERC and DRC write, and the age of each against the sheets and the board.

**What it catches.** Violations of KiCad's own rules that are neither fixed nor excluded: nets not routed, shorts, copper too close, isolated fills, overlapping courtyards, holes too close, dangling wires. One finding for each rule.

**Why it matters.** KiCad knows the board's design rules, and only its DRC checks them all. A board ordered with open violations has a missing track or a short more often than one would think: the last run was before the last edit, or its window was closed with a promise to look later.

**Example.** A track is moved on the evening before the order and a via stays behind. The ratsnest line is two millimetres long and hidden under a part. The DRC would list one unconnected item; nobody ran it again.

**How to check.** Make the two reports beside the design, with the names KiCad gives them:

```sh
kicad-cli sch erc --format json --severity-all board.kicad_sch
kicad-cli pcb drc --format json --severity-all --schematic-parity --refill-zones board.kicad_pcb
```

They are `board-erc.json` and `board-drc.json`. Leave `--refill-zones` out where the KiCad version does not know it, and fill the zones before saving. `WIRE-19.reports` names other files. With `WIRE-19.run` set to `yes`, each run of the checks starts the `kicad-cli` of the PC itself, which takes some seconds; the board file is not changed, but KiCad may write its `.kicad_prl` beside it. Without a report and without that setting, the check does not run.

- **Severity.** Unrouted nets (`unconnected_items`) and shorts (`shorting_items`) are errors. Every other rule has the severity KiCad gives it in this project. Excluded violations are not reported; [`WIRE-17`](wire-17.md) lists the exclusions without a reason.
- **Reported once.** A rule that a check here covers is left to that check: a pin without a connection to [`WIRE-8`](wire-8.md), a power pin without a source to [`RAIL-5`](../rail/rail-5.md), the parity of board and schematic to [`LAY-1`](../lay/lay-1.md), silk on pads to [`LAY-23`](../lay/lay-23.md). A note counts what was left, by rule and check.
- **Libraries.** KiCad also compares the design with the libraries of the PC it runs on. A PC without them would report every part, so these rules are left out and counted in a note; [`LIB-17`](../lib/lib-17.md) reads the libraries.
- **Age.** When a design file was saved more than a minute after the report, its findings are estimates and a note says which file it was. Files of one checkout have nearly the same time, so a report in git is not taken for old there: its date is among the facts.
- **Other boards.** A report that names another board file is not used.

**Fix.** Open the checker in KiCad and fix each violation, or exclude it with a comment that says why it is right. Then make the report again.

**References.** KiCad command-line interface, `pcb drc` and `sch erc` ([docs.kicad.org/10.0/en/cli](https://docs.kicad.org/10.0/en/cli/cli.html)); KiCad source, `pcbnew/drc/drc_item.cpp` and `eeschema/erc/erc_item.cpp`, the rule keys; report schemas [`drc.v1`](https://schemas.kicad.org/drc.v1.json) and [`erc.v1`](https://schemas.kicad.org/erc.v1.json).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."WIRE-19"]`, or for one run with `--set WIRE-19.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `WIRE-19.reports` | unset | the JSON reports of KiCad's ERC and DRC, relative to the project directory; unset: `NAME-erc.json` and `NAME-drc.json` beside the design, as `kicad-cli` names them |
| `WIRE-19.run` | `no` | whether the run starts the `kicad-cli` of this PC for fresh reports instead of reading files; each of its two checks takes some seconds |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only WIRE-19` reports on it.

### `wire-19_open_drc`

<div class="berc-sheet" markdown>
![The test schematic wire-19_open_drc](../../assets/schematics/wire-19_open_drc.svg#only-light){ width="1347" }
![The test schematic wire-19_open_drc](../../assets/schematics/wire-19_open_drc-dark.svg#only-dark){ width="1347" }
</div>

```text
  error      WIRE-19 #9v7   KiCad's DRC has one violation of `clearance` open (Clearance violation (zone clearance 0.3000 mm; actual 0.1500 mm)), at R1, on /GND and /VOUT
                            board wire-19_open_drc, item DRC clearance
                            related: net /GND, net /VOUT, part R1
                            clearance 1 = Pad 1 [/VOUT] of R1 on F.Cu; Zone [/GND] on F.Cu, priority 0 (derived DRC report wire-19_open_drc-drc.json)
                            report made = 2027-01-01T08:54:04 (derived DRC report wire-19_open_drc-drc.json)
                            fix: open the checker in KiCad and fix each one, or exclude it there with a comment that says why, then make the report again
                            input in1:560bdc3166f91b40
  error      WIRE-19 #qe5   KiCad's DRC has 10 violations of `unconnected_items` open (Missing connection between items), at R1, R2 and R3, on /AGND, /GND and /VOUT
                            board wire-19_open_drc, item DRC unconnected_items
                            related: net /AGND, net /GND, net /VOUT, part R1, part R2, part R3
                            unconnected_items 1 = Pad 1 [/VOUT] of R2 on F.Cu; Pad 1 [/VOUT] of R1 on F.Cu (derived DRC report wire-19_open_drc-drc.json)
                            unconnected_items 2 = Pad 2 [/GND] of R1 on F.Cu; Via [/GND] on F.Cu - B.Cu (derived DRC report wire-19_open_drc-drc.json)
                            unconnected_items 3 = Pad 2 [/GND] of R1 on F.Cu; Pad 1 [/GND] of R3 on F.Cu (derived DRC report wire-19_open_drc-drc.json)
                            report made = 2027-01-01T08:54:04 (derived DRC report wire-19_open_drc-drc.json)
                            fix: open the checker in KiCad and fix each one, or exclude it there with a comment that says why, then make the report again
                            input in1:a3ac024927c4af33
  warning    WIRE-19 #w0j   KiCad's DRC has 3 violations of `isolated_copper` open (Isolated copper fill), on /GND
                            board wire-19_open_drc, item DRC isolated_copper
                            related: net /GND
                            isolated_copper 1 = Zone [/GND] on F.Cu, priority 0 (derived DRC report wire-19_open_drc-drc.json)
                            isolated_copper 2 = Zone [/GND] on F.Cu, priority 1 (derived DRC report wire-19_open_drc-drc.json)
                            isolated_copper 3 = Zone [/GND] on B.Cu, priority 0 (derived DRC report wire-19_open_drc-drc.json)
                            report made = 2027-01-01T08:54:04 (derived DRC report wire-19_open_drc-drc.json)
                            fix: open the checker in KiCad and fix each one, or exclude it there with a comment that says why, then make the report again
                            input in1:649f8101c3faacfb
  warning    WIRE-19 #4jq   KiCad's DRC has 6 violations of `via_dangling` open (Via is not connected or connected on only one layer), on /AGND
                            board wire-19_open_drc, item DRC via_dangling
                            related: net /AGND
                            via_dangling 1 = Via [/AGND] on F.Cu - B.Cu (derived DRC report wire-19_open_drc-drc.json)
                            via_dangling 2 = Via [/AGND] on F.Cu - B.Cu (derived DRC report wire-19_open_drc-drc.json)
                            via_dangling 3 = Via [/AGND] on F.Cu - B.Cu (derived DRC report wire-19_open_drc-drc.json)
                            report made = 2027-01-01T08:54:04 (derived DRC report wire-19_open_drc-drc.json)
                            fix: open the checker in KiCad and fix each one, or exclude it there with a comment that says why, then make the report again
                            input in1:172611b405e9b021
```

<!-- berc:generated-end -->
