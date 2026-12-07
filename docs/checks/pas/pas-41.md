# `PAS-41` Precision passives where the circuit does not need them

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-7, NET-23, NET-24, CFG-5, RPT-26 |

<!-- berc:facts-end -->

**Looks at.** The circuit's accuracy budget from its parts, each passive's grade.

**What it catches.** Passives of a precision grade (0.1 % or tighter, low-TCR thin film or foil, matched networks, C0G or film where a class 2 dielectric meets every constraint) in a circuit whose parts do not need it: a pull-up, an LED resistor, a divider into a comparator with a 5 % threshold, a 0.1 % feedback divider on a regulator with a 3 % reference.

**Why it matters.** Precision parts cost several times more, have fewer second sources and fewer values; where the budget derived from the parts is far looser than the passive, the grade is lost cost. Often it is a leftover of a copied precision circuit or a library default.

**Example.** A buck converter with a ±2 % reference and its feedback divider in 0.1 % 10 ppm/K thin film: 1 % thick film keeps the divider's error within a quarter of the reference's.

**How to check.** For each circuit with a derived budget (the introduction: `passive_share` of the error of the parts it serves), compute what a general-grade part would add with `RPT-26`; report a precision part when the general grade would still fit the budget with margin, and no datasheet constraint or project figure asks for the grade. Where some passives of the circuit are precision and others not, report under this check only when the budget is loose; otherwise it is `PAS-40`. A circuit without part data is not reported (an estimate is not enough to call something waste).

**Fix.** Use the general grade, or write down why the precision is needed (a constraint in the part database, or a project figure).

**References.** V-BASICS (grades and their cost); catalogue `PAS-40`, `BOM-19`; `ANA-25`, the chain-wide counterpart, is a separate check.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
