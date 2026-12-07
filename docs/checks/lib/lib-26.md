# `LIB-26` 3D model file not in millimetres

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-planned">○</span> planned | easy, depends on IMP-20 |

<!-- berc:facts-end -->

**Looks at.** The model file.

**What it catches.** A STEP file whose length unit is not the millimetre (metres, inches).

**Why it matters.** KiCad and better_erc convert it, so the model is placed right. But some tools do not, and a model in metres meshed with a tolerance meant in millimetres comes out coarse; a library is easier to keep when every file is in one unit.

**Example.** A vendor model exported in inches.

**How to check.** The unit of the file's top-level shape (`erc_step::Model::unit`); better_erc: `berc fp model`.

**Fix.** Export the model again in millimetres.

**References.** ISO 10303-41 (units).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
