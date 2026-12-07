# `LAY-9` No tooling holes or panel rails planned

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-planned">○</span> planned | mid, depends on TOOL-3, CFG-2 |

<!-- berc:facts-end -->

**Looks at.** Holes and outline of the board, panel data or the project's assembly plan.

**What it catches.** A board for machine assembly with no tooling holes and no plan for rails: parts close to all edges and nothing in the project saying the fab adds the panel.

**Why it matters.** The assembly line transports and clamps the board by its edges; a board with parts within a few millimetres of every edge needs rails added, otherwise it cannot go through the machine. Tooling holes locate the panel in fixtures for printing, testing and depaneling. Finding this when the assembler sends back the order delays the build.

**Example.** A 40 x 25 mm board with connectors overhanging two edges and parts 1 mm from the others, ordered "assembled" without a panel: the assembler adds 5 mm rails with mouse bites, which the connectors' overhang does not allow on those edges, and the order waits for a new panel drawing.

**How to check.** Look for NPTH holes usable as tooling holes and for a panel (a separate panel board file or panel settings in the project); where none, check whether parts sit closer to the edges than the assembler's clamping strip and report it.

**Fix.** Plan the panel with the board: rails on the edges where parts allow it, tooling holes and fiducials on the rails, or keep a clamping strip free on two opposite edges.

**References.** JLCPCB capabilities ("use 5 mm tooling edges, 2 mm tooling holes, and 1 mm fiducials" for its SMT assembly).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
