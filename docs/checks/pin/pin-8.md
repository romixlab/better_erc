# `PIN-8` TVS standoff voltage below the input's operating maximum

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-5, CFG-2 |

<!-- berc:facts-end -->

**Looks at.** TVS standoff and breakdown voltage from the MPN, the input's maximum operating voltage.

**What it catches.** A TVS on an input whose reverse standoff voltage VR (and in the worst case even its minimum breakdown voltage VBR) is below the highest voltage the input sees in normal operation.

**Why it matters.** VR is the voltage up to which the datasheet guarantees the diode stays off (below a stated leakage). Above VR its leakage climbs; above VBR it is in avalanche and conducts continuously, at a dissipation it is not rated for: it heats, fails short, and the input is shorted to ground.

**Example.** An SMF12A on a 12 V automotive rail that sits at 14.4 V while the alternator charges: VR 12 V and VBR min 13.3 V are both below 14.4 V, so the TVS conducts whenever the engine runs. Our B200A has the milder case: D1605 on VBUS has the value SMF5V0A (VR 5.0 V, VBR min 6.4 V, 400 µA leakage at VR) while USB Type-C VBUS may reach 5.5 V; above 5 V the leakage is no longer guaranteed. (The symbol says SMF22A, a second finding: `BOM`.)

**How to check.** TVS parts on rails (`NET-5`); VR and VBR(min) from the MPN; the rail's maximum from the project (`CFG-2`) or from its name plus a tolerance per source class (USB 5.5 V, 12 V automotive 14.4-16 V). Error below VBR(min), warning between VBR(min) and VR.

**Fix.** VR at or above the highest normal input, with margin: SMF15A or SMF16A on 12 V automotive, SMF5.0A only where the rail cannot exceed 5 V, a 6 V part on USB VBUS. Then check the clamp (`PIN-9`).

**References.** SMF datasheet, Electrical Characteristics table (VBR, VR, IR, VC); LM74700-Q1 §10.1.1.3 (breakdown above the highest system voltage, clamp below the protected part's rating); Wikipedia, Transient-voltage-suppression diode; Wikipedia, USB hardware "Voltage tolerance and limits".

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
