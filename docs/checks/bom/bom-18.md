# `BOM-18` Part of the reference design left out without a reason

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-planned">○</span> planned | judgement, depends on part data (typical application circuits; no FEATURES id yet |

<!-- berc:facts-end -->

**Looks at.** The resistors and capacitors that the part data gives for a pin as ones the circuit works without, and what the board has at that pin.

**What it catches.** A part whose datasheet's typical application or the vendor's evaluation board has components (filter capacitors, a bootstrap cap, a snubber, pull-ups on config pins) that the design does not, with no note why.

**Why it matters.** The typical application is what the vendor tested. Leaving a part out can be right (the EVK covers options the design does not use), but it must be a decision; unexplained omissions are where a part that "should work" does not.

**Example.** A USB hub's filter capacitors on CRFILT and PLLFILT, 1 µF, are fitted in one variant and DNP in another, as on the vendor's evaluation board, while the vendor's checklist asks for 1 µF. With no reason stated, a reviewer cannot tell which is right.

**How to check.** better_erc lists each [optional part](../../part-database.md#required-parts) of the part data that the board does not have, or has as DNP, in one candidate for the board. A pin that is not wired is not listed, because its function is not used. A pin that leads to a connector is not listed either, because the part can be on the other board. Parts that the datasheet requires are errors of other checks, such as `RAIL-16` and `DEC-5`. A person decides whether the omission is right. A part without an entry in the part data needs a comparison with the datasheet's typical application by hand. Test case `bom-18_left_out`.

**Fix.** Fit the part, or write the reason on the sheet next to it.

**References.** The part's datasheet (typical application) and evaluation board schematic; catalogue `RAIL-16`.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
