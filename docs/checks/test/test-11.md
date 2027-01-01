# `TEST-11` Fixture needle on a pad or hole without a net

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | mid, depends on `NET-13`, layout |

**Data it needs:** layout, board pads, project file: links.

<!-- berc:facts-end -->

**Looks at.** A position link's needles as `TEST-8` places them, and the net of the pad each lands on in the board's schematic.

**What it catches.** A needle that lands on a pad the schematic connects to no net, or on a hole without copper (a mounting hole).

**Why it matters.** The needle tests nothing. In a hole it may also catch the board as it is pressed down, or bend.

**Example.** A needle placed over the mounting hole `H1`, meant for the test point beside it.

**How to check.** For each needle on a pad, the pad's net by name in the board's schematic; none is a finding.

**Fix.** Move the needle to a pad with a net, or connect the pad in the schematic.

**References.** Wikipedia, In-circuit testing (bed of nails).

<!-- berc:generated (written by `just book`) -->

TEST-11 also fires on the test schematics of other checks: `test-8_pogo_needles`.

<!-- berc:generated-end -->
