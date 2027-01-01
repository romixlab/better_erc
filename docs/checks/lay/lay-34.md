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

**How to check.** Look at each hole inside a pad that gets paste. A via that is filled and capped is fine. Where the source states no filling, the check says so and the fab notes decide.

**Fix.** Move the via out of the pad with a mask dam between them, or order filled and capped vias (IPC-4761 type VII) and set it in the board file.

**References.** IPC-4761, *Design Guide for Protection of Printed Board Via Structures*.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
