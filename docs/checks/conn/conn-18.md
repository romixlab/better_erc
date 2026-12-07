# `CONN-18` Power and ground on adjacent pins

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-planned">○</span> planned | mid, depends on VIEW-11, NET-5 |

<!-- berc:facts-end -->

**Looks at.** Connector pin geometry, power and ground nets.

**What it catches.** A supply pin directly next to a ground pin, where a plug inserted at an angle or shifted by one pin, a probe that slips, or a solder bridge shorts the supply.

**Why it matters.** A tilted insertion into an unshrouded header, or a jumper wire one pin off, shorts the two nearest pins. Supply next to ground makes that short a dead short of the supply; a signal or a spare pin between them turns it into a recoverable fault.

**Example.** B153A's J101: +3V3 on pin 5 right next to GND on pin 6. A jumper wire one pin off, or a probe slipping while measuring 3.3 V, shorts the board's only logic rail. On B200A's J102, +5V0_OUT on 29 faces GND on 30; the polyfuse limits it, but only after the rail has dipped.

**How to check.** From the connector geometry (`VIEW-11`), neighbours of each power pin in the same row and across rows; report a ground (or another rail) next to a power net (`NET-5`).

**Fix.** A signal or a spare pin between supply and ground, a shrouded or keyed connector, or a fuse or current limit on the supply.

**References.** Catalogue `CONN-7`; Ott §2.16 (pin assignment in ribbon cables).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
