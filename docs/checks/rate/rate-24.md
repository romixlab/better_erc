# `RATE-24` LED reverse voltage exceeded

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-5, CFG-5 |

<!-- berc:facts-end -->

**Looks at.** The voltage across the LED in reverse, its reverse voltage rating.

**What it catches.** An LED that can see more reverse voltage than its rating: across an AC signal, on a supply that can be reversed, or in an anti-parallel arrangement where the other branch does not clamp low enough.

**Why it matters.** LEDs have a reverse voltage rating of about 5 V and are not meant to block; above it they leak and degrade, and on a reversed 12 V or 24 V supply they fail. Indicators on connector power pins (a "power OK" LED on an input that can be connected backwards) are the usual case.

**Example.** A power indicator, an APT1608SGC (reverse voltage 5 V maximum) with a 2.2 kΩ resistor, across a 24 V input that is not reverse-protected: wired backwards, the LED sees almost the full 24 V in reverse.

**How to check.** For each LED, find the reverse voltage it can see: the rails at its ends with the supply reversed (for inputs the project marks as reversible) or an AC signal's peak; compare with the reverse voltage rating from the part data (default 5 V).

**Fix.** A diode in series or anti-parallel with the LED, reverse protection on the input, or a bicolour/anti-parallel LED pair for AC indication.

**References.** Kingbright APT1608SGC datasheet, absolute maximum ratings (reverse voltage 5 V) ([kingbrightusa.com](https://www.kingbrightusa.com/images/catalog/SPEC/APT1608SGC.pdf)); Wikipedia, Light-emitting diode "Electrical polarity".

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
