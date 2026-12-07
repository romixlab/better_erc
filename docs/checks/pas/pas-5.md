# `PAS-5` Resistors above about 1 MΩ in a precision divider or bias network

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-7, NET-23, CFG-2, RPT-6 |

<!-- berc:facts-end -->

**Looks at.** The network's resistor values and role, the pin's input current, the project's environment.

**What it catches.** A divider or bias network made of resistors in the megohm range on a node whose accuracy matters (a voltage measurement, a feedback divider of a low-power regulator, an amplifier bias), where board surface leakage, the resistors' own voltage coefficient and stability, and the input current of the pin it feeds are no longer small against the current in the network.

**Why it matters.** At 10 MΩ a microamp is 10 V; flux residues and humidity on the board give paths of hundreds of megohms to gigaohms, and thick-film chip resistors of high value have larger voltage coefficients and drift. The divider works on the bench, drifts in a humid room, and fails after a cleaning-free rework.

**Example.** A 10 MΩ / 1 MΩ divider measuring a 48 V bus into an ADC on an uncoated board: 100 MΩ of surface leakage in parallel with the 10 MΩ part is a 10 % error.

**How to check.** For dividers and bias networks in a precision role (`RPT-6` finds them), report when a resistor is above a threshold (default 1 MΩ, configurable) or the network current falls below 100 times the pin's input current plus an assumed board leakage at the project's environment (`condensing` lowers it).

**Fix.** Lower the impedance (switch the divider if quiescent current was the reason: `LEAK-7`), buffer the node, use thin-film high-value parts, guard and coat the node.

**References.** VPG-TN110 (moisture and shunting); K-RK73B and P-ERJS (TCR of high values); ANA-5 for the pin's input current; LT3045 p. 15 to 16 for guard rings and humidity on high-impedance nodes.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
