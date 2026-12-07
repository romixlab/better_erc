# `LAY-8` No fiducials on a machine-assembled board

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | mid, depends on TOOL-3, CFG-2 |

<!-- berc:facts-end -->

**Looks at.** Fiducial footprints, fine-pitch parts and their positions, assembly mode from the project.

**What it catches.** A board for machine assembly with fewer than three global fiducials, or without local fiducials near fine-pitch parts (0.5 mm pitch QFPs and smaller, BGAs).

**Why it matters.** The pick-and-place machine locates the board by its fiducials, correcting for offset, rotation and stretch of the panel. Without them it relies on the board edges or holes and places with less accuracy; fine-pitch parts end up bridged or off pad. Many assemblers add fiducials on the panel rails, but local fiducials near a fine-pitch part can only be on the board.

**Example.** A 0.4 mm pitch QFN-56 MCU on a board with no fiducials, panelised by the fab with rail fiducials only: the panel's stretch over 200 mm is enough to move the MCU's pads a fraction of the pitch.

**How to check.** Count fiducial footprints (by footprint name or attribute) on the board and their spread (not all three in one corner, not symmetric so the board can be told apart from its rotation); for each fine-pitch part, look for local fiducials near it. Only for boards the project marks as machine assembled.

**Fix.** Three global fiducials in an asymmetric pattern, 1 mm copper with a mask opening around them, and local ones at fine-pitch parts; or agree with the assembler on rail fiducials.

**References.** Wikipedia, Fiducial marker "Printed circuit boards" ([en.wikipedia.org/wiki/Fiducial_marker](https://en.wikipedia.org/wiki/Fiducial_marker)); JLCPCB capabilities (1 mm fiducials on the 5 mm tooling edges for its own assembly).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
