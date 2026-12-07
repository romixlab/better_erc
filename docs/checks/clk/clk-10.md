# `CLK-10` Crystal frequency outside the range the part's oscillator supports

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-7 |

<!-- berc:facts-end -->

**Looks at.** Oscillator range per part, crystal frequency.

**What it catches.** A crystal or oscillator frequency outside the oscillator input's specified range, or outside the range the firmware's PLL or boot ROM can use.

**Why it matters.** Oscillator amplifiers are designed for a range: the STM32G0B1 HSE takes 4-48 MHz (STM32G0B1 Table 42); the RP2350 XOSC 1-50 MHz but its PLL needs at least 5 MHz (RP2350 §8.2.1); some boot ROMs assume one frequency (the ESP32 firmware supports only a 40 MHz crystal, ESP32 checklist). Outside, the oscillator does not start, or the ROM's UART and USB run at the wrong rate.

**Example.** A 3.6864 MHz UART-friendly crystal on an STM32G0's HSE: below the 4 MHz minimum, it may or may not start.

**How to check.** The crystal frequency from its value or MPN against the range in the controller's part data (`NET-7`) and any ROM restriction.

**Fix.** A crystal inside the range; for odd frequencies, derive them with the PLL.

**References.** STM32G0B1 Table 42; RP2350 §8.2.1; ESP32 checklist (Clock Source); AN2867 §3.4 (note on the range).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
