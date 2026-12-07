# `RATE-29` Zero-ohm jumper or bridge carrying more than its current rating

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-5, CFG-2, CFG-7, RPT-2 |

<!-- berc:facts-end -->

**Looks at.** The current through the jumper (power path, project currents), its rated current by case.

**What it catches.** A 0 Ω resistor used as a jumper, option link or net bridge in a power path whose current exceeds the jumper's rating for its case size.

**Why it matters.** Zero-ohm chips are not zero: they are specified below 20 to 100 mΩ, and rated by current per case size, for example 1 A for 0402 and 0603 and 2 A from 0805 up (Panasonic, Yageo), or 1.5 A for 0402 to 7 A for 2512 (Vishay CRCW). Above it they heat, drop voltage and eventually open, usually on the rail that matters most.

**Example.** A 0402 0 Ω as the option link between a 5 V input and a 2 A USB host port.

**How to check.** For resistors with value 0 (and net ties made of parts) on power paths found by the feed analysis, compare the path's current (project or `RPT-2`) with the series' jumper rating for the case.

**Fix.** A larger case, two in parallel, a wide-terminal jumper, or a copper bridge or solder jumper.

**References.** Keys of the [PAS page](../pas/pas-1.md) reference list: V-CRCW; P-ERJS; Y-AF; R-LTR.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
