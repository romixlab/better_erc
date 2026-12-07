# `DEC-3` STM32 VCAP pins need 2.2 µF ceramic caps

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-7 |

<!-- berc:facts-end -->

**Looks at.** Pin names (VCAP), MCU family, capacitor values.

**What it catches.** An STM32 VCAP pin (VCAP, VCAP1, VCAP2) without its ceramic capacitor to ground, with a value other than the family asks for, or wired to VDD.

**Why it matters.** VCAP is the output of the MCU's internal core regulator. The regulator is stable only with the specified low-ESR capacitor; without it the core supply oscillates or collapses, and the MCU does not start, resets at random or cannot be programmed. Treating VCAP as "another VDD" and putting 100 nF on it is the classic mistake.

**Example.** STM32F407 in LQFP100 with VCAP1 and VCAP2 each on 100 nF: the core regulator is unstable. AN4488 asks for 2 × 2.2 µF, ESR below 2 Ω (or one 4.7 µF below 1 Ω where only VCAP1 exists); with BYPASS_REG tied high the VCAP pins instead take the external core supply with 100 nF each.

**How to check.** Pins named VCAP* on a part recognised as an STM32 (MPN prefix); the net must carry exactly the capacitor the family asks for (2.2 µF per pin, 4.7 µF for a single VCAP on F4) to ground and nothing else. The value table per family lives in the library.

**Fix.** The datasheet value, X5R/X7R ceramic, next to the pin.

**References.** AN4488 §2.2 (VCAP with the regulator on), §9.3 (VCAPs in the troubleshooting list).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
