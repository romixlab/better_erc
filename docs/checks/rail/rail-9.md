# `RAIL-9` LDO headroom below its dropout at load

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-5, NET-7, CFG-2, RPT-5 |

<!-- berc:facts-end -->

**Looks at.** Input range, output voltage, load current, dropout curve.

**What it catches.** An LDO whose minimum input voltage minus its output is less than its dropout at the load current.

**Why it matters.** In dropout the LDO is a resistor: the output follows the input down, ripple passes straight through (PSRR collapses) and the "3.3 V" rail is 3.1 V on a half-empty battery. It works on the bench supply and fails in the field.

**Example.** 3.3 V from a Li-ion cell through a TLV70233: dropout 260 mV typical, 375 mV maximum at 300 mA, so the rail falls out of regulation below about 3.7 V, which is most of the cell's discharge curve. B200A's TLV70233 fed from 3.32 V has no headroom at all and sits at ~3.2 V.

**How to check.** Vin(min) from the source rail or the project (`CFG-2`, `RPT-5`), load current from the project, dropout from the part data at that current and temperature.

**Fix.** A lower output voltage, a part with less dropout, a buck-boost, or a higher input rail.

**References.** SLVA079 §1 (dropout voltage); TLV702 §6.5 (VDO), §7.3.3, §7.4.2; TLV743P §8.1.2; Wikipedia, Low-dropout regulator.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
