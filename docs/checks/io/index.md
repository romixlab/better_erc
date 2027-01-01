# IO checks

The `IO` checks of the [check catalogue](../../checks.md). Each check has a page of its own: what it catches, why it matters, an example, how better_erc finds it, the usual fix and where to read more, with the test schematics that show it firing.

References used throughout:

- **SCBA004E** · TI, *Implications of Slow or Floating CMOS Inputs* (rev. 2021). What a floating input does (§1), pull resistors (§5), bus-hold (§6). [ti.com/lit/an/scba004e](https://www.ti.com/lit/an/scba004e/scba004e.pdf)
- **AN4899** · ST, *Guidelines for GPIO hardware settings and low-power consumption on STM32 MCUs*, Rev 4 (2026). Pull-up calculation (§5.1.5), no floating unused pins (§6.1), open-drain with no load (§6.4), debug pins with pulls by default (§6.6), NRST is no enable (§6.7). [st.com/an4899](https://www.st.com/resource/en/application_note/an4899-stm32-microcontroller-gpio-hardware-settings-and-lowpower-consumption-stmicroelectronics.pdf)
- **AN2606** · ST, *Introduction to system memory boot mode on STM32 MCUs*, Rev 70 (2026). Hardware requirements (§4.3), the STM32G0B1 bootloader and the pins it configures (§50.1, Table 111). [st.com/an2606](https://www.st.com/resource/en/application_note/an2606-introduction-to-system-memory-boot-mode-on-stm32-mcus-stmicroelectronics.pdf)
- **RP2350** · Raspberry Pi, *RP2350 Datasheet*: GPIO reset state (§9.3, pulled low), erratum RP2350-E9 (§D.5.1). [datasheets.raspberrypi.com/rp2350/rp2350-datasheet.pdf](https://datasheets.raspberrypi.com/rp2350/rp2350-datasheet.pdf)
- **SN74LVC595A** · TI datasheet SCASE93A (2025): power-up state of the registers and the OE pull-up (§8.1). [ti.com/lit/ds/symlink/sn74lvc595a.pdf](https://www.ti.com/lit/ds/symlink/sn74lvc595a.pdf)
- **USB251xB** · Microchip, *USB251xB/xBi USB 2.0 Hi-Speed Hub Controller*, DS00001692C: configuration options (Table 5-1), SMBus configuration (§5.3), RESET_N (§5.5.1). [ww1.microchip.com/…/00001692C.pdf](https://ww1.microchip.com/downloads/en/DeviceDoc/00001692C.pdf)
- **LAN8720A** · Microchip, *LAN8720A/LAN8720AI* datasheet, DS00002165B: configuration straps (§3.7). [ww1.microchip.com/…/00002165B.pdf](https://ww1.microchip.com/downloads/en/DeviceDoc/00002165B.pdf)
- **Ganssle** · Jack Ganssle, *A Guide to Debouncing* (two parts). [ganssle.com/debouncing.htm](https://www.ganssle.com/debouncing.htm), [ganssle.com/debouncing-pt2.htm](https://www.ganssle.com/debouncing-pt2.htm)
- **Wikipedia, Pull-up resistor**, **Open collector** and **Switch** (contact bounce) · readable overviews. [en.wikipedia.org/wiki/Pull-up_resistor](https://en.wikipedia.org/wiki/Pull-up_resistor), [en.wikipedia.org/wiki/Open_collector](https://en.wikipedia.org/wiki/Open_collector), [en.wikipedia.org/wiki/Switch](https://en.wikipedia.org/wiki/Switch#Contact_bounce)
- **AoE3** · Horowitz & Hill, *The Art of Electronics*, 3rd ed. (Cambridge, 2015), chapter 12 (logic interfacing).

## Checks

<!-- berc:checks (written by `just book`) -->

| Check | Severity | Status |
|---|---|---|
| [`IO-1` Input pin without a drive source](io-1.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`IO-2` IO drives an input without a pull-up or pull-down](io-2.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`IO-3` Enable driven by a GPIO without a pull](io-3.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`IO-4` Fault under an assumed default state of an IO pin](io-4.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`IO-5` Fault under the known default state of an IO pin](io-5.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`IO-6` High-impedance net that acts as a touch button](io-6.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`IO-7` Button and pull resistor on the same side](io-7.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`IO-8` Pull-up or pull-down missing where one is needed](io-8.md) | suggestion | <span class="berc-dot berc-done">●</span> done |
| [`IO-9` Pull on a control input that the ROM bootloader overrides](io-9.md) | error | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`IO-10` Input driven only from a connector](io-10.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`IO-11` MOSFET gate without a pull](io-11.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`IO-12` Output enable without a pull to its disabled state](io-12.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`IO-13` Peripheral reset asserted whenever its controller resets](io-13.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`IO-14` Configuration, mode or address strap floating](io-14.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`IO-15` Open-drain interrupt or fault output without a pull-up](io-15.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`IO-16` Pull-up and pull-down both on one net](io-16.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`IO-17` Pull resistor too weak for leakage or too strong to drive](io-17.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`IO-18` Button without a debounce capacitor](io-18.md) | suggestion | <span class="berc-dot berc-done">●</span> done |
| [`IO-19` Slow edge into an input with a rise-time limit](io-19.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`IO-20` Bus-hold input against a weak pull](io-20.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`IO-21` Four-pin push button wired across its joined legs](io-21.md) | error | <span class="berc-dot berc-done">●</span> done |

<!-- berc:checks-end -->
