# `CONN-19` High voltage and logic on adjacent pins

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-5, VIEW-11 |

<!-- berc:facts-end -->

**Looks at.** Net voltages, connector pin geometry.

**What it catches.** A net well above the logic level (a battery, 12-48 V, a VBUS that can reach 20 V, a motor or relay output) on a pin next to a logic or analog signal of the same connector.

**Why it matters.** Two failure modes: creepage and clearance inside the housing and on the board between the two pads (the rating of `CONN-12` assumes a voltage between any neighbours), and the far more common wrong-pin fault, where a shifted plug, a bent pin or a probe bridges the high voltage onto the logic pin, which survives at most a few volts above its rail.

**Example.** B153A's J101: VBUS_SW on pin 10 (5 V, up to 20 V once the host negotiated PD) sits between USB D− on pin 9 (hub port 3) and the relay output RL1 on pin 11. A probe slipping from pin 10 to pin 9 puts up to 20 V on the hub's downstream D−.

**How to check.** Net voltages (`NET-5`, project) and pin neighbours from the connector geometry; report a pair where one net is above a threshold (project, or 2× the other net's level) and the other is logic or analog.

**Fix.** A ground or a spare pin between them, the high-voltage net at the end of the row, or on its own connector; creepage per the voltage (IEC 62368-1, IPC-2221) on the board under the connector.

**References.** IEC 62368-1; IPC-2221; DS13560 Table 22 (what a logic pin may take); catalogue `CONN-12`, `CONN-18`.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
