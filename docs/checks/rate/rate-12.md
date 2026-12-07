# `RATE-12` Regulator input above its maximum Vin

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-5, CFG-2, CFG-5 |

<!-- berc:facts-end -->

**Looks at.** The input rail's maximum voltage, the regulator's maximum input voltage.

**What it catches.** A regulator whose input rail can exceed its maximum input voltage: an LDO rated for 6 V on a 12 V or 24 V rail, a buck rated for 17 V on a rail that can reach 20 V.

**Why it matters.** Regulators are fed from the board's highest rails, where the voltage is least controlled: a wall adapter, a battery charger, a USB-C VBUS after PD negotiation, an automotive supply with load dumps. Over the absolute maximum the regulator fails, usually short, and passes the input voltage to every part on its output.

**Example.** A TLV702 (absolute maximum 6 V on IN) fed from a USB-C VBUS: correct for a 5 V-only sink, destroyed the first time the port negotiates 9 V or more. On a board like B153, where VBUS can be 20 V, such an LDO must sit behind a regulator or a switch that limits its input.

**How to check.** Take the maximum voltage of the regulator's input rail (project range, PD capability, battery maximum) and compare with the regulator's maximum Vin from the part data; report anything above the recommended maximum, as an error above the absolute maximum.

**Fix.** A regulator rated for the full input range, a pre-regulator, or limiting what the port can negotiate.

**References.** TLV702 datasheet §6.1 "Absolute Maximum Ratings" (IN −0.3 to 6 V); Wikipedia, USB hardware "USB Power Delivery".

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
