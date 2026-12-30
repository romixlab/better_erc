# `ANA-24` Weakest link wastes a precise part of its chain

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | hard, depends on NET-5, NET-10, NET-25, CFG-5, CFG-8 |

**Missing:** a passive as the weak stage (`PAS-40`, `BOM-16`); a converter as the precise part; bandwidth, slew, jitter, PSRR and leakage; power and clock chains; DACs; inputs behind a multiplexer; a not-run entry that names the missing figures.

**Data it needs:** graph, part classes, values, rails, rail voltages, pin roles, signal following, part data. **Folds in:** [`PAS-40`](../pas/pas-40.md), [`BOM-19`](../bom/bom-19.md).

<!-- berc:facts-end -->

**Looks at.** The chains through the board (`NET-25`), each stage's figures from part data, the class figure table (`CFG-8`).

**What it catches.** Along any chain the analyses can follow (a signal path: sensor, amplifier, filter, ADC; a reference path: reference, buffer, ADC or DAC reference input; a power path: LDO, switcher, reference; a clock path: oscillator, PLL or clock buffer, converter or PHY), a stage whose contribution on a figure that matters for that chain (noise density, offset, drift, initial accuracy, bandwidth and slew, jitter, PSRR against upstream ripple, leakage, resolution) swamps what a precise part elsewhere in the chain delivers: a precision reference buffered by an op-amp whose offset and noise are larger than the reference's own, a 24-bit ADC on a reference whose noise exceeds the ADC's noise floor, a low-noise LDO fed or followed by a path whose ripple its PSRR cannot remove, a low-jitter oscillator through a clock buffer with ten times its jitter. ICs and passives are stages alike (a thick-film gain resistor, a class 2 filter capacitor).

**Why it matters.** A chain is only as good as its weakest stage on each figure; the precise part was chosen and paid for, and its figure is lost in the stage after or before it. The mismatch is an architectural oversight that per-part checks do not see, because each part is fine on its own.

**Example.** A 2 ppm/K, 3 µVpp reference buffered by a general-purpose op-amp with 3 mV offset and 10 µV/K drift: the buffer sets the reference's accuracy a hundred times over.

**How to check.** No pair-specific rules. For each ADC input, take the signal path and the reference path (`NET-25`): op-amps with their gain, current-sense amplifiers, dividers, the reference. Refer the error, the drift and the noise from 0.1 Hz to 10 Hz of each stage to the full scale of the converter with the class figure table (`CFG-8`). Report a stage that adds more than `dominance` (default 3×) times what a part marked as a [precision grade](../../part-database.md#precision-grades) adds, more than the converter itself adds and more than one step of the converter. A drift counts over `intent.ambient` of the project file, or over `temperature_swing` (default 30 K) from 25 °C without it. A typical figure of the precise part or of the converter counts three times where the datasheet gives no limit.

- A part is wasted only when every chain it serves has such a stage. A reference that also feeds a connector or another circuit, directly or behind its buffer, is not judged.
- A stage whose error alone is too large gives a suggestion, as a calibration removes it. A drift or a noise gives a warning.
- The reference path is not judged where the sensor may move with the reference: a bridge or a thermistor divider fed from it.
- A precision amplifier before a converter with a programmable gain is not compared with the reference path, as the netlist does not tell the gain.
- A figure that the part data does not have is never guessed, and nothing is said about that quantity.

**Fix.** Raise the weak stage to the chain's grade (a precision buffer, a quieter reference, a post-regulator, a jitter cleaner), or drop the precise part to the grade the chain can deliver (`ANA-25`).

**Relation.** ≈ `PAS-40` and `BOM-19`: those judge the parts within one circuit block and keep firing there even when the board mixes grades on purpose; this check judges the chain across blocks. ≈ `PAS-2`, `PAS-22`, `PAS-24`, `RATE-1` where one passive is the weak stage.

**References.** ADI MT-047 (op-amp noise, RSS of noise sources), MT-037 (offset and drift), MT-031 (ADC reference and its noise), MT-200 (clock jitter and ADC SNR), LT3045 datasheet (PSRR, post-regulating a switcher); catalogue `ANA-25`.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."ANA-24"]`, or for one run with `--set ANA-24.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `ANA-24.dominance` | 3 | how many times what the precision part adds a weaker stage adds |
| `ANA-24.temperature_swing` | 30 K | how far the board goes from 25 °C when the project states no ambient temperatures |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only ANA-24` reports on it.

### `ana-24_weakest_stage`

<div class="berc-sheet" markdown>
![The test schematic ana-24_weakest_stage](../../assets/schematics/ana-24_weakest_stage.svg#only-light){ width="1968" }
![The test schematic ana-24_weakest_stage](../../assets/schematics/ana-24_weakest_stage-dark.svg#only-dark){ width="1968" }
</div>

```text
  warning    ANA-24 #av4    U6 wastes the precision of U4 in the readings of U5: error 4.1 % from U6 against 0.025 % from U4, drift with temperature 0.037 % from U6 against 75 ppm from U4 and noise below 10 Hz 96 ppm from U6 against 0.5 ppm from U4 of full scale (estimate)
                            part U6
                            related: part U4, part U5
                            U6 offset_voltage = 2 mV (datasheet SBOS833R section 7.10 p. 17, 5 V, -40 °C to 125 °C)
                            U4 reference_error = 0.025 % (datasheet SBOS410O table 6.6 p. 9)
                            U6 offset_drift (typical) = 600 nV/K (datasheet SBOS833R section 7.10 p. 17)
                            U4 reference_drift = 2.5 ppm/K (datasheet SBOS410O table 6.6 p. 9, -40 °C to 125 °C)
                            U6 noise_low_frequency (typical) = 4.7 µV (datasheet SBOS833R section 7.10 p. 17, 5 V)
                            U4 reference_noise (typical) = 0.5 ppm (datasheet SBOS410O table 6.6 p. 9, 0.1 Hz to 10 Hz)
                            farthest from 25 °C = 30 K (assumed ANA-24.temperature_swing)
                            dominance = 3 (derived ANA-24 default)
                            fix: a part of a better grade for U6, or a general grade for U4 where its precision is not needed
                            input in1:03e296b6863925df
  suggestion ANA-24 #d2b    U2 wastes the precision of U1 in the readings of U3: error 0.2 % from U2 against 0.025 % from U1 of full scale
                            part U2
                            related: part U1, part U3
                            U2 offset_voltage = 5 mV (datasheet SBOS923I section 5.7 p. 7, 5 V, -40 °C to 125 °C)
                            U1 reference_error = 0.025 % (datasheet SBOS410O table 6.6 p. 9)
                            dominance = 3 (derived ANA-24 default)
                            fix: a part of a better grade for U2, or a general grade for U1 where its precision is not needed
                            input in1:00665bbedf5c3be4
```

<!-- berc:generated-end -->
