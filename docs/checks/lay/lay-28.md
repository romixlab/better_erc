# `LAY-28` Differential pair skewed, uncoupled or uneven

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | hard, depends on TOOL-3, NET-37 |

<!-- berc:facts-end -->

**Looks at.** The differential pairs of the board (`NET-37`) and the way of both lines between the same two parts.

**What it catches.** A length difference above the limit of the interface, long stretches where the two lines run apart, a different number of vias, and a series part or a test point placed unevenly.

**Why it matters.** The two halves cancel each other's field only while they run side by side and arrive together. A length difference turns part of the signal into common mode, which radiates and closes the eye.

**Example.** An HDMI pair has 4 mm of skew after its ESD array: one line goes around a capacitor.

**How to check.** Compare the lengths of the two ways, part by part, with the limit of the interface. Add up the stretches where the distance between the lines is more than a multiple of the usual one. Count the holes of both.

**Fix.** Add length to the shorter line close to where the difference arises, keep the lines together around parts, and give both the same vias.

**References.** TI SPRAAR7J, *High-Speed Interface Layout Guidelines*, Appendix A ([ti.com](https://www.ti.com/lit/an/spraar7j/spraar7j.pdf)).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
