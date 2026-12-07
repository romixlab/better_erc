# `PAS-8` Piezoelectric ceramic on a low-noise, high-impedance node in a product that vibrates

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-7, NET-23, NET-24, CFG-2 |

<!-- berc:facts-end -->

**Looks at.** The node's role (noise-critical, high impedance), the capacitor's dielectric, the board's intent `vibration` (not run without it).

**What it catches.** Class 2 or 3 ceramic capacitors on nodes where a few microvolts matter and the impedance is high: the SET pin of the LT3045 family, the NR, BYP and REF pins of low-noise regulators and references, PLL loop filters, the inputs of high-gain sensor front ends, in a product the project marks as subject to vibration or mechanical shock.

**Why it matters.** Ferroelectric ceramics are piezoelectric: vibration and thermal transients make them generate a voltage. The LT3045 datasheet: "given the high SET pin impedance, any piezoelectric response from a ceramic SET pin capacitor generates significant output noise – peak-to-peak excursions of hundreds of µVs", in a regulator specified for 0.8 µVrms. It allows "any non-piezoelectrically responsive (tantalum, electrolytic, or film) capacitor" there, noting electrolytics' higher 1/f noise and that leakage still counts (`PAS-2`).

**Example.** An LT3045 powering a clock synthesiser on a drone, with a 4.7 µF X7R on SET: the phase noise shows the motor vibration.

**How to check.** On a board whose intent includes `vibration`, report class 2 and 3 capacitors in the roles `SetBypass`, `NoiseFilter`, `RefDecoupling` and `LoopFilter`; a datasheet constraint (`required.when.intent = vibration`) states it for a specific part and cites the page.

**Fix.** Film (PPS, PEN), C0G where the value allows, or a tantalum whose leakage fits `PAS-2`; mechanically, smaller cases and soft mounting help.

**References.** LT3045 p. 17 to 18 ("Stability and Output Capacitance", piezoelectric noise generators); LT3042 and LT3094, the same section; KEM-C0G ("No piezoelectric noise").

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
