# `TEST-7` Test points too small or too close for the probe or fixture they are meant for (layout)

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-planned">○</span> planned | hard, depends on a layout import (none yet), `CFG-2` |

<!-- berc:facts-end -->

**Looks at.** Layout geometry (pad size, spacing, clearance to tall parts), fixture type from the project.

**What it catches.** Test pads smaller than the probe needs, closer to each other than the probe pitch allows, under solder mask, or next to tall parts the probe would hit.

**Why it matters.** A test point the fixture cannot hit reliably is worse than none: it gives intermittent failures on good boards. Spring probes on a bed of nails need pad size and pitch matched to the probe type; flying probes allow less but still have limits. Hand probing at the bench needs a pad large enough not to slip onto the neighbour.

**Example.** 0.6 mm test pads at 1.27 mm pitch next to a 6 mm tall electrolytic on a board meant for a bed-of-nails fixture with standard 2.54 mm probes: half the pads need the expensive fine-pitch probes and two cannot be reached.

**How to check.** From the layout: pad diameter, centre-to-centre spacing, mask opening, distance to parts taller than a limit; compare with the fixture class set in the project. PCBCart's guideline is a usable default: 1.0 mm pads preferred (0.9 mm acceptable), 2.54 mm spacing, clear of parts taller than about 5 mm.

**Fix.** Bigger pads, more spacing, test points away from tall parts, mask open; agree the fixture type with the assembler before layout.

**References.** PCBCart TP (pad diameter, spacing, tall-part clearance); Altium testpoint rules; Wikipedia, In-circuit testing (bed of nails and flying probe).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
