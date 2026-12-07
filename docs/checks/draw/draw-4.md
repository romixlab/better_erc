# `DRAW-4` Wire end or pin on the middle of another wire without a junction: drawn as a T, not connected ≈ WIRE-15

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-26 |

<!-- berc:facts-end -->

**Looks at.** The schematic drawing (geometry).

**What it catches.** A wire end or a pin that lies on the interior of another wire with no junction there.

**Why it matters.** The eye reads a T as a joint whether the dot is there or not; KiCad joins a wire end to the middle of a wire only through a junction, so the net splits silently. ERC reports at most a dangling end.

**How to check.** Each wire end and pin against the interior of every wire segment of its sheet; no junction at that point is a finding.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
