# `RATE-28` Inductor RMS current above its thermal rating, or temperature rise beyond its maximum

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | mid, depends on CFG-2, CFG-5, CFG-7, RPT-3 |

<!-- berc:facts-end -->

**Looks at.** The RMS current through the inductor, its Irms rating with the temperature rise it is defined at, the board's ambient.

**What it catches.** A power inductor, choke or bead whose RMS current is above its thermal current rating, or whose ambient plus temperature rise exceeds its maximum part temperature. Saturation is `RATE-15`'s.

**Why it matters.** Irms is not a limit but the current that heats the part by a stated rise (Coilcraft XAL: 20 K and 40 K from 25 °C; Würth: 40 K per IEC 62024-2; Vishay IHLP: about 40 K). The maximum part temperature includes that rise (XAL: 165 °C part temperature; IHLP: 125 °C). At 85 °C ambient a 40 K-rise rating already reaches 125 °C. Bead current ratings are thermal ratings too (Murata: at most 40 K rise).

**Example.** A 4 A Irms (40 K rise) inductor at 4 A in a 100 °C enclosure: 140 °C, above its 125 °C maximum.

**How to check.** With `RPT-3`'s RMS current, scale the rise as `(I / Irms)²` times the rated rise (plus core loss from `PAS-31` when known), add the board's `ambient` intent (not run without it), and compare with the part's maximum temperature; report RMS above Irms in any case.

**Fix.** A part with a higher Irms or maximum temperature, a larger case, or less current.

**References.** Keys of the [PAS page](../pas/pas-1.md) reference list: CCXAL (Coilcraft XAL4000 datasheet, doc. 806, [coilcraft.com](https://www.coilcraft.com/getmedia/6adcb47d-8b55-416c-976e-1e22e0d2848c/xal4000.pdf)); WE-MAPI; VI34244; MUbead.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
