# `RF-9` Radio with nothing on its RF port

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-7, NET-10 |

<!-- berc:facts-end -->

**Looks at.** RF pin roles, RF path to an antenna, connector or load.

**What it catches.** A radio or PA whose RF port, followed through its matching network, ends at no antenna, RF connector or termination: an unconnected pin, a DNP 0 Ω, or a matching network that stops at nothing.

**Why it matters.** A transmitter into an open reflects all of its power back into the PA. Datasheets limit the mismatch the PA survives: Semtech allows at most 10:1 VSWR at the SX126x antenna port, and Espressif warns that running with RF enabled and no antenna "may result in unstable behavior or potential damage to the RF circuit". Firmware that starts the radio stack by default makes this a real risk on a board where the antenna was left off.

**Example.** An SX1262 board whose antenna is a PCB trace drawn only in the layout: the schematic RF net ends at the last matching capacitor, and nothing tells a reviewer (or better_erc) whether an antenna is there. Or a variant where the u.FL is DNP to save cost while the firmware still transmits.

**How to check.** From each RF-role pin follow the series parts (`NET-10`); the path must end at a part of class antenna, RF connector or a 50 Ω load. A layout-only antenna should be in the schematic as a part (an `AE` designator, net-tie style), so the check can see it.

**Fix.** Put every antenna in the schematic as a part, fit a 50 Ω load or connector on variants without one, and keep the radio's transmitter off in firmware when no antenna is fitted.

**References.** SX1261/2 DS Table 3-3 (VSWR 10:1 at the antenna port); ESP32-C3 HDG §1.3.6 (note on running without an antenna).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
