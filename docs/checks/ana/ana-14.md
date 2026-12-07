# `ANA-14` Current sense amplifier common-mode rating below the bus

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-5, NET-7 |

<!-- berc:facts-end -->

**Looks at.** Sense amplifier common-mode rating (part data), bus voltage.

**What it catches.** A current-sense amplifier on a shunt whose bus voltage (including transients and the highest negotiated or charging voltage) exceeds the amplifier's input common-mode range or its absolute maximum.

**Why it matters.** High-side sense amplifiers are sold in voltage classes: 26 V, 36 V, 80 V, 100 V and more. Above the operating range the reading is wrong; above the absolute maximum the inputs are destroyed, and with them often the ADC behind them. A family member at a lower class is a drop-in footprint, so a BOM substitution or a design reused on a higher bus gets there without anyone touching the schematic.

**Example.** An INA181 (common-mode −0.2 V to +26 V) copied from a 12 V design onto a 48 V battery bus. Inside its class it can still be marginal: on a USB PD port the steady 20 V fits, but the datasheet has a section on common-mode transients above 26 V, which a hot-plug of a 20 V source with long cables can produce.

**How to check.** For each current-sense amplifier, the voltage of the shunt's nets (rail voltage from `NET-5` or the project) against the part's common-mode range and absolute maximum from the library.

**Fix.** A part of the right class, or a sense topology that keeps the amplifier at low common mode (low-side shunt, a level-shifting high-voltage sense part); transient protection where the bus rings.

**References.** INA181 §7.3.3 (wide input common-mode range), §8.3.1 (common-mode transients greater than 26 V); MT-068 (high common-mode current sensing).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
