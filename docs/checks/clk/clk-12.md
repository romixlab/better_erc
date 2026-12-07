# `CLK-12` Active oscillator output into a crystal pin without bypass mode or attenuation

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-7, CFG-2 |

<!-- berc:facts-end -->

**Looks at.** Oscillator parts, the pin's bypass capability.

**What it catches.** A clock oscillator (or another chip's clock output) driving an MCU's crystal input while the crystal network is still there, the firmware does not select bypass mode, or the level is not what the input takes.

**Why it matters.** With an external clock the oscillator amplifier must be off: STM32 calls it HSE bypass (AN5096 §2.1, AN2867 §10), the RP2350 drives XIN directly with the oscillator disabled (RP2350 §8.2.1). Leaving the amplifier on, or leaving load capacitors on the line, distorts the clock; some inputs accept only a limited swing and need a divider or a capacitor.

**Example.** A 25 MHz oscillator into an STM32's OSC_IN with the old 18 pF load capacitors still fitted and the firmware configuring HSE as a crystal: the clock works at room temperature with a distorted edge and jitter.

**How to check.** An oscillator part's output (`NET-7`) on a crystal input pin; check for leftover load capacitors and the project's clock configuration (`CFG-2`).

**Fix.** Bypass mode in firmware, remove the load capacitors, OSC_OUT free or used as allowed, level per the datasheet.

**References.** AN5096 §2.1; AN2867 §10; RP2350 §8.2.1.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
