# `LAY-5` Stitching vias

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | hard, depends on TOOL-3, CFG-2 |

<!-- berc:facts-end -->

**Looks at.** Ground vias and pours per layer, the highest frequency on the board.

**What it catches.** Ground planes and pours on different layers joined by too few vias: spacing larger than the catalogue's rule of at least six vias per wavelength of the highest frequency signal, so that the plane pair cannot be excited as a cavity.

**Why it matters.** Two planes form a parallel-plate cavity with resonances whose wavelength is set by the board size. Fast edges switching between layers (a signal via changing reference planes) inject current into that cavity; without stitching vias nearby, it rings and radiates from the board edge. Pours on outer layers connected at one point are worse: they become patch antennas.

**Example.** A board with 0.35 ns clock edges has content up to about 1 GHz. In FR-4 (εr around 4.3) the wavelength at 1 GHz is about 300 mm / √4.3 ≈ 145 mm, so six vias per wavelength means a ground via at least every 24 mm across the plane pair, and next to every signal via that changes reference planes.

**How to check.** Read ground vias and pours (`TOOL-3`), take the highest frequency from the project (`CFG-2`) or from the fastest interface, and find areas of overlapping ground pours where the largest via-free circle exceeds the spacing. Also flag outer-layer pours connected by one or two vias.

**Fix.** Stitch ground pours on a grid at the computed spacing, along board edges, and next to every via where a fast signal changes layers.

**References.** The catalogue's video ([youtu.be/kdCJxdR7L_I](https://youtu.be/kdCJxdR7L_I)); Ott chapter 16.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
