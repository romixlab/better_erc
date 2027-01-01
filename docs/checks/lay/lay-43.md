# `LAY-43` Series or filter part at the wrong end of its line

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | hard, depends on TOOL-3, NET-37 |

<!-- berc:facts-end -->

**Looks at.** The series resistors, beads and filters on fast lines and connector lines, and the parts at both ends of the line.

**What it catches.** A source series resistor beside the receiver, or an input filter in the middle of the board instead of at its connector or pin.

**Why it matters.** A series resistor matches the driver to the line. At the far end it does nothing for the reflection that it is there to stop. A filter far from its connector lets the noise couple in behind it.

**Example.** The 33 Ω resistors of RMII TXD sit at the PHY although the MAC drives them.

**How to check.** The pin types and the interface tell which end drives. Compare the length from the driver to the resistor with a set length. Lines driven from both ends are left out.

**Fix.** Move the part to the driver, or the filter to the connector.

**References.** TI SNLA079D, *AN-1469 PHYTER Design & Layout Guide* ([ti.com](https://www.ti.com/lit/an/snla079d/snla079d.pdf)).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
