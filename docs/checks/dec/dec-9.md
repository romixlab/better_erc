# `DEC-9` Ferrite bead in series with a high-current rail

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | mid, depends on CFG-2, RPT-2 |

<!-- berc:facts-end -->

**Looks at.** Bead rated current and DCR (library), rail current (project).

**What it catches.** A ferrite bead on a rail whose current is near or above the bead's rating, or whose DC resistance drops the rail by more than the load tolerates.

**Why it matters.** Bead impedance falls sharply with DC current as the ferrite saturates: a 600 Ω bead at 0 A can be under 100 Ω at half its rated current, so the filter does nothing exactly when the load is busy. Its DCR (0.1-0.5 Ω for small beads) also drops the rail: 0.3 Ω at 1 A is 0.3 V, a tenth of a 3.3 V rail.

**Example.** An 0603 bead labelled 600 Ω at 100 MHz, rated 1.3 A with 0.15 Ω DCR, feeding a 1 A camera module: at 1 A its impedance is a fraction of the label value, and the module sees 150 mV less.

**How to check.** Bead rated current and DCR from the library; rail current from the project or a power-state report (`CFG-2`, `RPT-2`); flag above ~50 % of rating or a drop beyond the load's tolerance.

**Fix.** A bead with a much higher current rating, an LC filter with a power inductor, or no filter on that rail.

**References.** Ferrite Beads Demystified ("DC bias current considerations"); Wikipedia, Ferrite bead.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
