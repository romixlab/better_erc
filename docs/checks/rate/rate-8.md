# `RATE-8` Temperature ranges that make no sense

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | mid, depends on CFG-5, CFG-2 |

<!-- berc:facts-end -->

**Looks at.** Operating temperature range per part (MPN data, capacitor dielectric).

**What it catches.** Parts on one board whose temperature ranges do not fit together or do not fit the product's range: some parts chosen for −55 to 125 °C while the ICs stop at 85 °C (paying for a range the board cannot use), or the reverse, a few commercial-range parts (0 to 70 °C, Y5V capacitors) on a board meant for −40 °C.

**Why it matters.** The board's range is the narrowest part's range. A single 0-70 °C part on an industrial board makes the whole product commercial; a Y5V capacitor rated −30 to +85 °C loses most of its capacitance at the ends of that range. The other direction costs money and hides the real limit: when most parts are rated to 125 °C, nobody notices the one 85 °C IC.

**Example.** An outdoor sensor specified for −40 °C with a Y5V (−30/+85 °C) bulk capacitor on the regulator's output: at −40 °C the capacitor is outside its rating and its capacitance has collapsed, and the regulator oscillates in winter. Or X7R capacitors (−55/+125 °C) everywhere, next to an MCU and a PHY rated −40 to 85 °C: the board is an 85 °C board, the X7R choice only buys bias and ageing margin.

**How to check.** Collect the operating range per part (from the MPN; for capacitors from the dielectric code); compute the board's range as the intersection; report parts that narrow it below the product range from the project, and outliers far wider than the rest as an informational note.

**Fix.** Parts rated for the product's range; X7R or better for class 2 ceramics on industrial boards; state the product range in the project so the check has a target.

**References.** Wikipedia, Ceramic capacitor "Class 2 ceramic capacitors" (X7R −55/+125 °C, X5R −55/+85 °C, Y5V −30/+85 °C with +22/−82 % change); SPRA953 §6 (industrial and commercial temperature ranges).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
