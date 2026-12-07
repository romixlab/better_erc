# `DRV-2` High-side MOSFETs driven incorrectly

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-5, NET-7 |

<!-- berc:facts-end -->

**Looks at.** FET channel type, rails, the drive level.

**What it catches.** A FET between a rail and a load (high side) whose gate drive cannot switch it: an N-channel FET with its gate driven from logic at or below the rail voltage, or a P-channel FET whose gate is driven by a logic pin whose high level is below its source (rail) voltage.

**Why it matters.** An N-channel high-side FET needs its gate a few volts *above* the rail to be fully on; driven from logic it becomes a source follower and the load sees the gate voltage minus VGS(th), with the FET burning the rest. A P-channel FET turns off only when its gate reaches the source voltage: a 3.3 V GPIO on the gate of a PMOS on 12 V leaves VGS at −8.7 V, on for good, and the 12 V flows into the GPIO through any gate-source resistor.

**Example.** A PMOS load switch on 12 V with its gate wired straight to a 3.3 V MCU pin: the load is always on, and the MCU pin clamps the gate through its protection diode. The working form is the one on B153A, where the MCU drives Q101 and Q101 pulls the gate of the VBUS switch Q102 down.

**How to check.** FETs whose source is on a rail and whose drain feeds a load; compare the gate net's levels with the source voltage per channel type.

**Fix.** PMOS: a small NMOS or NPN as level shifter, with a gate-source pull-up. NMOS high side: a driver with a bootstrap or charge pump (`DRV-16`), or turn it into a low-side switch where the load allows (`DRV-13`).

**References.** SLUA618 §5.1 "High-Side Drivers for P-Channel Devices" (§5.1.1 direct drive, §5.1.2 level-shifted drive, Figure 20), §5.2 "High-Side Direct Drivers for N-Channel Devices"; SLVA716 §2-5 (PMOS discrete circuits); Toshiba gate drive §2.4 "High-side drive from a half or full bridge".

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
