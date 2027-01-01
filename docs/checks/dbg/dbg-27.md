# `DBG-27` JTAG enable pin at the wrong level

<!-- berc:facts (written by `just book`) -->
<!-- berc:facts-end -->

**Looks at.** The pins for which the part data names the level at which the debug port works (`jtag_level`), on parts whose debug clock and data reach a connector or a test point.

**What it catches.** Such a pin tied straight to the other level, or left open with nothing inside the part that holds its level.

**Why it matters.** Some parts give their JTAG pins another use by the level of one pin, or switch the port between the debugger and boundary scan. The pin is easy to take for a spare I/O or a test input to be tied off. With the wrong level the probe finds no device, and the firmware that could be at fault cannot be debugged either.

| Part | Pin |
|---|---|
| Intel MAX 10 | JTAGEN high keeps the JTAG pins. With JTAG pin sharing on in the design, a low makes them I/O pins. Pulled up inside |
| Microchip SAM E70, S70, V70, V71 | JTAGSEL low selects the SWD port, high selects boundary scan. Pulled down inside |

**Example.** A MAX 10 with JTAGEN on ground as an unused I/O pin. The first design with JTAG pin sharing on is also the last one that the JTAG header loads.

**How to check.** Look up the pin in the connection guidelines; the `COMPLIANCE_PATTERNS` of the part's BSDL file name these pins and levels too. A resistor to the other level is a deliberate choice that can be overridden: nothing is reported. `JTAGEN` of a MAX 10 on ground is a candidate only: it is right while JTAG pin sharing is off in the design, which the drawing does not show. An open pin is right where the part pulls it to its level, and is reported only where the part data says that it floats or is pulled the other way.

**Fix.** A resistor to the level that the debug port needs, and a test point if the other level has a use.

**References.** Intel PCG-01018, table 2 (JTAGEN); Microchip DS60001527, sections 16.7.3, 16.7.8 and 59.2.2 (JTAGSEL); IEEE 1149.1 (compliance enable).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
