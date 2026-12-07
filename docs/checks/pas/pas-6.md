# `PAS-6` Class 2 or 3 ceramic where the capacitance sets a frequency, time or corner that must hold

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-7, NET-23, NET-24, CFG-7 |

<!-- berc:facts-end -->

**Looks at.** The capacitor's role (timing, oscillator, filter, integrator) and its dielectric.

**What it catches.** X5R, X7R, X6S, X7S, Y5V or Z5U capacitors that set a time or a frequency: RC timers and one-shots, RT/CT pins of oscillators and converters, VCO tank and PLL loop filter capacitors, active filter capacitors, integrators, LC oscillators. Crystal load capacitors are `CLK-2`'s.

**Why it matters.** Class 2 capacitance moves by percent where class 1 moves by ppm: ±15 % over temperature for X7R, a few percent per decade of hours of ageing (reset by every reflow), tens of percent lower at a DC bias, and lower again at small AC levels than at the 1 Vrms it is specified at. A timer computed for 1 s runs 0.7 s hot, a filter corner moves, a PLL loop loses phase margin.

**Example.** A converter's CT pin with a 1 nF X7R: the switching frequency drifts with temperature and differs board to board after reflow.

**How to check.** For capacitors in the roles `Timing`, `LoopFilter`, `FilterCorner`, `Integrator` and `Oscillator` (from pin functions and topology), report a class 2 or 3 dielectric. Values above what class 1 offers in that case size get a note that film or a different time constant (larger R, smaller C) is the way out.

**Fix.** C0G/NP0 (available up to about 0.1 µF in small cases), PPS or PP film above that; or redesign for a larger resistor and a smaller capacitor.

**References.** ADI-CER (temperature and bias); MUR-VOLT (DC and AC level); MUR-AGE and KEM-X7R (ageing, 3 % per decade-hour, and de-ageing above the Curie point); KEM-C0G (±30 ppm/K, no ageing); MUR-GRM (EIA codes); ST-AN2867 for the crystal case.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
