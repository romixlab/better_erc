# `SEQ-2` Feedback or bootstrap loops: EN from the device's own output

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-7, NET-5 |

<!-- berc:facts-end -->

**Looks at.** Regulator pin roles (EN, VOUT), the EN net's divider or source.

**What it catches.** A regulator or switch whose enable (or UVLO, or power-good-gated input) is derived from its own output, directly or through a divider, a transistor or another regulator that itself needs that output.

**Why it matters.** At power-on the output is 0 V, so EN is low, so the output stays at 0 V: the board never starts. Sometimes it does start, from leakage or noise, which makes it worse: a board that boots on the bench and not in the field.

**Example.** A 5 V boost converter whose EN comes from a 100k/100k divider on `+5V0`, drawn that way so "EN follows the battery": the divider sits on the boost's output net instead of the battery net. The converter never switches on.

**How to check.** For each regulator (pin roles from the library, `NET-7`), follow the EN net back through resistors and two-pin parts; if it reaches the regulator's own output rail (or a rail only that output feeds, `NET-5`) before any other source, report it.

**Fix.** Take EN from the input side (a divider on Vin for a UVLO, or tie it to Vin if allowed, `RAIL-15`) or from an upstream PG.

**References.** SLVA470 §1.2 (EN), §2 (EN and PG chains).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
