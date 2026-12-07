# `DEC-5` Datasheet-specified filter or bypass capacitors missing or off value

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-7 |

<!-- berc:facts-end -->

**Looks at.** Pin roles (PLL, CRFILT, VCAP...), datasheet values.

**What it catches.** A pin the datasheet says must carry a filter or bypass capacitor (an internal regulator output, a PLL filter, a core supply, an analog filter) with no capacitor, or with a value other than the datasheet's.

**Why it matters.** These pins are outputs of on-chip regulators or nodes of on-chip filters; the part was characterised with a specific capacitor and may not regulate, lock its PLL or meet its jitter without it. The failure ranges from "does not start" to "USB fails eye tests". The netlist shows a pin with nothing on it, which an ERC treats as a valid unconnected pin.

**Example.** On B153A the USB2514B hub's CRFILT (C306) and PLLFILT (C310) carry 1 µF in the Main variant and are DNP in Plus, as on the Microchip EVK; 100 nF C304/C308 sit on the supplies. The datasheet DS00001692C (Table 3-2) says each pin "can have up to a 0.1 µF low-ESR capacitor to VSS, or be left unconnected", while the review checklist used for B153A asks 1 µF on both. Three sources, three answers: the check makes the board follow one documented value per variant and names it.

**How to check.** Pin roles and required capacitors come from the library (`NET-7`): for each such pin, the capacitor on its net to ground and its value, compared with the library entry and the variant's DNP flags.

**Fix.** Fit what the datasheet specifies for the exact MPN; where vendor documents disagree, pick one, note it on the schematic and keep it the same in every variant.

**References.** DS00001692C Table 3-2 (CRFILT, PLLFILT); AN4488 §2.2 (VCAP); B153 rev B change list (C306/C310).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
