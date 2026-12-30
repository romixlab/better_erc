# `ANA-25` Over-specified part a chain cannot use

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress | hard, depends on NET-5, NET-10, NET-25, CFG-5, CFG-8 |

**Missing:** microcontroller pins that can be ADC inputs but serve as digital ones, which hide the finding; bandwidth, jitter, PSRR and leakage; power and clock chains; converters as the over-specified part.

**Data it needs:** graph, part classes, values, rails, rail voltages, pin roles, signal following, part data. **Folds in:** [`PAS-41`](../pas/pas-41.md), [`BOM-19`](../bom/bom-19.md).

<!-- berc:facts-end -->

**Looks at.** The chains (`NET-25`), each stage's figures, the class figure table (`CFG-8`), the part's grade within its family.

**What it catches.** A part whose figure on a chain is far better than the chain can use: its contribution referred to the sink is below `negligible` (default 10 %) of the chain's total on that figure from the other stages and below what the sink resolves, and the part is a precision or premium grade of its class (a 0.05 % 3 ppm/K reference in front of a 10-bit ADC, a zero-drift op-amp after a 1 % divider, a 100 fs oscillator for a 12-bit converter at a low input frequency, a low-noise LDO behind which a switcher path follows).

**Why it matters.** Premium grades cost several times more and have fewer second sources; where the chain cannot use the figure, it is lost cost. Often it is a leftover of a copied design or a part picked without the chain in view.

**Example.** A 24-bit-class 1 ppm/K reference for an MCU's 12-bit ADC with ±2 LSB INL: the ADC's own error is a hundred times larger.

**How to check.** As `ANA-24`, on the same chains and figures. Report a part that the part data marks as a [precision grade](../../part-database.md#precision-grades) when all of these hold in every chain it serves:

- Its error, its drift and its noise are all known, and each is at most `negligible` (default 10 %) of what the rest of the chain adds, one step of the converter included. The resistors of dividers and gain networks count with their tolerance and temperature coefficient; one without these figures adds nothing, so a finding can be missed but not made up.
- Each is below what the converter tells apart: its own error for the error, one step for the drift, one step or its own noise for the noise.
- It serves nothing but chains that were read. A reference that also feeds a connector or another circuit, directly or behind its buffer, is not judged.

An amplifier before a converter with a programmable gain is not judged, as the netlist does not tell the gain.

**Fix.** A general grade of the same family, or raise the stage that limits the chain if the precision is wanted.

**Relation.** ≈ `PAS-41` and `BOM-19`, which judge one circuit block and stay their own checks; this one judges the chain across blocks.

**References.** As `ANA-24`.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."ANA-25"]`, or for one run with `--set ANA-25.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `ANA-25.negligible` | 10 % | the share of what the rest of the chain adds below which a part's own is negligible |
| `ANA-25.temperature_swing` | 30 K | how far the board goes from 25 °C when the project states no ambient temperatures |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only ANA-25` reports on it.

### `ana-25_unused_precision`

<div class="berc-sheet" markdown>
![The test schematic ana-25_unused_precision](../../assets/schematics/ana-25_unused_precision.svg#only-light){ width="1799" }
![The test schematic ana-25_unused_precision](../../assets/schematics/ana-25_unused_precision-dark.svg#only-dark){ width="1799" }
</div>

```text
  suggestion ANA-25 #hs4    U1 is a precision part that the readings of U2 cannot use: error 0.025 % against 1.2 %, drift with temperature 75 ppm against 0.32 % and noise below 10 Hz 0.5 ppm against 0.024 % of full scale from the rest of the chain (estimate)
                            part U1
                            related: part U2
                            U1 reference_error = 0.025 % (datasheet SBOS410O table 6.6 p. 9)
                            U2 adc_error = 0.18 % (datasheet DS13560 table 65 p. 103, 7.5 LSB at 12 bits)
                            R1 tolerance = 1 % (derived passive technology)
                            R2 tolerance = 1 % (derived passive technology)
                            U1 reference_drift = 2.5 ppm/K (datasheet SBOS410O table 6.6 p. 9, -40 °C to 125 °C)
                            R1 tcr = 100 ppm/K (derived passive technology)
                            R2 tcr = 100 ppm/K (derived passive technology)
                            U1 reference_noise (typical) = 0.5 ppm (datasheet SBOS410O table 6.6 p. 9, 0.1 Hz to 10 Hz)
                            grade = precision (datasheet SBOS410O section 1 p. 1, enhanced grade)
                            farthest from 25 °C = 30 K (assumed ANA-25.temperature_swing)
                            negligible = 10 % (derived ANA-25 default)
                            fix: a general grade for U1, or a better part where the rest of the chain adds the most
                            input in1:838ddaa3b5a6a8e9
```

<!-- berc:generated-end -->
