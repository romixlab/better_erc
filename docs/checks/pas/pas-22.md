# `PAS-22` Precision resistor whose drift over temperature and life exceeds its role's budget

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-7, NET-23, NET-24, CFG-2, RPT-26 |

<!-- berc:facts-end -->

**Looks at.** The resistor's role and budget, its TCR and stability, the project's temperature range.

**What it catches.** Resistors in roles where their value sets an accuracy (the RSET of a current-set regulator, a reference or feedback divider, gain resistors, bridge completion, ADC scaling) whose drift over the temperature range and over life is larger than the role allows; two resistors of one ratio with different technologies or TCRs. Tolerance alone is `BOM-16`'s.

**Why it matters.** Thick-film chips are ±100 to ±200 ppm/K and drift up to about 1 % in load life; thin film is ±5 to ±50 ppm/K and a tenth of the drift; foil better again. Over 100 K a 100 ppm/K part moves 1 %: more than a 0.1 % tolerance buys. The LT3045 datasheet: "the SET pin resistor can become the limiting factor in achieving high accuracy. Hence, it should be a precision resistor." In a ratio, matched TCRs cancel; mismatched ones add.

**Example.** An LT3045 with a 0.1 % thick-film RSET: precise at 25 °C, 1 % off at 85 °C.

**How to check.** For roles `SetResistor`, `FeedbackDivider`, `Gain`, `Bridge`, `AdcDivider`, compute the drift (`|TCR| × ΔT + stability`, and for a ratio the TCR difference) with `RPT-26` and compare with the budget (the project's figure, a datasheet constraint, else `passive_share` of the error of the part the network serves, from its spec: for an LT3045's RSET a quarter of the 2 % full-range SET current spread, 0.5 %; the introduction says how), over the board's `ambient` range (25 ± 30 °C with a note when it states none).

**Fix.** Thin-film or foil parts, matched networks for ratios (ratio TCR of a few ppm/K), or the same technology and series for both resistors of a ratio.

**References.** LT3045 p. 15; V-BASICS (TCR and stability by technology); V-CRCW and V-TNPW (load-life drift); V-ACAS (tracking).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
