# `LAY-38` Part bodies overlap or hang over a cutout

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-planned">○</span> planned | hard, depends on TOOL-3 |

<!-- berc:facts-end -->

**Looks at.** The courtyards and bodies of the parts, the board outline and its cutouts.

**What it catches.** Two courtyards that overlap, a part that hangs over a cutout or is partly off the board, and copper of another part inside a courtyard.

**Why it matters.** Two bodies in one place cannot both be fitted. A part over a cutout has no support and no joint there.

**Example.** A capacitor sits under the overhang of a USB socket.

**How to check.** Compare the courtyards on each side pair by pair, and each courtyard with the outline and its cutouts. Connectors at the edge may hang over it. Parts stacked on purpose get a waiver.

**Fix.** Move one of the parts.

**References.** IPC-7351, *Generic Requirements for Surface Mount Design and Land Pattern Standard*, courtyard excess.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
