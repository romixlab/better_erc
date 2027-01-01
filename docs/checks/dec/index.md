# DEC checks

The `DEC` checks of the [check catalogue](../../checks.md). Each check has a page of its own: what it catches, why it matters, an example, how better_erc finds it, the usual fix and where to read more, with the test schematics that show it firing.

References used throughout:

- **MT-101** · Analog Devices, *Decoupling Techniques*, tutorial MT-101 (Rev. 0, March 2009). Capacitor parasitics, capacitor types, local decoupling, LC resonance with ferrites (fetched through a headless browser, analog.com refuses plain clients). [analog.com MT-101.pdf](https://www.analog.com/media/en/training-seminars/tutorials/MT-101.pdf)
- **Ferrite Beads Demystified** · J. Eco, A. Limjoco, Analog Devices, *Analog Dialogue* 50-02 (February 2016): bead model, DC bias current, LC resonance and damping (fetched through a headless browser). [analog.com ferrite-beads-demystified.pdf](https://www.analog.com/media/en/analog-dialogue/volume-50/number-1/articles/ferrite-beads-demystified.pdf)
- **AN4488** · ST, *Getting started with STM32F4xxxx MCU hardware development*, Rev 7 (October 2018); §2.2 power supply schemes (VCAP), §8.3 power supply decoupling, §9.3 "MCU does not work properly" (fetched through a headless browser). [st.com AN4488](https://www.st.com/resource/en/application_note/an4488-getting-started-with-stm32f4xxxx-mcu-hardware-development-stmicroelectronics.pdf)
- **AN2586** · ST, *Getting started with STM32F10xxx hardware development*, Rev 8 (December 2022); §6.4 decoupling (fetched through a headless browser). [st.com AN2586](https://www.st.com/resource/en/application_note/an2586-getting-started-with-stm32f10xxx-hardware-development-stmicroelectronics.pdf)
- **DS00001692C** · Microchip, *USB251xB/xBi USB 2.0 Hi-Speed Hub Controller* datasheet, rev C (2015); Table 3-2 pin descriptions (CRFILT, PLLFILT, RBIAS). [ww1.microchip.com 00001692C.pdf](https://ww1.microchip.com/downloads/en/DeviceDoc/00001692C.pdf)
- **Wikipedia** · [Decoupling capacitor](https://en.wikipedia.org/wiki/Decoupling_capacitor), [Ferrite bead](https://en.wikipedia.org/wiki/Ferrite_bead), [Tantalum capacitor](https://en.wikipedia.org/wiki/Tantalum_capacitor) (reverse voltage), [Electrolytic capacitor](https://en.wikipedia.org/wiki/Electrolytic_capacitor).
- **Ott** · H. W. Ott, *Electromagnetic Compatibility Engineering* (Wiley, 2009), chapter 11 (digital circuit power distribution: decoupling, multiple capacitors, anti-resonance).
- **AoE3** · Horowitz & Hill, *The Art of Electronics*, 3rd ed. (Cambridge, 2015), chapter 9 (voltage regulation and power conversion).

## Checks

<!-- berc:checks (written by `just book`) -->

| Check | Severity | Status |
|---|---|---|
| [`DEC-1` No decoupling capacitor on a power net](dec-1.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`DEC-2` Decoupling values differ from the recommended ones](dec-2.md) | suggestion | <span class="berc-dot berc-done">●</span> done |
| [`DEC-3` STM32 VCAP pin without its 2.2 µF ceramic capacitor](dec-3.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`DEC-4` Ferrite bead in series with a supply](dec-4.md) | suggestion | <span class="berc-dot berc-done">●</span> done |
| [`DEC-5` Datasheet filter or bypass capacitor missing or off value](dec-5.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`DEC-6` Bulk capacitance on a rail below what it needs](dec-6.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`DEC-7` Fewer decoupling capacitors than power pins](dec-7.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`DEC-8` Decoupling only on the source side of a filter or resistor](dec-8.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`DEC-9` Ferrite bead in series with a high-current rail](dec-9.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`DEC-10` Bypass capacitor on the IC's power pin but not on the rail](dec-10.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`DEC-11` Parallel ceramic capacitors a decade apart](dec-11.md) | suggestion | <span class="berc-dot berc-done">●</span> done |
| [`DEC-12` Polarized capacitor connected the wrong way round](dec-12.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`DEC-13` Datasheet bias or set resistor missing, off or too loose](dec-13.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`DEC-14` Capacitor bank whose common node has no ground](dec-14.md) | error | <span class="berc-dot berc-done">●</span> done |

<!-- berc:checks-end -->
