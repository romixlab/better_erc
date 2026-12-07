# `BKF-7` Power through IO or I2C lines

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | hard, depends on NET-8, NET-10 |

<!-- berc:facts-end -->

**Looks at.** Pin roles (supply vs signal), power states.

**What it catches.** A part that can only get its power through its signal pins: its supply pin unconnected, on a net with no source, or on a rail that is off while its signals are pulled up. 1-Wire parts in parasite-power mode do this on purpose and are excluded.

**Why it matters.** A part powered through its clamps works, mostly: the bench test passes because the pull-ups deliver enough current at 25 °C. It fails when the bus is low for long (the part browns out mid-transfer), when it draws a burst of current, or at temperature.

**Example.** A 24LC32 EEPROM whose VCC pin was left on a net named `VCC` that nothing else drives (`WIRE-2`): it reads back fine on the bench through the 4.7 kΩ SDA/SCL pull-ups and corrupts writes in the field. A DS18B20 with its VDD tied to GND is the intended exception (parasite power).

**How to check.** Parts whose supply pins reach no source in some power state while one of their signal pins is pulled or driven high; exclude parts flagged as parasite-powered.

**Fix.** Connect the supply; or for 1-Wire, decide on parasite power on purpose with a strong pull-up.

**References.** SLAA689 §3.1.2; SZZA036 §4.4.6 "Input Clamp Current, IIK"; catalogue `WIRE-2`.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
