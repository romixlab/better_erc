# `LAY-47` Part opposite a BGA

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-planned">○</span> planned | mid, depends on TOOL-3 |

<!-- berc:facts-end -->

**Looks at.** The BGA and chip-scale packages, and the parts on the other side of the board under them.

**What it catches.** A BGA with another BGA or a fragile part straight under it on the other side.

**Why it matters.** Neither part can be reworked without heating the other, and an X-ray picture shows the balls of both on top of each other. Decoupling capacitors there are normal and are not counted.

**Example.** A DDR memory sits straight under the processor on a board that is meant for repair.

**How to check.** Compare the areas of the BGA packages on one side with those of the parts on the other.

**Fix.** Move one of them, or waive the finding where the height or the routing asks for it.

**References.** IPC-7095, *Design and Assembly Process Implementation for Ball Grid Arrays*.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
