# `PAS-35` Ferrite bead feeding a low-ESR ceramic-only load: undamped resonance

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-5, NET-23, NET-24, RPT-9 |

<!-- berc:facts-end -->

**Looks at.** The bead's impedance curve, the capacitance and ESR on its load side.

**What it catches.** A ferrite bead between a supply and a load whose only decoupling is low-ESR ceramics, without a damping element (a series resistor, a lossy capacitor, a resistor across the bead).

**Why it matters.** Below its resistive band the bead is an inductance; with the MLCCs it forms an LC with almost no damping. At the resonance the filter amplifies instead of attenuating: ADI's measurements show peaks of about 10 to 15 dB, and a peak at a nearby converter's switching frequency makes the "filtered" rail noisier than the unfiltered one. DC bias lowers the bead's inductance and moves the peak up. `DEC-4` is the general caution, `DEC-9` the DC current.

**Example.** A 120 Ω bead feeding an ADC's AVDD with 10 µF and 100 nF MLCCs, from a 2 MHz buck: the resonance lands near the buck's frequency.

**How to check.** For beads in role `RailFilter`, compute the resonance from the bead's low-frequency inductance (at the rail's DC current) and the load-side capacitance, and report when no damping element exists and the resonance falls in a range with a known noise source (a converter's frequency) or a peaking above a threshold.

**Fix.** A series resistor of about the characteristic impedance with the capacitor, a resistor across the bead, an electrolytic or polymer capacitor with ESR, or a different bead.

**References.** ADI-AN1368; TIAAI2.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
