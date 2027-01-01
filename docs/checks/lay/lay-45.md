# `LAY-45` Stub on a fast net

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-planned">○</span> planned | hard, depends on TOOL-3, NET-37 |

<!-- berc:facts-end -->

**Looks at.** The fast nets (`NET-37`) and the copper that leaves the way between their parts.

**What it catches.** A branch to a test point, an unfitted part or a second load on a clock or a pair that is longer than a set limit.

**Why it matters.** The open end of a branch reflects the signal back into the line. At a quarter wavelength it takes the signal out altogether.

**Example.** A branch of 12 mm goes from USB D+ to a test point.

**How to check.** Find the copper that is not on the way from the driver to the load and measure it to its far end. Report the longest branch of each net.

**Fix.** Route the line through the pad of the test point or the part, and keep options for other parts at the line.

**References.** TI SPRAAR7J, *High-Speed Interface Layout Guidelines*, Appendix A: no stubs on pairs ([ti.com](https://www.ti.com/lit/an/spraar7j/spraar7j.pdf)).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
