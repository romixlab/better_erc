# `LVL-3` I2C thresholds may allow skipping a translator

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-4, NET-7 |

<!-- berc:facts-end -->

**Looks at.** VIH of every device on the bus, bus voltage.

**What it catches.** An I2C translator between two domains where every device on the higher side would accept the lower side's levels, so one bus at the lower voltage would do.

**Why it matters.** Translators cost a part, board space and a failure mode (`LVL-4`, `LVL-9`, `LVL-11`). Plain I2C inputs use VIH = 0.7 · VDD, which a 1.8 V pull-up never meets on a 3.3 V device, but many parts state a fixed VIH (SMBus-style 1.35 V, or "1.26 V independent of VDD" in sensors with a separate VDDIO) or have a VDDIO pin that can sit on the 1.8 V rail. With those, the translator is dead weight.

**Example.** A 1.8 V SoC talks to a 3.3 V PMIC whose SDA/SCL are specified with VIH(min) = 1.3 V and an open-drain output: pull the bus up to 1.8 V and drop the PCA9306. Before doing so, check every other device on that segment: one plain 0.7 · VDD device at 3.3 V keeps the translator.

**How to check.** For each I2C translator found by `NET-4`, read VIH of every device on the high side (`NET-7`) and compare with the low-side pull-up voltage minus margin; also check that no high-side device needs its pull-up at its own VDD for some other reason (a 5 V tolerance limit on the low side is then irrelevant, as the bus never exceeds the low rail).

**Fix.** Remove the translator, pull the whole bus to the lower rail, and note the threshold assumption in the schematic so a later part swap does not break it.

**References.** UM10204 Table 10 (VIH, note 1 on fixed levels); SMBus thresholds as in [I2C-12](../i2c/i2c-12.md); AN10441 §1.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
