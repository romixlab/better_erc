# `TEST-10` Two fixture needles on one pad

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | mid, depends on `NET-13`, layout |

**Data it needs:** layout, board pads, project file: links.

<!-- berc:facts-end -->

**Looks at.** A position link's needles as `TEST-8` places them, and the pad each lands on.

**What it catches.** Two or more needles that land on the same pad of the board under test.

**Why it matters.** A second needle on a pad is usually a copy that should have gone to another net, which then has no needle. In the system the two needles' breakout nets are joined through the pad, so a fixture that drives them apart shorts its own channels.

**Example.** Needles `TP3` and `TP4` of the breakout both land on header pin `J1.1`, while `J1.2` has none.

**How to check.** Group the needles by the pad they land on; a group of two or more is a finding.

**Fix.** Give each needle a pad of its own. Two needles on one pad are right for a 4-wire (Kelvin) measurement: waive the finding there.

**References.** Wikipedia, In-circuit testing (bed of nails).

<!-- berc:generated (written by `just book`) -->

TEST-10 also fires on the test schematics of other checks: `test-8_pogo_needles`.

<!-- berc:generated-end -->
