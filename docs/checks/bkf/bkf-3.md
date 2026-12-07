# `BKF-3` Backfeed through a MOSFET body diode in a translator

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-planned">○</span> planned | hard, depends on NET-8, NET-4, NET-10 |

<!-- berc:facts-end -->

**Looks at.** Power states, translators and their FET orientation.

**What it catches.** A discrete or integrated pass-FET translator (BSS138 pair, PCA9306 class) whose body diode conducts from the powered side into the off side's rail through that side's pull-ups.

**Why it matters.** The BSS138 shifter isolates a powered-down *low* side well: gate at 0 V, FET off, body diode reverse-biased. It does not isolate a powered-down *high* side: the low side's pull-up drives the source high, the body diode (source to drain in an N-channel FET) conducts into the high-side bus, and the high-side pull-up carries that current into the dead rail.

**Example.** A 3.3 V MCU with a BSS138 shifter to a 5 V sensor bus whose `+5V_SENS` rail is switched off: SDA idles high on the 3.3 V side, so the 5 V bus and, through its 4.7 kΩ pull-ups, the sensor rail are lifted towards 3 V.

**How to check.** For each translator (`NET-4`) and each power state, the side whose rail is off; with an N-channel pass FET, a backfeed exists when the off side is the drain (high) side and the source side has a pull-up to an on rail.

**Fix.** Switch the pull-ups with the rail they belong to, use a translator with Ioff on both ports, or keep the high-side rail on whenever the low side is.

**References.** AN10441 §2.1 "Connecting devices with different logic levels" (the drain-substrate diode), §2.1.1 "Operation of the level shifter"; catalogue `I2C-18`, `I2C-19`.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
