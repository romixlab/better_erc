# `PAS-25` Current-sense shunt whose technology limits the accuracy

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-23, NET-24, RPT-11 |

<!-- berc:facts-end -->

**Looks at.** The shunt's value, technology, terminals, its whole-part TCR.

**What it catches.** Resistors used as current shunts (between a sense amplifier's inputs, or in a converter's current-sense path) that are standard thick-film chips, or two-terminal parts below about 10 mΩ where the terminations and solder are a sizeable part of the value. Kelvin routing and copper in the path are `ANA-4` and `ANA-23`.

**Why it matters.** Metal-strip and metal-plate shunts have elements under 20 ppm/K, but the whole part including its copper terminals is specified at ±75 ppm/K at best and ±400 ppm/K below 1 mΩ (Vishay WSL). Thick-film chips are worse and pulse-sensitive. At a few milliohms the solder joints add enough resistance that ADI measured a 22 % error on a 0.5 mΩ part without Kelvin pads, under 1 % with a four-pad layout.

**Example.** A 5 mΩ 1206 thick-film chip as a motor-current shunt: the reading drifts with the motor's heating and the shunt shifts after a stall.

**How to check.** For resistors with role `Shunt`, report thick-film technology, and values below a threshold (default 10 mΩ) in a two-terminal part; include the whole-part TCR in the measurement error with `RPT-11`.

**Fix.** A metal-element shunt (Vishay WSL, Rohm PMR, wide-terminal types), a four-terminal part below 10 mΩ, Kelvin pads.

**References.** V-WSL; ADI-SHUNT; R-PMR; R-LTR.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
