# `RATE-6` LDO current rating

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | mid, depends on RPT-2, CFG-2, CFG-5 |

<!-- berc:facts-end -->

**Looks at.** The rail's total load current, the regulator's rated output current.

**What it catches.** A linear regulator whose output rail draws more than its rated output current, when the loads' consumption is known.

**Why it matters.** Beyond its rating the regulator current-limits: the rail sags, parts brown out at the worst moment (radio transmit bursts, LED flashes, motor start). Even below the limit, current sets dissipation (`RATE-21`). Consumption grows during a design as features are added to an "auxiliary" rail.

**Example.** A TLV702 (300 mA) feeding an ESP32 module: Wi-Fi transmit peaks reach several hundred milliamps, so the rail dips and the module resets during transmission, although the average consumption is well below 300 mA.

**How to check.** Sum the load currents per rail for the chosen power state (`RPT-2`, from part data or the project), including peaks where they are known; compare with the rated output current of the regulator feeding the rail.

**Fix.** A regulator with a higher rating (or a buck converter), splitting the loads over two rails, or bulk capacitance sized for short peaks.

**References.** TLV702 datasheet (300 mA rating); SLVA118 §3 (power dissipation in the linear regulator).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
