# `LIB-27` 3D model turned by an odd angle

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | easy, depends on IMP-21 |

<!-- berc:facts-end -->

**Looks at.** The footprint.

**What it catches.** A model entry whose `rotate` is not a multiple of 90° about some axis.

**Why it matters.** Packages are drawn square to their footprint. An odd angle is almost always a typo or a model fitted by eye; the few real cases (a part mounted at an angle) are worth a look anyway.

**Example.** `rotate (xyz 0 0 45)` left from a trial.

**How to check.** The entry's `rotate`, each angle to a millionth of a degree; better_erc: `berc fp model`.

**Fix.** Turn the model by a right angle, or rotate the footprint on the board instead.

**References.** None.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
