# RAIL checks

The `RAIL` checks of the [check catalogue](../../checks.md). Each check has a page of its own: what it catches, why it matters, an example, how better_erc finds it, the usual fix and where to read more, with the test schematics that show it firing.

References used throughout:

- **SLVA477** · TI, *Basic Calculation of a Buck Converter's Power Stage*, SLVA477C. Duty cycle (§2), inductor (§3), rectifier diode (§4), feedback divider (§5), capacitors (§6, §7). [ti.com/lit/an/slva477](https://www.ti.com/lit/an/slva477/slva477.pdf)
- **SLVA372** · TI, *Basic Calculation of a Boost Converter's Power Stage*, SLVA372D (2022). The same for boost. [ti.com/lit/an/slva372](https://www.ti.com/lit/an/slva372/slva372.pdf)
- **SLVA079** · TI, *Understanding the Terms and Definitions of LDO Voltage Regulators* (1999). Dropout (§1), instability (§10). [ti.com/lit/an/slva079](https://www.ti.com/lit/an/slva079/slva079.pdf)
- **SLVA115** · TI, *ESR, Stability, and the LDO Regulator*, SLVA115A (2020). [ti.com/lit/an/slva115](https://www.ti.com/lit/an/slva115/slva115.pdf)
- **TLV702** · TI, *TLV702 300-mA, Low-IQ, Low-Dropout Regulator*, SLVSAG6D (2019): the LDO family of the TLV70233 and TLV70218. [ti.com/lit/ds/symlink/tlv702.pdf](https://www.ti.com/lit/ds/symlink/tlv702.pdf)
- **TLV743P** · TI, *TLV743P* datasheet, SBVS310C (2019): the family of the 1.1 V LDO TLV74311. [ti.com/lit/ds/symlink/tlv743p.pdf](https://www.ti.com/lit/ds/symlink/tlv743p.pdf)
- **AP64060** · Diodes, *AP64060/AP64062 4.5V to 40V Input, 600mA Synchronous Buck*, DS44123 Rev. 4-2 (May 2025). [diodes.com/datasheet/download/AP64060_AP64062.pdf](https://www.diodes.com/datasheet/download/AP64060_AP64062.pdf)
- **RT5760** · Richtek, *RT5760A/B/C/D 6V 1A ACOT Buck Converter*, DS5760A/B/C/D-04 (November 2020). [richtek.com](https://www.richtek.com/SaveDownload.aspx?specid=RT5760A/RT5760B/RT5760C/RT5760D)
- **AOZ1375DI** · Alpha & Omega, *AOZ1375DI 23 V 18 mΩ Bidirectional Load Switch*, Rev. 2.1 (February 2025). [aosmd.com/res/datasheets/AOZ1375DI-02.pdf](https://www.aosmd.com/res/datasheets/AOZ1375DI-02.pdf)
- **TPS61099** · TI, *TPS61099x Synchronous Boost Converter With Ultra-Low Quiescent Current*, SLVSD88M: a boost with true load disconnect. [ti.com/lit/ds/symlink/tps61099.pdf](https://www.ti.com/lit/ds/symlink/tps61099.pdf)
- **LT3080** · Analog Devices (Linear), *LT3080 Adjustable 1.1A Single Resistor Low Dropout Regulator*, rev. C: output capacitance and DC bias (Figure 2), paralleling devices (Figure 4; fetched 21 Oct 2026 through a headless browser, analog.com refuses plain HTTP clients). [analog.com/…/3080fc.pdf](https://www.analog.com/media/en/technical-documentation/data-sheets/3080fc.pdf)
- **AN2834** · ST, *How to optimize the ADC accuracy in the STM32 MCUs*, Rev 10 (October 2024; fetched through a headless browser). Reference noise and decoupling (§3.2.1-§3.2.3, §4.2.1). [st.com/…/an2834](https://www.st.com/resource/en/application_note/an2834-how-to-get-the-best-adc-accuracy-in-stm32-microcontrollers-stmicroelectronics.pdf)
- **RP2350** · Raspberry Pi, *RP2350 Datasheet* (build 1 Oct 2026), §6.1.5 ADC supply, §12.4.3.7 Supply; and *Hardware design with RP2350* (build 20 Aug 2026), §2.1. [datasheets.raspberrypi.com/rp2350/rp2350-datasheet.pdf](https://datasheets.raspberrypi.com/rp2350/rp2350-datasheet.pdf), [hardware-design-with-rp2350.pdf](https://datasheets.raspberrypi.com/rp2350/hardware-design-with-rp2350.pdf)
- **KiCad ERC** · KiCad 9 Schematic Editor manual, "Power pins and power flags". [docs.kicad.org/9.0/en/eeschema](https://docs.kicad.org/9.0/en/eeschema/eeschema.html#power-pins-and-power-flags)
- **Wikipedia** · [Low-dropout regulator](https://en.wikipedia.org/wiki/Low-dropout_regulator), [Buck converter](https://en.wikipedia.org/wiki/Buck_converter), [Boost converter](https://en.wikipedia.org/wiki/Boost_converter): readable overviews.
- **AoE3** · Horowitz & Hill, *The Art of Electronics*, 3rd ed. (Cambridge, 2015), chapter 9 (voltage regulation and power conversion).

## Checks

<!-- berc:checks (written by `just book`) -->

| Check | Severity | Status |
|---|---|---|
| [`RAIL-1` Power input pin not powered](rail-1.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`RAIL-2` Feedback divider gives another voltage than the net states](rail-2.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`RAIL-3` Net name states a wrong voltage](rail-3.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`RAIL-4` Fixed-output regulator gives another voltage than stated](rail-4.md) | error | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`RAIL-5` Power net with loads but no source](rail-5.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`RAIL-6` Current-limit resistor does not give the stated limit](rail-6.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`RAIL-7` Feedback divider impedance outside the datasheet range](rail-7.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`RAIL-8` LDO output capacitor outside what its stability needs](rail-8.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`RAIL-9` LDO headroom below its dropout at load](rail-9.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`RAIL-10` Bootstrap capacitor of a regulator missing or off value](rail-10.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`RAIL-11` Feedback divider senses the wrong node](rail-11.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`RAIL-12` Conversion ratio out of reach at the switching frequency](rail-12.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`RAIL-13` Boost converter passes its input through when disabled](rail-13.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`RAIL-14` PGOOD output without a pull-up to a rail that is up](rail-14.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`RAIL-15` Enable pin above its maximum or below its high threshold](rail-15.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`RAIL-16` Soft-start, compensation or timing pin without its parts](rail-16.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`RAIL-17` Regulator configuration pin floating](rail-17.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`RAIL-18` Two regulator outputs tied together](rail-18.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`RAIL-19` Analog supply on the digital rail without a filter](rail-19.md) | suggestion | <span class="berc-dot berc-done">●</span> done |
| [`RAIL-20` Reference input without decoupling, or from a noisy rail](rail-20.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`RAIL-21` Regulator output capacitance outside its range when derated](rail-21.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`RAIL-22` Inductor value outside the datasheet range](rail-22.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`RAIL-23` Regulator symbol shared by siblings of different voltage](rail-23.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`RAIL-24` Regulator EN pin floating without an internal pull](rail-24.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`RAIL-25` Input range below the regulator's minimum Vin or UVLO](rail-25.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`RAIL-26` Asynchronous converter without a Schottky rectifier](rail-26.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`RAIL-27` Power selector without a default state](rail-27.md) | warning | <span class="berc-dot berc-done">●</span> done |

<!-- berc:checks-end -->
