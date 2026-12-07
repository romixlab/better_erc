# `PAS-2` Capacitor leakage on a current-set or reference pin

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-7, NET-23, NET-24, CFG-5, CFG-7, RPT-26 |

<!-- berc:facts-end -->

**Looks at.** The pin's source current and accuracy, its voltage, the project's maximum ambient, the capacitor's technology and leakage specification.

**What it catches.** A capacitor on a pin that sets a voltage through a precision current (the SET pin of the LT3045, LT3042, LT3094 and LT3080, a reference's filter pin, a current-programmed reference node) whose leakage, at the pin's voltage and the hottest ambient, is a noticeable fraction of that current. Electrolytic, polymer and tantalum parts specify leakage in microamps; ceramics and film in nanoamps or less.

**Why it matters.** On these regulators the output is `Vout = ISET × RSET` with ISET 100 µA (LT3045, LT3042, LT3094) or 10 µA (LT3080). Any current that leaks out of the SET node is subtracted: the LT3045 datasheet says "Capacitor leakage of even 100nA is a 0.1% DC error. Therefore, LTC recommends the use of a good quality low leakage ceramic capacitor"; the LT3080's 10 µA makes 10 nA a 0.1 % error. At datasheet maxima a 4.7 µF 6.3 V polymer tantalum may leak 0.1·C·V ≈ 3 µA (3 % low), a wet aluminium part 3 µA or more, an MnO2 tantalum 0.5 µA (0.5 %), while an X7R MLCC's insulation resistance (≥ 500 MΩ·µF) keeps it near 30 nA at 3.3 V. Leakage of electrolytics and tantalums rises several times at 85 °C and above and is highest after storage. The datasheets do not attribute oscillation to this leakage: the loop tolerates the SET capacitor's high ESR and ESL, and the erratic behaviour they describe comes from an unbypassed SET node.

**Example.** An LT3045 at 3.3 V (RSET 33.2 kΩ) with a 4.7 µF polymer tantalum on SET for lower noise in a vibrating enclosure: correct about piezo noise (`PAS-8`), but at the polymer's specified leakage the output can sit tens of millivolts low, more when hot.

**How to check.** From the pin's electrical facts (`function = current_set` or `reference`, `source_current` with its spec at 25 °C and over the range, pin voltage; a datasheet's own `leakage` constraint wins) and the capacitor's leakage model (the series' DCL formula or insulation resistance, scaled to the pin voltage and the board's hottest ambient from its intent, or 25 °C with a note when the board states none: `RPT-26`), report when `Ileak / ISET` exceeds the budget: `passive_share` (25 %) of the part's own SET-current error at the same condition, so 0.25 % (250 nA) at 25 °C and 0.5 % over the range on an LT3045 (the page's introduction says how the budget is derived). A generic profile (`SET`, `ISET` on a regulator) supplies an assumed current and accuracy and makes the finding an estimate.

**Fix.** A low-leakage ceramic (class 1 where the value allows, else X7R) or a film capacitor; where vibration rules out ceramics, film, or a tantalum whose specified leakage fits the budget. Guard ring and clean board as the datasheet describes.

**References.** LT3045 p. 15 to 16 (leakage paths, guard ring, 100 nA = 0.1 %), p. 18 (piezo, tantalum/electrolytic/film allowed), p. 19 (bypass capacitor leakage, low-leakage ceramic); LT3042 and LT3094, the same sections; LT3080, "Ten nanoamperes of leakage into or out of the SET pin ... creates a 0.1% error"; KEM-POLY (DCL ≤ 0.1·C·V); KEM-X7R (insulation resistance).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
