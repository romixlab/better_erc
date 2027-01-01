# DBG checks

The `DBG` checks of the [check catalogue](../../checks.md). Each check has a page of its own: what it catches, why it matters, an example, how better_erc finds it, the usual fix and where to read more, with the test schematics that show it firing.

Most of these are suggestions: a board without them works, but the first bring-up, the first field return and every firmware bug that hangs the part cost more.

References used throughout:

- **SEGGER 20-pin** · SEGGER Knowledge Base, *20-pin J-Link Connector* (pin table: VTref, nTRST, TMS, TCK, nRESET, pin 19 5V-Supply). [kb.segger.com/20-pin_J-Link_Connector](https://kb.segger.com/20-pin_J-Link_Connector)
- **SEGGER 9-pin** · SEGGER Knowledge Base, *9-pin JTAG/SWD connector* (the 10-pin Cortex-M header, 1.27 mm). [kb.segger.com/9-pin_JTAG/SWD_connector](https://kb.segger.com/9-pin_JTAG/SWD_connector)
- **AN4989** · ST, *Introduction to debug toolbox for STM32 MCUs* (fetched 21 Oct 2026 through a headless browser, st.com refuses plain HTTP clients). §4.1 SWD/JTAG pinout, §4.2 Reset and connection mode, §7.2 Printf via UART, §7.3 Printf via SWO/SWV. [st.com AN4989](https://www.st.com/resource/en/application_note/an4989-stm32-microcontroller-debug-toolbox-stmicroelectronics.pdf)
- **AN5096** · ST, *Getting started with STM32G0 MCUs hardware development*, Rev 4 (fetched through a headless browser). §1.2.2 Programmable voltage detector (PVD), §4.3 Pinout and debug port pins. [st.com AN5096](https://www.st.com/resource/en/application_note/an5096-getting-started-with-stm32g0-series-hardware-development-stmicroelectronics.pdf)
- **XJTAG DFT** · XJTAG, *Design for Test (DFT) Guidelines for improving JTAG testability* (TAP pull-ups and pull-downs, termination, connector design). [xjtag.com/about-jtag/design-for-test-guidelines](https://www.xjtag.com/about-jtag/design-for-test-guidelines/)
- **RP2350 HW** · Raspberry Pi, *Hardware design with RP2350*, §5.3 Debug connector. [datasheets.raspberrypi.com/rp2350/hardware-design-with-rp2350.pdf](https://datasheets.raspberrypi.com/rp2350/hardware-design-with-rp2350.pdf)
- **UM10204** · NXP, *I²C-bus specification and user manual*, Rev. 7.0 (October 2021), §3.1.16 Bus clear (fetched through a headless browser). [nxp.com/docs/en/user-guide/UM10204.pdf](https://www.nxp.com/docs/en/user-guide/UM10204.pdf)
- **Wikipedia, JTAG** · a readable overview of the TAP signals and boundary scan. [en.wikipedia.org/wiki/JTAG](https://en.wikipedia.org/wiki/JTAG)
- **IEEE 1149.1** · *IEEE Standard for Test Access Port and Boundary-Scan Architecture* (the JTAG standard), by title.
- **AoE3** · Horowitz & Hill, *The Art of Electronics*, 3rd ed. (Cambridge, 2015), chapter 9 (power regulation), chapter 13 (digital meets analog).

## Checks

<!-- berc:checks (written by `just book`) -->

| Check | Severity | Status |
|---|---|---|
| [`DBG-1` SWD/JTAG not connected](dbg-1.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`DBG-2` No series resistors on a debug header](dbg-2.md) | suggestion | <span class="berc-dot berc-done">●</span> done |
| [`DBG-3` No LED on the board](dbg-3.md) | suggestion | <span class="berc-dot berc-done">●</span> done |
| [`DBG-4` No LED on a power rail](dbg-4.md) | suggestion | <span class="berc-dot berc-done">●</span> done |
| [`DBG-5` No LED on an error flag that reaches no IO](dbg-5.md) | suggestion | <span class="berc-dot berc-done">●</span> done |
| [`DBG-6` Power rail not monitored by an ADC](dbg-6.md) | suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`DBG-7` No unfitted pull-up or pull-down on an EN pin](dbg-7.md) | suggestion | <span class="berc-dot berc-done">●</span> done |
| [`DBG-8` No unfitted pull-up on an open-drain pin](dbg-8.md) | suggestion | <span class="berc-dot berc-done">●</span> done |
| [`DBG-9` No unfitted 0R bypass on a power switch](dbg-9.md) | suggestion | <span class="berc-dot berc-done">●</span> done |
| [`DBG-10` Many loads on one power net without 0R links](dbg-10.md) | suggestion | <span class="berc-dot berc-done">●</span> done |
| [`DBG-11` No 0R in series with UART or SPI lines](dbg-11.md) | suggestion | <span class="berc-dot berc-done">●</span> done |
| [`DBG-12` No 0R series resistor where one would help debugging](dbg-12.md) | suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`DBG-13` No early power-fail signal on a board that writes storage](dbg-13.md) | suggestion | <span class="berc-dot berc-done">●</span> done |
| [`DBG-14` No UART console reachable on a header or test points](dbg-14.md) | suggestion | <span class="berc-dot berc-done">●</span> done |
| [`DBG-15` Board revision and variant not readable by firmware](dbg-15.md) | suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`DBG-16` No LED that firmware drives](dbg-16.md) | suggestion | <span class="berc-dot berc-done">●</span> done |
| [`DBG-17` SWD header without NRST or SWO](dbg-17.md) | suggestion | <span class="berc-dot berc-done">●</span> done |
| [`DBG-18` I2C or SPI bus not reachable for a bus analyser](dbg-18.md) | suggestion | <span class="berc-dot berc-done">●</span> done |
| [`DBG-19` Debug header VTref not straight on the target rail](dbg-19.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`DBG-20` Bus peripherals not reset by an MCU-only reset](dbg-20.md) | suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`DBG-21` JTAG pull missing on TCK, TMS, TDI or nTRST](dbg-21.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`DBG-22` SWDIO without a pull-up or SWCLK without a pull-down](dbg-22.md) | suggestion | <span class="berc-dot berc-done">●</span> done |
| [`DBG-23` Spare GPIOs not brought to pads or a header](dbg-23.md) | suggestion | <span class="berc-dot berc-done">●</span> done |
| [`DBG-24` No storage for reset cause and crash logs](dbg-24.md) | suggestion | <span class="berc-dot berc-done">●</span> done |
| [`DBG-25` Debug or serial line driven by two hosts](dbg-25.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`DBG-28` Capacitor on a programming or debug line](dbg-28.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`DBG-26` JTAG chain broken or across unlike IO voltages](dbg-26.md) | error | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`DBG-27` JTAG enable pin at the wrong level](dbg-27.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |

<!-- berc:checks-end -->
