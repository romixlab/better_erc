# `LAY-40` Part, via or copper step in a flex bend

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-planned">○</span> planned | hard, depends on TOOL-3, CFG-2 |

<!-- berc:facts-end -->

**Looks at.** The bend zones of a flex or rigid-flex board as the project states them, and the parts, vias, tracks and stiffeners in them.

**What it catches.** A part, a via or the edge of a stiffener in a bend, a track that changes its width or does not cross at a right angle there, and a bend radius too small for the thickness and the number of layers.

**Why it matters.** All strain of the bend gathers at a step in the copper or the thickness. The track cracks there, after some bends or at once.

**Example.** The edge of a stiffener and a via sit in the bend line of a two-layer flex.

**How to check.** The project file states the zones and the radius. Without them the check does not run. In a zone look for parts, holes, width steps and the angle of each track.

**Fix.** Move the features out of the bend, cross it at a right angle with an even width, and use rounded corners.

**References.** IPC-2223, *Sectional Design Standard for Flexible and Rigid-Flexible Printed Boards*.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
