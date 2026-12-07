# `LIB-23` 3D model out of the courtyard

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | mid, depends on TOOL-12 |

<!-- berc:facts-end -->

**Looks at.** The footprint's courtyard and its model.

**What it catches.** A model that, seen from above and placed as KiCad places it, reaches past the footprint's courtyard (`F.CrtYd`). The finding gives how far, and the model's point furthest out.

**Why it matters.** The courtyard is what the DRC keeps parts apart by. A body wider than the courtyard means either the courtyard is too small (parts placed to it collide) or the model sits wrong on the footprint (offset or turned), so the 3D view and the STEP export show a board that will not be built that way.

**Example.** A connector model offset by its own origin's distance from the first pin: the body hangs 2 mm out of one side of the courtyard.

**How to check.** Every vertex of the placed model's mesh, projected down, tested against the courtyard's outline (every courtyard shape, even-odd), and its distance to the outline when outside. A finding past 0.005 mm. better_erc: `berc fp model`, `CourtyardFit`.

**Fix.** Fix the model's offset or rotation, or grow the courtyard to the body (IPC-7351: the body plus the courtyard excess).

**References.** IPC-7351B, courtyard excess; `LAY-3`.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
