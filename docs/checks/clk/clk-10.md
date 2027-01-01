# `CLK-10` Crystal frequency outside the oscillator's range

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-7 |

**Data it needs:** graph, part classes, values, pin roles, part data.

<!-- berc:facts-end -->

**Looks at.** The frequency of a crystal (its value, or the one frequency its description names) and the crystal frequencies that the part on its nets takes, `frequency_in` in the part database.

**What it catches.** A crystal frequency outside the range that the oscillator it is connected to is specified for, and one inside it that a function in use does not work with (a warning).

**Why it matters.** Oscillator amplifiers are designed for a range: the STM32G0B1 HSE takes 4-48 MHz (STM32G0B1 Table 42); the RP2350 XOSC 1-50 MHz but its PLL needs at least 5 MHz (RP2350 §8.2.1); some boot ROMs assume one frequency (the ESP32 firmware supports only a 40 MHz crystal, ESP32 checklist). Outside, the oscillator does not start, or the ROM's UART and USB run at the wrong rate.

**Example.** A 3.6864 MHz UART-friendly crystal on an STM32G0's HSE: below the 4 MHz minimum, it may or may not start.

**How to check.** The crystal frequency against `frequency_in` of each part with an oscillator pin on the crystal's nets. The range is the main oscillator's, so the pins of a separate 32 kHz oscillator (`OSC32_IN`) are left out, and so is a part without the figure.

Some functions take fewer frequencies than the oscillator: USB of a SAM E70 needs 12 or 16 MHz, and the USB bootloader of an RP2040 needs 12 MHz. The part data lists them as [function_clock](../../part-database.md#crystals-that-a-function-needs). Such a function counts only if one of its pins is connected.

**Fix.** A crystal inside the range; for odd frequencies, derive them with the PLL.

**References.** STM32G0B1 Table 42; RP2350 §8.2.1; ESP32 checklist (Clock Source); AN2867 §3.4 (note on the range); SAM E70 DS60001527J §59.2.1; RP2040 table 1 (XIN); ESP32-C3 hardware design guidelines §1.3.5; AM62x SPRAD21J §6.1.3.1.1.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only CLK-10` reports on it.

### `clk-10_crystal_frequency`

<div class="berc-sheet" markdown>
![The test schematic clk-10_crystal_frequency](../../assets/schematics/clk-10_crystal_frequency.svg#only-light){ width="2859" }
![The test schematic clk-10_crystal_frequency](../../assets/schematics/clk-10_crystal_frequency-dark.svg#only-dark){ width="2859" }
</div>

```text
  error      CLK-10 #888    crystal Y1 is 54 MHz, but the oscillator of U1 at U1.3 (XIN) and U1.4 (XOUT) takes at most 15 MHz: it may never start
                            part U1, part Y1
                            related: pin U1.3, pin U1.4
                            Y1 frequency = 54 MHz (sch clk-10_crystal_frequency.kicad_sch)
                            U1 crystal frequency = at most 15 MHz (RP-008371-DS-3 section 2.16.1 p. 211) (partdb builtin:raspberrypi/rp2040.toml RP2040)
                            fix: a crystal inside the range; make an odd frequency with the PLL
                            input in1:2089b580fbe3994f
  error      CLK-10 #61w    crystal Y3 is 32.768 kHz, but the oscillator of U3 at U3.3 (XIN) and U3.4 (XOUT) takes at least 1 MHz: it may never start
                            part U3, part Y3
                            related: pin U3.3, pin U3.4
                            Y3 frequency = 32.768 kHz (sch clk-10_crystal_frequency.kicad_sch)
                            U3 crystal frequency = at least 1 MHz (RP-008371-DS-3 section 2.16.1 p. 211) (partdb builtin:raspberrypi/rp2040.toml RP2040)
                            fix: a crystal inside the range; make an odd frequency with the PLL
                            input in1:f52b8acbfb0f4d41
```

### `clk-10_function_clocks`

```text
  error      CLK-10 #781    crystal Y3 is 24 MHz, but the oscillator of U3 at U3.1 (MCU_OSC0_XI) and U3.2 (MCU_OSC0_XO) takes 25 MHz only: it may never start
                            part U3, part Y3
                            related: pin U3.1, pin U3.2
                            Y3 frequency = 24 MHz (sch clk-10_function_clocks.kicad_sch)
                            U3 crystal frequency = 25 MHz only (SPRAD21J section 6.1.3.1.1 p. 31) (partdb builtin:ti/am62x.toml AM62x, AM62Ax, AM62D-Q1, AM62Px)
                            fix: a crystal inside the range; make an odd frequency with the PLL
                            input in1:866a62e35c791079
  warning    CLK-10 #pd1    crystal Y1 is 20 MHz, but U1 needs 12 MHz or 16 MHz for USB
                            part U1, part Y1
                            related: pin U1.98, pin U1.99
                            Y1 frequency = 20 MHz (sch clk-10_function_clocks.kicad_sch)
                            U1 crystal for USB = 12 MHz or 16 MHz (DS60001527 section 59.2.1 p. 1950) (partdb builtin:microchip/same70.toml SAM E70/S70/V70/V71)
                            fix: a crystal of 12 MHz or 16 MHz
                            input in1:73e4bb3fffbdac11
  warning    CLK-10 #p4d    crystal Y2 is 26 MHz, but U2 needs 40 MHz for Wi-Fi and Bluetooth
                            part U2, part Y2
                            related: pin U2.44, pin U2.45
                            Y2 frequency = 26 MHz (sch clk-10_function_clocks.kicad_sch)
                            U2 crystal for Wi-Fi and Bluetooth = 40 MHz (ESP32 features p. 4) (partdb builtin:espressif/esp32.toml ESP32)
                            fix: a crystal of 40 MHz
                            input in1:efdda66794f6eb90
  warning    CLK-10 #hvp    crystal Y4 is 10 MHz, but U4 needs 12 MHz for the USB bootloader
                            part U4, part Y4
                            related: pin U4.20, pin U4.21
                            Y4 frequency = 10 MHz (sch clk-10_function_clocks.kicad_sch)
                            U4 crystal for the USB bootloader = 12 MHz (RP-008371-DS-3 table 1 p. 13) (partdb builtin:raspberrypi/rp2040.toml RP2040)
                            fix: a crystal of 12 MHz
                            input in1:d47c59ca6ac5d55f
```

<!-- berc:generated-end -->
