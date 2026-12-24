# `BOM-6` "Calculate later" part mounted

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-done">●</span> done | easy, depends on IMP-6 |

**Data it needs:** graph, values. **Folds in:** [`BOM-5`](bom-5.md).

<!-- berc:facts-end -->

**Looks at.** Value field, DNP flag.

**What it catches.** A part with a placeholder value that is not DNP: it will be placed.

**Why it matters.** A placeholder on a DNP part is harmless (an option for later); on a mounted part the assembler must put something there. This is the version of `BOM-5` that breaks a build.

**Example.** A divider resistor `??` mounted in the base variant: the first article comes back with a 0 Ω, the rail it sets comes up at the regulator's reference voltage.

**How to check.** `BOM-5` findings filtered by the part's DNP flag (and its per-variant flags, `BOM-13`), one per text (`erc_checks/src/bom/bom_6.rs`). A part with an order code is a warning: the board is built with that part, and only the sheet still says that the value is open. A placeholder as the order code (`TBD`) does not count as one.

**Fix.** Decide the value, or make the part DNP.

**References.** FEATURES.md (`BOM-5`, `BOM-6`); KiCad variants (DNP per variant). Test schematics `bom-10_values` and `bom-6_open_values`.

<!-- berc:generated (written by `just book`) -->

BOM-6 also fires on the test schematics of other checks: `bom-10_values`.

<!-- berc:generated-end -->
