# `PAS-23` Thick-film resistors in a high-voltage measuring divider

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-5, NET-23, NET-24, RPT-6 |

<!-- berc:facts-end -->

**Looks at.** The divider's voltage, its resistors' technology, value and case.

**What it catches.** A divider that measures a high voltage (a DC bus, a mains rectifier, an insulation monitor) built from standard thick-film chip resistors of high value in small cases, where the error from their voltage coefficient is larger than the measurement allows. The voltage rating of each part is `RATE-9`'s.

**Why it matters.** Thick film conducts through a matrix of particles in glass; the more voltage across it, the more paths open, so its resistance falls with voltage (the voltage coefficient is always negative). High resistivity inks, small parts and more than a few volts make it significant: high-voltage thick-film series still specify 10 to 25 ppm/V, and general-purpose parts are not specified at all. At several hundred volts across the top resistor that is a percent-level error that depends on the voltage, so calibration at one point does not remove it. Thin film specifies under 1 ppm/V.

**Example.** A 400 V bus measured through 4 × 1 MΩ 0805 thick film into a 10 kΩ bottom resistor: the reading is low by an amount that grows with the bus voltage.

**How to check.** For dividers found by `RPT-6` whose top end sits on a net above a threshold (default 50 V), compute the voltage per resistor and, with the series' voltage coefficient (or a thick-film default as an estimate), the ratio error; report above the role's budget.

**Fix.** Thin-film high-voltage chips (Vishay TNPV), dedicated high-voltage series with a specified coefficient (Vishay CRHV, Yageo RV), more resistors in series, or a lower voltage per part.

**References.** TT-VCR; V-CRHV; V-TNPV; V-BASICS.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
