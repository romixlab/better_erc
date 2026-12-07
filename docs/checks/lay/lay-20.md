# `LAY-20` Pin-1 orientation differs between connectors of one type

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-planned">○</span> planned | mid, depends on TOOL-3 |

<!-- berc:facts-end -->

**Looks at.** Connector footprints and their rotation on the board.

**What it catches.** Several connectors of the same type on one board placed with different pin-1 orientations (one with pin 1 left, the next with pin 1 right) without a reason.

**Why it matters.** People plug cables by habit: if the first header has pin 1 at the top left, they expect it on the next one. Mixed orientations lead to reversed cables, and for power headers to damage. It also makes the harness drawing harder to read.

**Example.** A board with four identical 6-pin sensor headers along one edge, three rotated 0° and one rotated 180° to ease routing: the fourth sensor gets its cable reversed at the first installation.

**How to check.** Group connectors by footprint; compare their rotation and mirroring (side of the board); report the odd ones out.

**Fix.** One orientation per connector type, or keyed connectors where routing forces a different orientation.

**References.** KLC F5.1 (pin-1 marks visible after mating); KiCad PCB "Placing and moving footprints".

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
