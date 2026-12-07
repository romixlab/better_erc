# `PAS-7` Class 2 ceramic in an audio or precision analog signal path

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-7, NET-23, NET-24, CFG-2 |

<!-- berc:facts-end -->

**Looks at.** The signal path (net class, role), the capacitor's dielectric.

**What it catches.** X5R, X7R or higher-K capacitors where a signal voltage swings across them: audio coupling capacitors, gain-setting and feedback capacitors, active filter capacitors in audio or precision measurement paths.

**Why it matters.** The capacitance of a class 2 dielectric depends on the voltage across it, so a signal modulates its own filter or coupling: harmonic distortion that C0G and film capacitors do not add. In a coupling capacitor with a large DC bias and a small signal the effect is smaller; in a feedback or filter capacitor carrying the signal it can dominate the distortion budget.

**Example.** A Sallen-Key filter in an audio ADC front end with X7R capacitors: THD rises by an order of magnitude against the same filter with C0G.

**How to check.** For capacitors in `Coupling`, `FeedbackCap` and `FilterCorner` roles on nets of an `Audio` or `Precision` class, or anywhere on a board whose intent is `audio` or `precision`, report a class 2 or 3 dielectric where a signal voltage is across it.

**Fix.** C0G/NP0 for small values, PPS, PP or PET film for larger ones; for coupling capacitors, enough capacitance that the signal across it is small.

**References.** ADI-BLD (high-K ceramics as distortion producers, "unsuitable for signal path filtering"); ADI-CER; MUR-VOLT.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
