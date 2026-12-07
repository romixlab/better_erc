# `LAY-22` Copper or parts too close to the board edge or a V-score

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | hard, depends on TOOL-3 |

<!-- berc:facts-end -->

**Looks at.** Board outline, V-score lines, copper and part positions.

**What it catches.** Copper closer than 0.5 mm to the board edge or a V-score line, and parts closer than 3 mm (the catalogue's limits).

**Why it matters.** Routing and scoring tolerance moves the edge; copper too close is exposed, cut, or shorted to the next board in a panel. Depaneling bends the board along the score: ceramic capacitors near it crack (often only later, as a short), and parts near any edge can be knocked off in handling or by the clamping strip.

**Example.** An 0805 MLCC 1 mm from a V-score: depaneling by bending cracks it; the crack does not show at test and turns into a leakage path or short on the supply weeks later.

**How to check.** Compute the distance from copper and courtyards to the board outline and to V-score lines; report items below the limits (the fab's own minimums, for example 0.2 mm from routed edges and 0.4 mm from V-cut edges at JLCPCB, are a floor, not a target).

**Fix.** Pull copper and parts back from edges and scores; orient MLCCs parallel to the score line when they must be near it; use routed tabs instead of V-scores near sensitive parts.

**References.** JLCPCB capabilities (outline: copper clearance from routed and V-cut edges); KiCad PCB "Design rules checking" ("Board edge clearance violation").

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
