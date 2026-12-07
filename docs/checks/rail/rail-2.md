# `RAIL-2` Regulator output from its divider vs the net it feeds

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-5, NET-7, RPT-6 |

<!-- berc:facts-end -->

**Looks at.** Regulator reference voltage (part data), feedback divider, net voltage.

**What it catches.** An adjustable DC-DC or LDO whose output, computed from its reference voltage and the feedback divider (Vout = VFB · (1 + Rtop / Rbottom)), differs from the voltage in the output net's name or the one the project specifies.

**Why it matters.** A divider swapped top for bottom, a value from another design or a 1 % slip in a BOM line puts the wrong voltage on every part of the rail at the first power-up. Nothing in an ordinary ERC looks at values.

**Example.** On B153A the AP64060 (VFB 0.8 V) has 69K8 over 22K1: 0.8 × (1 + 69.8 / 22.1) = 3.33 V on `+3V3_DCDC`, right, and the datasheet's Table 1 gives the same pair for 3.3 V. On B200A the RT5760 (VFB 0.6 V) with 45K3 over 10K gives 3.32 V. Either pair with the resistors swapped gives 1.05 V (AP64060) or 0.73 V (RT5760).

**How to check.** Find the regulator's FB pin, follow it to the two resistors to the output and to ground, compute Vout with VFB from the part data, compare with the net name (`NET-5`) or the project's net voltage (`CFG-2`) with the tolerance of the reference and the resistors.

**Fix.** Recompute the divider from the datasheet equation; keep the bottom resistor at the datasheet's recommended value and solve for the top one.

**References.** SLVA477 §5 (output voltage setting); AP64060 "Setting the Output Voltage" (Eq. 4, Table 1); RT5760 pin description (FB, 0.6 V).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
