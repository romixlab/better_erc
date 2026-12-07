# `DRAW-10` Labels stacked next to each other but not aligned (anchors a grid step or two apart)

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-21, NET-26 |

<!-- berc:facts-end -->

**Looks at.** The schematic drawing (geometry).

**What it catches.** Horizontal labels of the same justification in one column whose anchors are a grid step or two apart in x.

**Why it matters.** A column of labels reads like a pin list; a step off looks careless.

**How to check.** Cluster labels into columns first: same justification, anchors within 5 mm in x, and each within 7.62 mm in y of the next one in the column, so labels far apart on the sheet that merely share a y band are never paired. A column whose anchors differ but by less than 5 mm is a finding. The aligned edge is the anchor: the left end of left-justified labels, the right end of right-justified ones (`DRAW-28`).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
