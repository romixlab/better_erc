# `BOM-5` TODO or "calculate later" value left

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-done">●</span> done | easy, depends on IMP-6 |

**Data it needs:** graph, values.

<!-- berc:facts-end -->

**Looks at.** The value field.

**What it catches.** Placeholder values in the schematic: `?`, `??k`, `TBD`, `TODO`, `calc`.

**Why it matters.** A placeholder is a decision not taken. It survives into the BOM, the assembler asks (a week lost) or guesses (a board lost). The second form of the same mistake, the placeholder part being fitted, is `BOM-6`.

**Example.** A feedback resistor marked `?k` "until the output voltage is decided": the BOM goes out with `?k`, the assembler fits the nearest reel.

**How to check.** Values that start or end with `?`, or contain `TBD`, `TODO` or `calc` as a word, on any part, fitted or not (`erc_checks/src/bom/bom_5.rs`); a fitted one is reported once, as `BOM-6`. The parts with one text and one use are one finding. A part that is fitted in no variant is a suggestion: nothing is bought for it. A fitted part with an order code is a warning; a placeholder as the order code (`TBD`) does not count.

**Fix.** Decide the value; if it really stays open, mark the part DNP and say so on the sheet.

**References.** Test schematic `bom-10_values` (R3, R9, R10) and `bom-6_open_values`.

<!-- berc:generated (written by `just book`) -->

BOM-5 also fires on the test schematics of other checks: `bom-10_values`, `bom-6_open_values`.

<!-- berc:generated-end -->
