# `RATE-10` LED current above its maximum forward current

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-5, CFG-5 |

<!-- berc:facts-end -->

**Looks at.** LED current from rail and series resistor, the LED's maximum forward current.

**What it catches.** An LED whose current, set by its series resistor (or a driver), exceeds its maximum DC forward current.

**Why it matters.** Overdriven LEDs dim quickly and fail. Indicator LEDs in small packages are rated only 20-30 mA, and a resistor sized for 3.3 V moved onto a 5 V or 12 V rail multiplies the current.

**Example.** A green APT1608SGC (DC forward current 25 mA maximum, forward voltage about 2.2 V) on 5 V with a 68 Ω resistor: (5 − 2.2) / 68 ≈ 41 mA, well above the rating.

**How to check.** Compute the current from the rail, a forward voltage (part data or a default by colour, at the low end so the current comes out high) and the series resistance; compare with the maximum forward current from the part data, derated for temperature.

**Fix.** A larger series resistor; a constant-current driver for power LEDs.

**References.** Kingbright APT1608SGC datasheet, absolute maximum ratings ([kingbrightusa.com](https://www.kingbrightusa.com/images/catalog/SPEC/APT1608SGC.pdf)); Wikipedia, Light-emitting diode "Power sources".

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
