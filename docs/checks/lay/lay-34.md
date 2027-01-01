# `LAY-34` Open via in a solder pad

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | mid, depends on TOOL-3 |

<!-- berc:facts-end -->

**Looks at.** The vias whose hole is in the solder pad of a surface-mount part, and what the board file states of their filling.

**What it catches.** An unfilled via inside a small surface-mount pad, or so close to it that no mask dam is left. Thermal vias in an exposed pad are not counted.

**Why it matters.** The molten solder runs down the open hole. The joint is left with too little, and a bump of solder may appear on the other side.

**Example.** A 0.3 mm via in the pad of an 0402 decoupling capacitor.

**How to check.** Look at each hole that goes through the whole board and is in a solder pad of its own net that gets paste. A hole that the edge of the pad cuts counts too. So does one beside the pad when nothing keeps the solder away: the via is not tented, and the strip of solder mask between the two openings is gone, or is narrower than the smallest strip that the board keeps.

What the board file states of the hole decides:

- A via that is filled, capped or plugged is right.
- A via that is stated as not filled is a warning.
- Where the file does not say, the pad is a candidate, and the fab notes decide. KiCad states the filling from version 10 on. No file states it for the holes that a footprint brings.

Left out are exposed pads, whose thermal vias are [LAY-33](lay-33.md)'s, pads of `area` or more, which have solder to spare (a custom shape counts with all of its copper, and is left out when it has arcs), and blind vias, which end on copper. The default of 4 mm² is the large pad of [LAY-10](lay-10.md). The parts on one kind of footprint make one finding.

**Fix.** Move the via out of the pad with a mask dam between them, or order filled and capped vias (IPC-4761 type VII) and set it in the board file.

**References.** IPC-4761, *Design Guide for Protection of Printed Board Via Structures*. Eurocircuits, *Solder Escape/Wick* ([eurocircuits.com](https://www.eurocircuits.com/technical-guidelines/pcb-assembly-guidelines/solder-escape-wick/)), which asks for a strip of solder mask between the pad and the via.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
