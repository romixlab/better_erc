# `DRAW-23` Value or a field says DNP, NF or DNF while the part's DNP attribute is not set: the sheet, the BOM and the placement files disagree ≈ BOM-13

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-20 |

<!-- berc:facts-end -->

**Looks at.** Symbol fields and attributes.

**What it catches.** A part whose value or another field says DNP, DNF, NF or DNM while its DNP attribute (in the variant view, `NET-20`) is not set.

**Why it matters.** The text marks nothing: the part stays in the BOM and placement files and is bought and placed with a value of "DNP"; the sheet does not cross it out.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
