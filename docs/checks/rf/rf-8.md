# `RF-8` DC present on an RF port that cannot take it

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-planned">○</span> planned | hard, depends on NET-7, NET-10 |

<!-- berc:facts-end -->

**Looks at.** DC paths on RF nets (bias feeds, DC-short antennas), pin data.

**What it catches.** A DC voltage reaching an RF port or part not built for it: a bias tee or antenna supply fed onto the RF line with no blocking capacitor towards the radio, or a biased line meeting a DC-short antenna or a DC-coupled input.

**Why it matters.** RF inputs are often DC-coupled to the gate of an LNA or to a switch whose ports must sit at 0 V; a few volts there shift or destroy the stage. The reverse matters too: an inverted-F or PIFA antenna is grounded at one end, a DC short, so an active-antenna supply on that line is shorted to ground and only a current limiter saves the regulator. Swapping an active antenna for a passive one is enough to create this.

**Example.** A MAX-M10S board built for an active GNSS antenna: VCC_RF feeds the antenna through L3 (DC infeed) and R8 (short-circuit current limiter). Fitted later with a passive inverted-F antenna, the 3.3 V supply sees a short through the antenna; without R8 and the antenna supervisor that is VCC_RF shorted at every power-up. If the board adds an external SAW filter or LNA between bias feed and RF_IN, its input sees the antenna DC unless a DC-block capacitor (C18) is in line.

**How to check.** Follow DC through inductors, resistors and 0 Ω parts on RF nets (`NET-10`) from any rail to every RF-role pin and antenna; report a DC path that reaches a pin the part data does not mark DC-tolerant, or an antenna marked DC-short.

**Fix.** A series capacitor between the bias feed and the RF part; a current limiter (resistor or switch with limit) on any antenna supply; a supervisor or a variant rule that removes the bias when a passive antenna is fitted.

**References.** MAX-M10S IM §3.3.1 (antenna supervisor, R8), §4.3.4 (antenna power supply), Table 52 (C18 DC block); Wikipedia, Bias tee and Inverted-F antenna.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
