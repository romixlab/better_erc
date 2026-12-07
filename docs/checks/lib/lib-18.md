# `LIB-18` Footprint mirrored from a bottom view

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-planned">○</span> planned | judgement, depends on TOOL-3 |

<!-- berc:facts-end -->

**Looks at.** The footprint's pad positions, the datasheet's package drawing and its view.

**What it catches.** A footprint whose pad arrangement is the mirror image of the real part, because its author read a bottom-view (or solder-side, or mating-face) drawing as a top view.

**Why it matters.** The schematic, the netlist and the layout all agree, so no automatic check sees anything; the part simply does not fit the way it is drawn, or fits rotated and connects its pins to the wrong nets. For a regulator that means input and output swapped; for a connector, every signal on the wrong pin of the mating cable. It is found at assembly or first power, and the fix is a respin.

**Example.** A TO-92 transistor footprint drawn from a pinout seen from below: E-B-C becomes C-B-E, and the 2N3904 (E-B-C) is placed reversed. Board connectors are the other classic: a D-sub's pin numbering seen from the mating face is the mirror of the solder side, so a footprint drawn from the wrong view swaps pins 1 and 5 of a DB-9.

**How to check.** Not decidable from data the tool has: it needs reading the datasheet drawing and its view. better_erc can list candidates: hand-made footprints (not from the official library) of transistors, regulators and connectors, and footprints whose pad 1 position differs from the library footprint of the same package, for a human to check against the drawing.

**Fix.** Redraw from the top-view land pattern (most datasheets give a "recommended land pattern, top view"); print the layout 1:1 and place the real part on it before ordering.

**References.** KLC F4.1 (datasheet recommendations take priority), F4.2 (pin 1 at the top left); IPC-7351B.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
