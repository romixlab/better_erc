# `PAS-31` Inductor core loss at the converter's switching frequency and ripple

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | hard, depends on NET-6, NET-24, CFG-5, RPT-3 |

<!-- berc:facts-end -->

**Looks at.** The converter's switching frequency and ripple (RPT-3), the inductor's core material and loss data.

**What it catches.** A power inductor chosen by inductance, Isat and DCR whose core and AC losses at the actual switching frequency and ripple are large: powder-iron and some composite cores at MHz switching, any core with a large ripple ratio.

**Why it matters.** Datasheet DCR gives the DC loss only; ESR curves are measured at low current and miss core loss. Core loss grows with frequency and with the flux swing (ripple) to a power of 2 or more. Coilcraft's 4 MHz example: an inductor with lower DCR loses over 1400 mW against under 400 mW for a part made for the frequency. Vishay's IHLP guideline keeps core loss under a third of the loss budget for 40 K rise.

**Example.** A 2.2 MHz buck with 40 % ripple on a powder-iron inductor sized for 300 kHz parts: hot, and inefficient at light load.

**How to check.** With `RPT-3`'s ripple and frequency and the inductor's core loss model (vendor Steinmetz coefficients, or the series' frequency range as a coarse rule), estimate core plus AC loss and report when it exceeds the DC loss or the part's frequency range.

**Fix.** An inductor rated for the frequency (low-loss composite or ferrite), more inductance for less ripple, or a lower switching frequency.

**References.** CCeBook; VI34252; CC469; MMcat.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
