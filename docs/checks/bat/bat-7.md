# `BAT-7` Fuel gauge sense resistor not in the leg the gauge expects

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-5, NET-7 |

<!-- berc:facts-end -->

**Looks at.** Gauge pin roles (SRP, SRN), which leg each gauge senses, the resistor's position.

**What it catches.** A coulomb-counting fuel gauge whose sense resistor sits in the battery's negative return when the gauge measures in the positive lead, or the other way round, or whose sense inputs are swapped.

**Why it matters.** The gauge's sense inputs have a common-mode range tied to one leg: a high-side gauge expects SRP and SRN near the cell voltage, a low-side gauge near its own ground. On the wrong leg the inputs sit outside the conditions the gauge is specified and calibrated for, the reported current cannot be trusted, and every state-of-charge figure derived from it drifts. Swapped inputs invert charge and discharge.

**Example.** A bq27441-G1 (high side: a 10 mΩ, 1 % resistor between the pack positive and VSYS, SRP on the pack side) laid out from a low-side gauge's reference with the resistor in the ground return: SRP and SRN sit near 0 V instead of at the pack voltage, and the gauge's current and state of charge are not to be trusted.

**How to check.** The part classed as fuel gauge with roles SRP/SRN (`NET-7`) and its sensing side from part data; the resistor between those pins must be in series with the battery's positive or negative lead (`NET-5`), matching it, with SRP on the side the datasheet names.

**Fix.** Move the sense resistor to the leg the gauge expects and Kelvin-connect SRP/SRN as the datasheet shows.

**References.** bq27441-G1 §7 (pin functions: SRN, SRP, high-side current path), §10.2.2.3 (sense resistor selection).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
