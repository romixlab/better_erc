# `PAS-18` Silver thick-film resistors in a sulfur environment

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-24, CFG-2, CFG-7 |

<!-- berc:facts-end -->

**Looks at.** The project's environment, the resistors' series (anti-sulfur or not).

**What it catches.** Standard thick-film chip resistors (silver inner electrodes) on a product whose environment contains sulfur compounds: industrial plants, automotive engine bays, near rubber, tyres and gaskets, agriculture, oil and gas, places with diesel exhaust or volcanic air.

**Why it matters.** Sulfur reaches the silver under the protective coat at its edge and turns it into silver sulfide, which does not conduct: the resistor goes open after months or years, first the smallest cases. Anti-sulfur series use a gold or palladium-rich electrode or a barrier and survive.

**Example.** A pump controller with ordinary 0402 thick-film resistors in a wastewater plant: field returns after two years with open pull-ups.

**How to check.** On a board whose `environment` intent contains `sulfur` (not run on a board that states no environment), report thick-film resistors whose series is not anti-sulfur.

**Fix.** Anti-sulfur series (Vishay CRCW-SR, Panasonic ERJ-S and ERJ-U, Yageo AF), thin-film or metal-strip parts (sulfur resistant by construction), or conformal coating as a partial remedy.

**References.** V-CRCWSR; P-ERJS; Y-AF.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
