# `LIB-25` 3D model scaled

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | easy, depends on IMP-21 |

<!-- berc:facts-end -->

**Looks at.** The footprint.

**What it catches.** A model entry with a `scale` other than 1 on any axis.

**Why it matters.** A STEP model is drawn at the package's real size; a scale makes it some other size, so heights and clearances taken from the 3D view or the export are wrong. Scales are left over from VRML models in tenths of an inch or from fitting a near-match model to another package.

**Example.** A model of a 4 mm inductor scaled by 1.25 to stand in for the 5 mm one.

**How to check.** The entry's `scale`; better_erc: `berc fp model`.

**Fix.** Use a model of the actual package at scale 1.

**References.** None.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
