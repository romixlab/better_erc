# BOM checks

The `BOM` checks of the [check catalogue](../../checks.md). Each check has a page of its own: what it catches, why it matters, an example, how better_erc finds it, the usual fix and where to read more, with the test schematics that show it firing.

References used throughout:

- **E series** · Wikipedia, *E series of preferred numbers* (E6 to E192, how the steps are built); the standard is IEC 60063, *Preferred number series for resistors and capacitors*, by title. [en.wikipedia.org/wiki/E_series_of_preferred_numbers](https://en.wikipedia.org/wiki/E_series_of_preferred_numbers)
- **Yageo RC_L** · Yageo, *General purpose chip resistors RC_L series*, product specification V.11 (May 2020), "Ordering information - global part number" (an MPN that encodes size, tolerance and value; fetched through a headless browser, Mouser refuses plain HTTP clients). [mouser.com PYu_RC_Group_51_RoHS_L_11](https://www.mouser.com/datasheet/2/447/PYu_RC_Group_51_RoHS_L_11-1984063.pdf)
- **EPCI DC bias** · T. Zednicek, EPCI, *High CV MLCC DC/AC bias ageing capacitance loss explained* (2019). [epci.eu](https://epci.eu/wp-content/uploads/2019/10/HIGH-CV-MLCC-DCAC-BIAS-AGEING-CAPACITANCE-LOSS-EXPLAINED.pdf)
- **KiCad variants** · KiCad, *Schematic Editor* 10.0 documentation, "Design variants" and the Symbol Fields Table. [docs.kicad.org/10.0/en/eeschema/eeschema.html](https://docs.kicad.org/10.0/en/eeschema/eeschema.html)
- **SNVA112A** · TI, *AN-1378 Method for Calculating Output Voltage Tolerances in Adjustable Regulators* (2013). [ti.com/lit/an/snva112a](https://www.ti.com/lit/an/snva112a/snva112a.pdf)
- **SLVAFE6** · TI, *Adjusting the Output Voltage of a Fixed Output Voltage DC-DC Converter* (2022). [ti.com/lit/an/slvafe6](https://www.ti.com/lit/an/slvafe6/slvafe6.pdf)
- **JESD48** · JEDEC, *Product Discontinuance*, by title (how vendors announce end of life).

## Checks

<!-- berc:checks (written by `just book`) -->

| Check | Severity | Status |
|---|---|---|
| [`BOM-1` Resistor or capacitor values a step apart](bom-1.md) | suggestion | <span class="berc-dot berc-done">●</span> done |
| [`BOM-2` Capacitor with an odd voltage, size or dielectric](bom-2.md) | suggestion | <span class="berc-dot berc-done">●</span> done |
| [`BOM-3` Mixed part sizes or mounting types on one board](bom-3.md) | suggestion | <span class="berc-dot berc-done">●</span> done |
| [`BOM-4` Identical resistors that could be a resistor network](bom-4.md) | suggestion | <span class="berc-dot berc-done">●</span> done |
| [`BOM-5` TODO or "calculate later" value left](bom-5.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`BOM-6` "Calculate later" part mounted](bom-6.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`BOM-7` Spare or debug part still fitted for release](bom-7.md) | suggestion | <span class="berc-dot berc-done">●</span> done |
| [`BOM-8` LED polarity swapped](bom-8.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`BOM-9` Part without a value](bom-9.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`BOM-10` Value that does not parse or is not a standard one](bom-10.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`BOM-11` Same value in two packages](bom-11.md) | suggestion | <span class="berc-dot berc-done">●</span> done |
| [`BOM-12` Value field disagrees with the MPN](bom-12.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`BOM-13` DNP flag disagrees with the per-variant fields](bom-13.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`BOM-14` Mounted part without an MPN](bom-14.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`BOM-15` MPN obsolete, not for new designs, or single-source](bom-15.md) | suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`BOM-16` Tolerance missing or loose on a part in a precision role](bom-16.md) | suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`BOM-17` One MPN with two different values (a copy-paste part)](bom-17.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`BOM-18` Part of the reference design left out without a reason](bom-18.md) | suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`BOM-19` Odd one out within a circuit block](bom-19.md) | suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`BOM-20` MPN on the board but not in the parts snapshot](bom-20.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`BOM-21` MPN whose maker is not settled](bom-21.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`BOM-22` Maker field without its MPN field](bom-22.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`BOM-23` Order codes of one part that name different parts](bom-23.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`BOM-24` BOM or placement file does not match the board](bom-24.md) | error | <span class="berc-dot berc-done">●</span> done |

<!-- berc:checks-end -->
