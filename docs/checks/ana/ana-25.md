# `ANA-25` Over-specified part a chain cannot use

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-planned">○</span> planned | hard, depends on NET-5, NET-10, NET-25, CFG-5, CFG-8 |

<!-- berc:facts-end -->

**Looks at.** The chains (`NET-25`), each stage's figures, the class figure table (`CFG-8`), the part's grade within its family.

**What it catches.** A part whose figure on a chain is far better than the chain can use: its contribution referred to the sink is below `negligible` (default 10 %) of the chain's total on that figure from the other stages and below what the sink resolves, and the part is a precision or premium grade of its class (a 0.05 % 3 ppm/K reference in front of a 10-bit ADC, a zero-drift op-amp after a 1 % divider, a 100 fs oscillator for a 12-bit converter at a low input frequency, a low-noise LDO behind which a switcher path follows).

**Why it matters.** Premium grades cost several times more and have fewer second sources; where the chain cannot use the figure, it is lost cost. Often it is a leftover of a copied design or a part picked without the chain in view.

**Example.** A 24-bit-class 1 ppm/K reference for an MCU's 12-bit ADC with ±2 LSB INL: the ADC's own error is a hundred times larger.

**How to check.** As `ANA-24`, on the same chains and figures. Report a part that the part data marks as a [precision grade](../../part-database.md#precision-grades) when all of these hold in every chain it serves:

- Its error, its drift and its noise are all known, and each is at most `negligible` (default 10 %) of what the rest of the chain adds, one step of the converter included. The resistors of dividers and gain networks count with their tolerance and temperature coefficient; one without these figures adds nothing, so a finding can be missed but not made up.
- Each is below what the converter tells apart: its own error for the error, one step for the drift, one step or its own noise for the noise.
- It serves nothing but chains that were read. A reference that also feeds a connector is not judged.

An amplifier before a converter with a programmable gain is not judged, as the netlist does not tell the gain.

**Fix.** A general grade of the same family, or raise the stage that limits the chain if the precision is wanted.

**Relation.** ≈ `PAS-41` and `BOM-19`, which judge one circuit block and stay their own checks; this one judges the chain across blocks.

**References.** As `ANA-24`.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
