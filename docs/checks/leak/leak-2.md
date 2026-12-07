# `LEAK-2` Pins that cannot be high in some power states

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-planned">○</span> planned | hard, depends on NET-8, NET-7 |

<!-- berc:facts-end -->

**Looks at.** Power states (`NET-8`), the domain of each pin and net.

**What it catches.** IO pins whose net leads into another power domain that can be off while the pin's own domain is on; the pin must be low or high-impedance whenever that other domain is off. The check lists them all, also when the backfeed warning (`BKF-2`) for that net has been waived.

**Why it matters.** Every such pin is a rule for firmware: "drive low before turning off the sensor rail". Break it and the pin powers the dead domain through its input clamps, which is both a leak and a backfeed. The rule lives in nobody's head after the designer moves on, so the list is the deliverable.

**Example.** An MCU with SPI to a flash on a switched `+3V3_MEM` rail: in sleep the rail is off, so SCK, MOSI and CS must all be low (CS is often left high "to deselect", which powers the flash through its CS pin clamp and costs hundreds of microamps).

**How to check.** For each power state (`NET-8`), nets that join an on domain to an off one; list the on-side pins with the level they must have.

**Fix.** A firmware rule per pin, documented in the pin map; or isolate the signals with Ioff buffers (`BKF-1`).

**References.** AN4899 §6.2 "Cross-voltage domains leakage" (Figure 15); SLAA689 §1 "Important Side Effects of the ESD Diodes During Power Cycling"; catalogue `BKF-2`.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
