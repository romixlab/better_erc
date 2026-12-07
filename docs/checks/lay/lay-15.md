# `LAY-15` Mounting holes without a decision

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | hard, depends on TOOL-3 |

<!-- berc:facts-end -->

**Looks at.** Mounting hole footprints, their nets, keep-outs around them.

**What it catches.** A mounting hole whose connection was never decided (plated but on no net, so neither grounded nor isolated on purpose), or whose surroundings leave no room for the screw head and washer (copper, parts or tracks under the head's footprint).

**Why it matters.** A screw connects the board to the chassis whether intended or not. A plated hole with copper around it but no net is an unplanned antenna or an unplanned ground path; a track under the washer is shorted to the chassis when the screw is tightened or cut through over time. The grounding decision (chassis ground, through an RC, or isolated) belongs in the design, not to whoever assembles the box.

**Example.** An M3 screw (washer 7 mm in diameter) in a hole with a 6 mm keep-out: the washer overlaps a ground-adjacent 3.3 V track on the top layer; the solder mask is the only insulation and the screw's rotation scrapes it.

**How to check.** For each mounting hole, read its net and pad (plated or not) and check that copper and parts keep out of a circle sized for the screw head and washer (from the hole size, M2.5, M3, M4); report holes without a net and without an isolating keep-out.

**Fix.** Decide per hole: on the chassis or ground net with a pad for the washer, or NPTH with a keep-out sized for the washer plus tolerance.

**References.** Ott chapter 3 (grounding) and chapter 16; KiCad PCB "Rule areas (keepouts)".

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
