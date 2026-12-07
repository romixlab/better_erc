# `BOOT-1` Boot or strapping pin with no defined level at reset

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-7, NET-9, NET-12 |

<!-- berc:facts-end -->

**Looks at.** Strap pins of the part, what drives them at reset.

**What it catches.** A pin that a part samples at reset to choose its boot mode or configuration (BOOT0, ESP32 GPIO0/2/5/12/15, RP2350 QSPI_SS, i.MX BOOT_CFG, FPGA mode pins) with no pull and no driver that is already valid at that moment.

**Why it matters.** The value is latched once, during a window of about a millisecond after reset (ESP32: hold time 1 ms after CHIP_PU, Table 3-2); a floating pin is latched at whatever it shows then. The board boots most of the time and occasionally lands in the ROM bootloader or the wrong flash voltage, which is hard to reproduce.

**Example.** An STM32 with BOOT0 left unconnected "because the option bytes ignore it": with factory option bytes the pin is used (STM32F1, F4, and the G0 with `nBOOT_SEL` = 0, AN5096 Table 3), and the board starts the ROM bootloader on every second power-up.

**How to check.** Strap roles per pin (`NET-12` and part data, `NET-7`); the net needs a resistor to a rail or a driver whose reset state is defined at sampling time (an MCU GPIO is not, `NET-9`).

**Fix.** An explicit pull per strap, at the value the design wants (`BOOT-3`).

**References.** ESP32 §3, Table 3-2; AN5096 §3; AN2606 §4.1.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
