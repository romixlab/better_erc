# `PAS-32` Unshielded or semi-shielded power inductor near circuits sensitive to magnetic fields

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | hard, depends on NET-23, NET-24, TOOL-3 |

<!-- berc:facts-end -->

**Looks at.** The inductor's shielding, the board's sensitive circuits and their distance (layout).

**What it catches.** Unshielded (drum, bobbin) or semi-shielded power inductors on boards with circuits a stray magnetic field disturbs: Hall sensors and current sensors, audio and microphone inputs, crystals, reed switches, current-sense loops, other inductors.

**Why it matters.** An open core's field returns through the air around it, couples into nearby loops and radiates. Würth: unshielded inductors are generally the worst offenders for EMI; semi-shielded parts suit boards where nothing nearby is very sensitive. A switching inductor's field also induces audible noise in audio paths and offsets in Hall sensors.

**Example.** A drum-core buck inductor 5 mm from a Hall current sensor: an offset that changes with the converter's load.

**How to check.** On a board with the layout, report unshielded or semi-shielded power inductors within a distance (default 10 mm) of parts in sensitive roles; without the layout, list them as candidates when the board has such parts.

**Fix.** A shielded or moulded inductor, more distance, or orientation that keeps the winding start on the switching node.

**References.** WE047; WE118.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
