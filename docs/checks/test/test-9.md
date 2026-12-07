# `TEST-9` Fixture needle within its tolerance of the pad's edge or of another pad

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | mid, depends on `NET-13`, layout |

**Data it needs:** layout, project file: links.

<!-- berc:facts-end -->

**Looks at.** A position link's needles as `TEST-8` places them, the pad each lands on and the link's `tolerance_mm`.

**What it catches.** A needle on its pad, but closer to the pad's edge than the tolerance, or within the tolerance of a second pad.

**Why it matters.** Needles land off their drawn position by the plate's drill tolerance, the needle's play and the board's position on its locating pins. A needle drawn near the edge misses its pad on some boards and fixtures, the intermittent failure on good boards that is hardest to find. Near a second pad it can short the two nets.

**Example.** A 1.5 mm test pad with the needle drawn 0.6 mm off its centre: 0.15 mm inside the edge, less than the 0.3 mm tolerance.

**How to check.** For each needle on a pad, the distance from the needle to the pad's edge against the tolerance, and the distance to every other pad facing the needles.

**Fix.** Centre the needle on its pad, or make the pad larger.

**References.** PCBCart TP (pad diameter against probe accuracy).

<!-- berc:generated (written by `just book`) -->

TEST-9 also fires on the test schematics of other checks: `test-8_pogo_needles`.

<!-- berc:generated-end -->
