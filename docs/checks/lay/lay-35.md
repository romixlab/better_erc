# `LAY-35` Small part with uneven copper on its two pads

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-planned">○</span> planned | hard, depends on TOOL-3 |

<!-- berc:facts-end -->

**Looks at.** The chip parts of size 0603 and smaller, and the copper joined to each of their two pads.

**What it catches.** A small part with one pad solid in a pour and the other on a thin track.

**Why it matters.** The pad in the pour heats more slowly in the oven. The solder of the other pad melts first and its surface tension pulls the part upright.

**Example.** An 0201 capacitor has its ground pad flooded solidly and a 0.1 mm track at the other pad.

**How to check.** Add up the width of all copper that leaves each pad and compare the two sums. Above a set ratio the part is reported.

**Fix.** Thermal spokes at the pad in the pour, or tracks of like width at both pads.

**References.** IPC-7351, *Generic Requirements for Surface Mount Design and Land Pattern Standard*.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
