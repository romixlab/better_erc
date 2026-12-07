# `CLK-2` HS crystal capacitors should be high frequency rated

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | mid, depends on netlist (MPN field |

<!-- berc:facts-end -->

**Looks at.** Dielectric and tolerance of the load capacitors.

**What it catches.** Crystal load capacitors that are not class 1 (C0G/NP0) ceramics: X7R, X5R or Y5V parts, or tolerances worse than ±5 %.

**Why it matters.** The load capacitance sets the crystal's frequency (pullability is tens of ppm per pF, AN2867 §3.7). Class 2 dielectrics change capacitance with temperature, voltage and age by percent, not ppm, and have more loss at high frequency: the frequency drifts and the oscillator's margin shrinks.

**Example.** 12 pF X7R capacitors (±10 %, −15 % over temperature) on a 25 MHz Ethernet crystal with 30 ppm/pF pullability: a few pF of drift is enough to push the clock outside the ±50 ppm budget (`CLK-19`).

**How to check.** Decode the dielectric and tolerance from the capacitors' MPNs (the value field rarely says it).

**Fix.** C0G/NP0, ±5 % or better; AN2867's example and Raspberry Pi's reference design both use C0G.

**References.** AN2867 §3.7; RP2350 HW appendix A (C0G load capacitors); Wikipedia, Ceramic capacitor (class 1) [en.wikipedia.org/wiki/Ceramic_capacitor](https://en.wikipedia.org/wiki/Ceramic_capacitor).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
