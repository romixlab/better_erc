# `RAIL-7` Feedback divider impedance outside the datasheet range

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-7, RPT-6 |

<!-- berc:facts-end -->

**Looks at.** Divider values, FB bias current or the datasheet's range.

**What it catches.** A feedback divider whose resistors are so high that the FB bias current and noise pickup shift the output, or so low that the divider wastes the quiescent budget.

**Why it matters.** A 1 MΩ / 220 kΩ divider is tempting on a low-Iq design: the FB pin's bias current flows through the bottom resistor and moves Vout, and a high-impedance node next to the switch node picks up noise. A 1 kΩ divider on a 3.3 V rail burns 3 mA, more than the whole sleeping board.

**Example.** A TPS61099 (VREF 1.0 V, FB leakage up to 50 nA) set to 3.3 V with 4.7 MΩ over 2 MΩ to save microamps: 0.5 µA through the divider, only 10 times the leakage, which flows through the top resistor and can move the output by 50 nA × 4.7 MΩ = 0.24 V. The datasheet's own example uses 1 MΩ over 249 kΩ.

**How to check.** Compute the divider current and compare with 100 × IFB, or with the datasheet's recommended bottom-resistor range.

**Fix.** Keep the divider current at least 100 times the FB bias current; use the datasheet's recommended values (AP64060 Table 1 uses 22K1 for the bottom resistor) and add the feed-forward capacitor it suggests if the top resistor is large.

**References.** SLVA477 §5 (Equation 9: divider current ≥ 100 × IFB); TPS61099 §8.2.2.2 (R2 current 100 times the FB leakage), §6.5 (IFB_LKG); AP64060 "Setting the Output Voltage" (too high values make the output susceptible to noise).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
