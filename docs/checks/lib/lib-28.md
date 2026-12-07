# `LIB-28` Footprint with no 3D model shown

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-planned">○</span> planned | easy, depends on IMP-21 |

<!-- berc:facts-end -->

**Looks at.** The footprint.

**What it catches.** A footprint with copper pads that has no `(model ...)` entry, or only hidden ones. Board-only footprints and footprints without copper pads (logos, mounting holes) are left out.

**Why it matters.** The part is missing from the 3D view and the board's STEP export, so enclosure and height checks pass without it.

**Example.** A test point footprint drawn by hand, without a model.

**How to check.** The footprint's model entries and their `hide`; better_erc: `berc fp model`.

**Fix.** Add a model of the package, or mark the footprint board-only when it has no part.

**References.** None.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
