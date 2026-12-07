# `DEC-2` Recommended decoupling values

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-7, RPT-1 |

<!-- berc:facts-end -->

**Looks at.** Decoupling rule per part (library), capacitors per pin.

**What it catches.** Decoupling that differs from what the part's datasheet or hardware guide recommends: fewer or smaller capacitors, a missing bulk capacitor, or a value outside the stated range.

**Why it matters.** Vendors size decoupling for the part's current profile and internal regulators; boards that follow a generic "100 nF per pin" rule miss the bulk capacitor the part needs for load steps, or the specific value an internal regulator was characterised with. The result is marginal behaviour that shows up only at temperature or with a busy firmware.

**Example.** An STM32F4 board with 100 nF on each VDD pin but no 4.7 µF on the rail: AN4488 §8.3 asks for 100 nF per supply pair *and* one tantalum or ceramic of at least 4.7 µF (typically 10 µF).

**How to check.** Needs a per-part rule (pin group → capacitors and values) in the library; sum the capacitors on each pin group's net (`RPT-1`) and compare.

**Fix.** Match the datasheet; where it is silent, 100 nF per pin plus 1-10 µF per rail is the usual default.

**References.** AN4488 §8.3; AN2586 §6.4; MT-101 "Types of decoupling capacitors".

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
