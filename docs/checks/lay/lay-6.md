# `LAY-6` Polarized part without a pin-1 mark on the silk

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | hard, depends on TOOL-3 |

<!-- berc:facts-end -->

**Looks at.** Footprint silk graphics and their position on the board.

**What it catches.** A polarized part or an IC on the board with no visible pin-1 or polarity mark on the silkscreen: missing in the footprint, hidden under the part body, covered by another part, or removed by silk clipping at the solder mask.

**Why it matters.** The mark is what assembly operators and inspection compare the part against. Without it, a rotated IC or reversed diode is only found at power-up, sometimes with damage. `LIB-9` fixes the footprint; this check looks at the finished board, where a mark can still vanish under a neighbour or get clipped away.

**Example.** B125A: U3 and U12 had pin-1 text only on a mechanical layer. B135B: D201 needed a clear pin-1 mark, D601 and D603 used two different dot styles. B153A: the ISOM optocoupler had none, and rev B asks for bigger pin-1 marks with text across the board.

**How to check.** For each polarized footprint, find silk graphics near pad 1 (or the cathode) that are outside the part's body outline and not covered by another courtyard, and not clipped by the solder mask opening.

**Fix.** Add or move the mark outside the body, one style per board; a `1` next to it on dense boards.

**References.** KLC F5.1 (polarity marking / pin-1 designator; "the marking must be visible after board assembly"); B125 rev B, B135 rev C and B153 rev B change lists.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
