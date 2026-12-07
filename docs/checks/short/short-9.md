# `SHORT-9` Power to ground through a forward-biased diode or a body diode

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-5, NET-7 |

<!-- berc:facts-end -->

**Looks at.** Diode and FET orientation, rail polarity.

**What it catches.** A diode with its anode on a rail and its cathode on ground (or on a lower rail by more than a diode drop), and a MOSFET whose body diode points the same way, from a higher rail to a lower one.

**Why it matters.** A diode that should be reverse-biased (a clamp, a reverse-polarity diode, a TVS drawn as a diode) and is drawn forward is a short at power-up: the rail supplies whatever the diode can take until it fails, then usually shorted. The same with a FET whose source and drain were swapped in the symbol: the body diode conducts no matter the gate.

**Example.** A reverse-polarity diode across a 12 V input, drawn with the anode on `+12V` and the cathode on `GND`: the bench supply goes into current limit at turn-on, on a battery the diode explodes.

**How to check.** Diodes from pin names (A/K) and FETs from pin names and channel type (`LIB-3`); for each, the voltages of the two nets (`NET-5`) tell whether the diode is forward-biased in normal operation.

**Fix.** Turn the diode around; swap source and drain of the FET (`DRV-11`).

**References.** SLVA139 Figures 1-3 (series diode, NMOS in the ground return, PMOS in the power path: which way the diode must point); catalogue `DRV-11`.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
