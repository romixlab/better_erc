# `MUX-8` 5 V net on a pin that is not 5 V tolerant where the part has tolerant (FT) pins

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-5, NET-12 |

<!-- berc:facts-end -->

**Looks at.** Pin structure per pin, real net voltages.

**What it catches.** A net at 5 V (a 5 V UART, a 5 V-pulled open-drain line, a VBUS sense) on a pin that is not 5 V tolerant, while the same part has tolerant pins with the needed function.

**Why it matters.** STM32 pin tolerance varies per pin: the datasheet's pin table marks each with its structure (FT, FT_a, FT_f, FT_c, TT ...), and the absolute maximum follows from it (STM32G0B1 Tables 11, 12, 21). Tolerance holds only in input mode, only with VDD present, and only with no analog function active (AN4899 §5.2.2, §6.3). Moving the signal to a tolerant pin is often free; adding a translator is not.

**Example.** A 5 V-pulled open-drain fault line from a motor driver on PA4 of an STM32G0B1: PA4 is the one TT_a pin of the package, 3.6 V tolerant, while every neighbouring pin is FT (STM32G0B1 Tables 11, 12). Moving the line one pin over removes the problem.

**How to check.** For nets at 5 V (`NET-5`) on controller pins, look up the pin structure (`NET-12`); if it is not tolerant and an FT pin with the same function exists, suggest the move (otherwise `LVL-10` reports it as an error).

**Fix.** Move to an FT pin, keep it in input mode, and never let the 5 V appear while the MCU is unpowered; otherwise a translator or divider.

**References.** STM32G0B1 Tables 11, 12, 21; AN4899 §5.2.2, §6.3.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
