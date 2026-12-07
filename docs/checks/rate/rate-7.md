# `RATE-7` LED too bright

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-5, CFG-5 |

<!-- berc:facts-end -->

**Looks at.** LED current from the series resistor and rail, the LED's luminous intensity per current.

**What it catches.** An indicator LED driven at a current that makes it far brighter than an indicator needs, typically because the series resistor was chosen for an old, dim LED type.

**Why it matters.** Modern InGaN and AlGaInP LEDs give at 1-2 mA what old GaP LEDs gave at 20 mA. An indicator at 10-20 mA is glaring in a dark room, wastes current on battery products, lights up a whole enclosure through its light pipe, and heats up small packages. Bright status LEDs are also a common complaint in user reviews of finished products.

**Example.** Two LEDs in the same 1608 package from one vendor: the APT1608SGC (GaP green) gives 12 mcd typical at 20 mA; the APT1608LZGCK (InGaN green) gives 100 mcd typical at 2 mA. Swapping the second in for the first with the same 150 Ω resistor on 5 V (about 15 mA) makes an indicator several hundred millicandela bright.

**How to check.** Compute the LED current from the rail voltage, a forward voltage per colour (or from the part data) and the series resistor; with the luminous intensity per current from the part data, estimate the intensity and report indicators above a set brightness (or simply above a few milliamps for indicator-class parts).

**Fix.** A larger series resistor (1-2 mA for indicators with modern LEDs), or PWM dimming from firmware.

**References.** Kingbright APT1608SGC datasheet ([kingbrightusa.com](https://www.kingbrightusa.com/images/catalog/SPEC/APT1608SGC.pdf)) and APT1608LZGCK datasheet ([kingbrightusa.com](https://www.kingbrightusa.com/images/catalog/SPEC/APT1608LZGCK.pdf)), luminous intensity tables; Wikipedia, Light-emitting diode "Considerations for use" ([en.wikipedia.org/wiki/Light-emitting_diode](https://en.wikipedia.org/wiki/Light-emitting_diode)).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
