# `DRV-10` Gate drive beyond VGS(max)

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-5, NET-7 |

<!-- berc:facts-end -->

**Looks at.** VGS(max) (part data), gate and source voltages.

**What it catches.** A MOSFET whose gate-source voltage can exceed its VGS(max) rating (typically ±8, ±12 or ±20 V): most often a high-side PMOS on a rail above 20 V with its gate pulled to ground to turn it on.

**Why it matters.** The gate oxide is thin; above VGS(max) it breaks down, the gate shorts to the source or drain, and the FET fails on or off, often taking the driver with it. It may survive the first power-up and fail weeks later.

**Example.** A PMOS (±20 V gate) on a 24 V input with its gate pulled to ground by an NPN: VGS = −24 V. On B153A the PMOS Q102 switches VBUS, which can reach 20 V after USB PD, and its gate is clamped by a 5V6 zener D101 so VGS stays within rating whatever VBUS is.

**How to check.** For each FET, the extreme gate and source voltages from the rails and drive levels (`NET-5`, `NET-7`) against VGS(max) from the part data.

**Fix.** A zener (and a resistor) from gate to source, a divider in the gate drive, or a FET with a higher gate rating.

**References.** AN11158 §2.4 "Limiting values" (Table 3, VGS); SLUA618 §5.1.1 "P-Channel Direct Drive"; B153A review notes §10 (Q102, D101).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
