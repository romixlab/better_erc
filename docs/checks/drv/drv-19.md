# `DRV-19` No gate resistor between a gate driver and a MOSFET

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-7 |

<!-- berc:facts-end -->

**Looks at.** Gate driver outputs (pin roles), FET gates.

**What it catches.** A gate driver output connected straight to a MOSFET gate with no series resistor.

**Why it matters.** The gate loop (driver output, trace, gate capacitance, return) is a series LC; without resistance it rings at every edge, which shows as EMI, gate overshoot beyond VGS(max) (`DRV-10`) and false turn-on. The gate resistor also sets the switching speed, the one knob for trading losses against EMI. A footprint with 0 Ω costs nothing and saves a rework.

**Example.** A UCC27517 driving a power FET 3 cm away with no gate resistor: the gate rings at 50 MHz with a 3 V overshoot, the board fails radiated emissions at that frequency.

**How to check.** Nets between a driver output (by pin role) and a gate with no resistor in series.

**Fix.** A gate resistor (typically 2-20 Ω) close to the gate, optionally with a diode across it for a faster turn-off.

**References.** SLUA618 §2.8 "Effects of Parasitic Components", §3.1 "PWM Direct Drive"; Toshiba gate drive §4.3 "Gate resistors and switching characteristics", §4.4.2 "Optimal gate resistor".

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
