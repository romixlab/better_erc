# `DRV-11` MOSFET body diode conducting in the off state

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-5, NET-7 |

<!-- berc:facts-end -->

**Looks at.** FET orientation, channel type, which side is the source.

**What it catches.** A MOSFET used as a switch whose body diode is forward-biased in normal operation, so it conducts when the FET is meant to be off: source and drain swapped in the symbol or the wiring, or a load switch oriented so the load is fed through the diode.

**Why it matters.** The FET then switches nothing. The load gets power through the diode, a diode drop low; the "off" state does not exist, and the FET dissipates the diode drop times the load current when it should be fully on.

**Example.** A PMOS high-side switch drawn with its drain on the battery and its source on the load: the load sits at VBAT − 0.7 V whether the gate is driven or not. On B200A the I2C low-path bus switch Q302/Q303 is a single PMOS with its source on the bus side: a low driven from the bus reaches the TXS0102 through the body diode at about 0.6 V, which the review flagged for a V_OL margin check at 1.8 V.

**How to check.** For each FET, compare the voltages of the source and drain nets in the off state; for a PMOS the body diode conducts when the drain is above the source, for an NMOS when the source is above the drain.

**Fix.** Swap source and drain (PMOS high-side switch: source on the supply), or use a back-to-back pair (`DRV-6`).

**References.** AN11158 §2.2 "Pinning information", §2.6.2.4 "Diode characteristics"; SLVA139 Figure 3 "PMOS FET in the Power Path"; SLVAE57 §4.1; B200A review notes §8 (Q302/Q303).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
