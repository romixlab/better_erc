# `SEQ-13` Supplies of one part at levels that do not go together

<!-- berc:facts (written by `just book`) -->

<!-- berc:facts-end -->

**Looks at.** The relations between two supplies of a part in the [part data](../../part-database.md) (`supply_relation`: one has to equal the other, or must not be below it), and the voltages of the rails that the pins are on.

**What it catches.** Two rails that break such a relation while both are up, although each is inside its own range. The finding comes only when no voltage inside the two ranges keeps the relation.

**What it leaves out.** Two pins on one rail, also behind a ferrite bead, a fuse or an inductor. A rail whose voltage is not known. Two rails that must be equal and differ by less than the `within` of the part data, or by less than `equal_within` where the datasheet gives no figure. What happens while the rails rise belongs to [`SEQ-7`](seq-7.md).

**Why it matters.** Inside the part, diodes and level shifters join the supply domains. With the wrong one on top a current flows from the higher supply into the lower one, and the part draws too much, latches up or reads its inputs wrongly. A check of each pin against its own range sees nothing.

**Example.** An EFM32 Series 1 controller: VREGVDD and AVDD have to be equal and the highest voltage of the system. IOVDD on 3.3 V with AVDD on 2.5 V is wrong. On a SAM E70, VDDIN and VDDIO must have the same level.

**How to check.** Read the notes below the table of operating conditions: the relations stand there more often than in the table. Compare the rails of each pair.

**Fix.** Both pins on one rail. Where a pin needs another voltage, choose the rails so that the highest supply of the datasheet is the highest on the board.

**References.** Silicon Labs AN0002.1, EFM32 and EFR32 Wireless Gecko Series 1 hardware design considerations, section 2.3; Microchip SAM E70/S70/V70/V71 data sheet DS60001527, section 7.2.

<!-- berc:generated (written by `just book`) -->

<!-- berc:generated-end -->
