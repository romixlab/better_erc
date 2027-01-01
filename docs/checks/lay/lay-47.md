# `LAY-47` Part opposite a BGA

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-planned">○</span> planned | mid, depends on TOOL-3 |

<!-- berc:facts-end -->

**Looks at.** The BGA and wafer-level packages, and the parts on the other side of the board under them.

**What it catches.** A BGA with another BGA, an IC, a crystal, a connector or another larger part straight under it on the other side.

**Why it matters.** Neither part can be reworked without heating the other, and an X-ray picture shows the balls of two BGAs on top of each other. The joints of a BGA also take stress badly, and a part pressed on from the other side adds to it. Decoupling capacitors there are normal and are not counted.

**Example.** A DDR memory sits straight under the processor on a board that is meant for repair.

**How to check.** Compare the field of balls of each package on one side with the bodies of the parts on the other. A package has balls when the name of its footprint says so (`BGA`, `WLCSP`, `WLP`), or when all its numbered surface-mount pads are round and numbered as a grid (`A1`, `B2`); connectors are left out. The body is the box around the fab drawing, without one the box around the pads; of a BGA only the balls count. Resistors, diodes, ferrite beads and capacitors without polarity are normal there and are left out, as is a part whose kind is not known. Each finding is a candidate: the place is often chosen on purpose, for short lines or a small board.

**Fix.** Move one of them, or waive the finding where the height or the routing asks for it.

**References.** IPC-7095, *Design and Assembly Process Implementation for Ball Grid Arrays*; Altair PollEx DFM, *Placement at Reverse Side* ([help.altair.com](https://help.altair.com/Pollex/topics/pollex/verification/dfm_placement_at_reverse_side_r.htm)); CircuitNet, *BGA components on both sides* ([circuitnet.com](https://www.circuitnet.com/experts/86544.html)).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
