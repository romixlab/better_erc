# `RF-2` RF net to connector without PI network

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-7 |

<!-- berc:facts-end -->

**Looks at.** RF nets, connector and antenna classes, parts on the net.

**What it catches.** An RF net that reaches an antenna feed or an RF connector (u.FL, SMA, MHF4) without a shunt-series-shunt (π) footprint group just before it.

**Why it matters.** The antenna is the part whose impedance the designer controls least: ground-plane size, housing, battery, PCB thickness and nearby parts all detune it, and so does a cable to an external antenna. Antenna vendors give matching values for their evaluation board only and tell you to expect different ones on yours. A π network costs three 0402 footprints; filled with one 0 Ω or a DC-block capacitor it is invisible when the antenna happens to be matched, and it is the only way to fix a mismatch without a new board spin. A VSWR above 2 (return loss under 9.5 dB) already costs link budget.

**Example.** A 2450AT18A100 chip antenna fed straight from a 50 Ω trace. Johanson's own evaluation board needs a 1.0 pF / 2.7 nH / 3.9 nH network to match it, and the datasheet notes that the values and topology on a client's PCB will be different. TI says the same for its inverted-F PCB antenna: add a π network close to the feed point.

**How to check.** For each RF net ending at a part of class antenna or RF connector (`LIB-2` class data), look for a shunt part, a series part and another shunt part (caps, inductors, 0 Ω, DNP allowed) on the path between the RF source and that part.

**Fix.** Three footprints right at the feed point: shunt, series, shunt. Fit the series one with 0 Ω or a DC-block capacitor and leave the shunts DNP until the board is measured.

**References.** AN058 §3.4 (VSWR, pi-matching recommendation), §6.2.5 (antenna matching); SWRU120D §1; 2450AT18A100 "Mounting Considerations"; ESP32-C3 HDG §1.3.6 (CLC near the antenna).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
