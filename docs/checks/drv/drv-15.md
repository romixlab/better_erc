# `DRV-15` Half bridge driven by one signal and its inverter, no dead time

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | hard, depends on NET-6, NET-10, RPT-14 |

<!-- berc:facts-end -->

**Looks at.** Half-bridge topology, logic between PWM and gates.

**What it catches.** A half bridge whose high-side and low-side gates are driven by one PWM signal and its logic inverse (an inverter gate, a transistor inverter), with nothing that inserts a delay between one FET turning off and the other turning on.

**Why it matters.** FETs turn off more slowly than they turn on. With complementary drive and no dead time, both are on at once during every edge: shoot-through, a short from the rail to ground through both FETs, limited only by their resistance. The FETs heat, the supply sees current spikes, and at higher voltages they fail.

**Example.** A motor half bridge with the low side driven through a 74LVC1G04 from the high side's PWM: the inverter's few nanoseconds of delay are far shorter than the FET's turn-off time, both conduct at every edge.

**How to check.** Half bridges (`NET-6`) whose two gate nets are derived from one signal through an inverter (`NET-10`, logic data `RPT-14`) with no dead-time circuit or driver with built-in dead time.

**Fix.** A half-bridge driver with dead time, two PWM channels with dead-time insertion (complementary timer outputs), or an RC-diode delay on each turn-on.

**References.** AN2007-04 §1.1 "Reason of IGBT bridge shoot through", §2 "Calculate proper dead time"; Wikipedia, H-bridge "General" (shoot-through).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
