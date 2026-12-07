# `SEQ-8` Reset of a multi-rail part released by an RC alone

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-7 |

<!-- berc:facts-end -->

**Looks at.** Reset pin role, the reset net's drivers, rail supervision.

**What it catches.** The power-on reset input of a part with several supplies that is held only by a resistor and a capacitor (or nothing), not by a supervisor or a PGOOD chain that waits until all its rails are valid.

**Why it matters.** An RC times from the rail it is pulled to, not from the last rail to come up; if another rail is slow (a large load, a low input, cold), reset is released before the part is fully powered and it starts in an undefined state. A slow input ramp also makes the RC threshold crossing slow and noisy, giving several resets. Supervisors have a defined threshold and delay.

**Example.** An AM335x PWRONRSTn on a 10k/1 µF RC to `+3V3`, while the core buck starts later from the 5 V input: the datasheet's figures expect PWRONRSTn low until all supplies are valid. With a soft-starting core rail at cold the RC releases first.

**How to check.** The reset pin (role from the library, `NET-7`) of a part with more than one supply rail: the drivers on its net must include a supervisor output, a PG (or a PG-AND), or a PMIC reset; resistors and capacitors only is the finding.

**Fix.** A voltage supervisor on the last rail (or several), or PGs wired-ANDed into reset; the RC can stay as glitch filter.

**References.** AM335x §6.1 (PWRONRSTn in the power-up sequencing figures); Wikipedia, Power-on reset.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
