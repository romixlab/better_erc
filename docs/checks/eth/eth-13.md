# `ETH-13` Magnetics not rated for the design

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | mid, depends on CFG-5 |

<!-- berc:facts-end -->

**Looks at.** Magnetics / magjack ratings (MPN data), PoE presence.

**What it catches.** Magnetics or a magjack with an isolation rating below 1500 Vrms, or not specified for PoE on a board that carries PoE current through the centre taps.

**Why it matters.** The 1500 V isolation is what separates a building's cabling from the board; below it the product fails the hipot test of its safety approval. PoE puts up to several hundred milliamps of DC through each centre tap; magnetics not designed for it saturate when the two halves of a winding carry unequal current, and the data link degrades exactly when the device draws power.

**Example.** A PoE design built on Pulse H1102, the part SNLA079 Table 5 lists for typical applications, where the same table points to H2019 for PoE applications.

**How to check.** Take the isolation voltage and PoE rating of the magnetics or magjack from the part data (`CFG-5`, MPN); require ≥ 1500 Vrms and PoE rating when a PD or PSE controller is on the board.

**Fix.** PoE-rated magnetics (or magjack) with 1500 Vrms isolation, matched to the PHY type (`ETH-1`).

**References.** SNLA079 §10.2, Table 4 (isolation 1500 Vrms HPOT), Table 5 (H1102 typical, H2019 PoE); TPS2378 §7.4.11 (1500 Vac); Wikipedia, Power over Ethernet.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
