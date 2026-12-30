# LOGIC checks

The `LOGIC` checks of the [check catalogue](../../checks.md). Each check has a page of its own: what it catches, why it matters, an example, how better_erc finds it, the usual fix and where to read more, with the test schematics that show it firing.

References used throughout:

- **AN4899** · ST, *Guidelines for GPIO hardware settings and low-power consumption on STM32 MCUs*, Rev 4 (2026). Voltage output and current drive (§5.1.4), pull-up calculation (§5.1.5), open-drain with no load (§6.4). [st.com/an4899](https://www.st.com/resource/en/application_note/an4899-stm32-microcontroller-gpio-hardware-settings-and-lowpower-consumption-stmicroelectronics.pdf)
- **STM32G0B1** · ST datasheet DS13560 Rev 6 (2026): Table 22 *Current characteristics* (15 mA per pin, 80 mA sourced by all IOs together). [st.com/stm32g0b1re.pdf](https://www.st.com/resource/en/datasheet/stm32g0b1re.pdf)
- **AN2606** · ST, *Introduction to system memory boot mode on STM32 MCUs*, Rev 70 (2026): the STM32G0B1 bootloader (§50.1). [st.com/an2606](https://www.st.com/resource/en/application_note/an2606-introduction-to-system-memory-boot-mode-on-stm32-mcus-stmicroelectronics.pdf)
- **USB251xB** · Microchip, *USB251xB/xBi USB 2.0 Hi-Speed Hub Controller*, DS00001692C: configuration options (Table 5-1), SMBus configuration (§5.3), RESET_N (§5.5.1). [ww1.microchip.com/…/00001692C.pdf](https://ww1.microchip.com/downloads/en/DeviceDoc/00001692C.pdf)
- **SCBA004E** · TI, *Implications of Slow or Floating CMOS Inputs* (rev. 2021): slow input edges (§2). [ti.com/lit/an/scba004e](https://www.ti.com/lit/an/scba004e/scba004e.pdf)
- **CDCLVC1102** · TI, *CDCLVC11xx 3.3-V and 2.5-V LVCMOS High-Performance Clock Buffer Family* datasheet SCAS895B (2017): series resistor near the driver (§8.1, §9.2.1). [ti.com/lit/ds/symlink/cdclvc1102.pdf](https://www.ti.com/lit/ds/symlink/cdclvc1102.pdf)
- **Wikipedia, Fan-out** and **Open collector** · readable overviews. [en.wikipedia.org/wiki/Fan-out](https://en.wikipedia.org/wiki/Fan-out), [en.wikipedia.org/wiki/Open_collector](https://en.wikipedia.org/wiki/Open_collector)
- **AoE3** · Horowitz & Hill, *The Art of Electronics*, 3rd ed. (Cambridge, 2015), chapter 10 (digital logic) and chapter 12 (logic interfacing).

## Checks

<!-- berc:checks (written by `just book`) -->

| Check | Severity | Status |
|---|---|---|
| [`LOGIC-1` GPIO connections that contradict each other](logic-1.md) | error | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`LOGIC-2` IO shared by two MCUs or SoCs](logic-2.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`LOGIC-3` High fan-out signal without a buffer](logic-3.md) | suggestion | <span class="berc-dot berc-done">●</span> done |
| [`LOGIC-4` Total IO current of an IC or bank too high](logic-4.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`LOGIC-5` Dependency loop in bring-up, update or recovery](logic-5.md) | error | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`LOGIC-6` Current through one pin above its maximum](logic-6.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`LOGIC-7` Open-drain output alone on a net without a pull-up](logic-7.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`LOGIC-8` Active-low signal wired to an active-high pin or reverse](logic-8.md) | warning | <span class="berc-dot berc-done">●</span> done |

<!-- berc:checks-end -->
