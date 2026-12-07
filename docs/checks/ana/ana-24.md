# `ANA-24` Weakest link along a chain wastes a precise part

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | hard, depends on NET-5, NET-10, NET-25, CFG-5, CFG-8 |

<!-- berc:facts-end -->

**Looks at.** The chains through the board (`NET-25`), each stage's figures from part data, the class figure table (`CFG-8`).

**What it catches.** Along any chain the analyses can follow (a signal path: sensor, amplifier, filter, ADC; a reference path: reference, buffer, ADC or DAC reference input; a power path: LDO, switcher, reference; a clock path: oscillator, PLL or clock buffer, converter or PHY), a stage whose contribution on a figure that matters for that chain (noise density, offset, drift, initial accuracy, bandwidth and slew, jitter, PSRR against upstream ripple, leakage, resolution) swamps what a precise part elsewhere in the chain delivers: a precision reference buffered by an op-amp whose offset and noise are larger than the reference's own, a 24-bit ADC on a reference whose noise exceeds the ADC's noise floor, a low-noise LDO fed or followed by a path whose ripple its PSRR cannot remove, a low-jitter oscillator through a clock buffer with ten times its jitter. ICs and passives are stages alike (a thick-film gain resistor, a class 2 filter capacitor).

**Why it matters.** A chain is only as good as its weakest stage on each figure; the precise part was chosen and paid for, and its figure is lost in the stage after or before it. The mismatch is an architectural oversight that per-part checks do not see, because each part is fine on its own.

**Example.** A 2 ppm/K, 3 µVpp reference buffered by a general-purpose op-amp with 3 mV offset and 10 µV/K drift: the buffer sets the reference's accuracy a hundred times over.

**How to check.** No pair-specific rules. For each chain from `NET-25`, take each stage's figures from part data (`CFG-5`, the lab's part store; datasheet maxima, typicals marked as such) and the class figure table (`CFG-8`), which says which figures a part class has, how each is referred through a stage (gain, attenuation by PSRR) and how stages combine on it (root sum of squares for noise and jitter, sum for offset, initial error and drift in the worst case, minimum for bandwidth). Refer every stage's contribution to one point (the chain's sink input) and report a stage whose contribution exceeds `dominance` (default 3×) that of the best-specified stage of the chain on the same figure when that best stage is of a precision grade, or exceeds what the sink can resolve (its own noise floor or LSB). The message names the figure, the weak stage, the precise part it wastes and the totals. Stages without data make the chain not run on that figure with the data that would decide it.

**Fix.** Raise the weak stage to the chain's grade (a precision buffer, a quieter reference, a post-regulator, a jitter cleaner), or drop the precise part to the grade the chain can deliver (`ANA-25`).

**Relation.** ≈ `PAS-40` and `BOM-19`: those judge the parts within one circuit block and keep firing there even when the board mixes grades on purpose; this check judges the chain across blocks. ≈ `PAS-2`, `PAS-22`, `PAS-24`, `RATE-1` where one passive is the weak stage.

**References.** ADI MT-047 (op-amp noise, RSS of noise sources), MT-037 (offset and drift), MT-031 (ADC reference and its noise), MT-200 (clock jitter and ADC SNR), LT3045 datasheet (PSRR, post-regulating a switcher); catalogue `ANA-25`.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
