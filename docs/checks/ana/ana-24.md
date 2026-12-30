# `ANA-24` Weakest link wastes a precise part of its chain

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | hard, depends on NET-5, NET-10, NET-25, CFG-5, CFG-8 |

<!-- berc:facts-end -->

**Looks at.** The chains through the board (`NET-25`), each stage's figures from part data, the class figure table (`CFG-8`).

**What it catches.** Along any chain the analyses can follow (a signal path: sensor, amplifier, filter, ADC; a reference path: reference, buffer, ADC or DAC reference input; a power path: LDO, switcher, reference; a clock path: oscillator, PLL or clock buffer, converter or PHY), a stage whose contribution on a figure that matters for that chain (noise density, offset, drift, initial accuracy, bandwidth and slew, jitter, PSRR against upstream ripple, leakage, resolution) swamps what a precise part elsewhere in the chain delivers: a precision reference buffered by an op-amp whose offset and noise are larger than the reference's own, a 24-bit ADC on a reference whose noise exceeds the ADC's noise floor, a low-noise LDO fed or followed by a path whose ripple its PSRR cannot remove, a low-jitter oscillator through a clock buffer with ten times its jitter. ICs and passives are stages alike (a thick-film gain resistor, a class 2 filter capacitor).

**Why it matters.** A chain is only as good as its weakest stage on each figure; the precise part was chosen and paid for, and its figure is lost in the stage after or before it. The mismatch is an architectural oversight that per-part checks do not see, because each part is fine on its own.

**Example.** A 2 ppm/K, 3 µVpp reference buffered by a general-purpose op-amp with 3 mV offset and 10 µV/K drift: the buffer sets the reference's accuracy a hundred times over.

**How to check.** No pair-specific rules. For each ADC input, take the signal path and the reference path (`NET-25`): op-amps with their gain, current-sense amplifiers, dividers, the reference. Refer the error, the drift and the noise from 0.1 Hz to 10 Hz of each stage to the full scale of the converter with the class figure table (`CFG-8`). Report a stage that adds more than `dominance` (default 3×) times what a part marked as a [precision grade](../../part-database.md#precision-grades) adds, more than the converter itself adds and more than one step of the converter. A drift counts over `intent.ambient` of the project file, or over `temperature_swing` (default 30 K) from 25 °C without it. A typical figure of the precise part or of the converter counts three times where the datasheet gives no limit.

- A part is wasted only when every chain it serves has such a stage. A reference that also feeds a connector or another circuit is not judged.
- A stage whose error alone is too large gives a suggestion, as a calibration removes it. A drift or a noise gives a warning.
- The reference path is not judged where the sensor may move with the reference: a bridge or a thermistor divider fed from it.
- A figure that the part data does not have is never guessed, and nothing is said about that quantity.

**Fix.** Raise the weak stage to the chain's grade (a precision buffer, a quieter reference, a post-regulator, a jitter cleaner), or drop the precise part to the grade the chain can deliver (`ANA-25`).

**Relation.** ≈ `PAS-40` and `BOM-19`: those judge the parts within one circuit block and keep firing there even when the board mixes grades on purpose; this check judges the chain across blocks. ≈ `PAS-2`, `PAS-22`, `PAS-24`, `RATE-1` where one passive is the weak stage.

**References.** ADI MT-047 (op-amp noise, RSS of noise sources), MT-037 (offset and drift), MT-031 (ADC reference and its noise), MT-200 (clock jitter and ADC SNR), LT3045 datasheet (PSRR, post-regulating a switcher); catalogue `ANA-25`.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
