# `PAS-30` Ferrite-core inductor whose saturation current is below the converter's current limit

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-6, NET-7, NET-24, CFG-5 |

<!-- berc:facts-end -->

**Looks at.** The converter's switch current limit (part data), the inductor's core material and Isat with its definition.

**What it catches.** A converter's power inductor with a ferrite core whose saturation current is below the converter's peak switch current limit. `RATE-15` covers the peak in normal operation; this check covers overload, short circuit and start-up, where the current goes to the limit.

**Why it matters.** Ferrite saturates hard: past the knee the inductance collapses within a small current step and the current ramps many times faster, overshooting the limit before the controller's blanking time ends. Ferrite's saturation flux also falls with temperature (3C90: about 470 mT at 25 °C, 380 mT at 100 °C), so hot it saturates sooner. Powder and metal-composite cores roll off softly and ride through. Vendors define Isat differently (an inductance drop of 10, 20 or 30 %): one Würth part lists 5.3 A at 10 % and 11.5 A at 30 %; the check normalises before comparing.

**Example.** A 3 A buck with a 4 A switch current limit and a 3.5 A Isat ferrite drum inductor: a short on the output saturates it and the switch fails.

**How to check.** From the regulator's part data (current limit, or the controller's sense resistor and threshold) and the inductor's Isat (with its drop definition and temperature) and core material: report ferrite cores with Isat below the current limit; a soft core gets a note at most.

**Fix.** An inductor with Isat above the current limit at temperature, or a powder or metal-composite part.

**References.** CC469; CC1140; WE-MAPI; VI34244; WE128; FX3C90.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
