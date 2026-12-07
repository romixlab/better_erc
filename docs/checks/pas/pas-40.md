# `PAS-40` One precision circuit mixing precision and general-grade passives

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-7, NET-23, NET-24, CFG-5, RPT-26 |

<!-- berc:facts-end -->

**Looks at.** The circuit around a part with an accuracy spec, each passive's grade (tolerance, TCR, technology, dielectric).

**What it catches.** The passives of one circuit that serves a part needing precision (a reference divider, a regulator's feedback divider or current-set pair, an amplifier's gain or feedback network, a matched pair, an active filter) drawn from different grades: a 0.1 % 25 ppm/K thin-film resistor beside a 1 % 100 ppm/K thick-film one in the same ratio, a C0G and an X7R in one filter, a low-leakage SET capacitor with a general-grade RSET.

**Why it matters.** The circuit is only as accurate as its weakest part: the precision parts were paid for and their accuracy is lost to the one general-grade part, which usually is an oversight (a part kept from an earlier revision, a library default, a value the precision series did not have). In a ratio, mixed technologies also bring mismatched TCRs that no longer cancel (`PAS-22`).

**Example.** An ADC reference divider of a 0.1 % thin-film top resistor and a 1 % thick-film bottom one: the ratio is good to about 1 %, ten times worse than the top part suggests.

**How to check.** For each circuit whose role carries an accuracy (`NET-23` roles around a part whose spec sets a budget, as the introduction says), compare the grades of the passives that enter that accuracy; report the general-grade ones when the circuit's budget needs the better grade (by `RPT-26`: the weak part alone exceeds `passive_share` of the part's error), naming the precision siblings. Where no part in the circuit needs precision, the mix is `PAS-41`'s; where the budget is unknown, the finding is an estimate. Tolerance alone on a single part stays `BOM-16`; one part's drift against its budget `PAS-22`.

**Fix.** Bring the weak part up to the grade of its siblings (same series for both parts of a ratio), or, when the circuit does not need the precision, take all of them down (`PAS-41`).

**References.** LT3045 p. 15 (RSET "should be a precision resistor"); V-BASICS; V-ARRAYAN (ratio accuracy of networks); catalogue `PAS-22`, `BOM-16`, `BOM-19`.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
