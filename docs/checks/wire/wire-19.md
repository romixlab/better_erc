# `WIRE-19` KiCad's own ERC or DRC has open errors

<!-- berc:facts (written by `just book`) -->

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

<!-- berc:generated-end -->
