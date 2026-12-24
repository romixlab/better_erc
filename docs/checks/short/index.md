# SHORT checks

The `SHORT` checks of the [check catalogue](../../checks.md). Each check has a page of its own: what it catches, why it matters, an example, how better_erc finds it, the usual fix and where to read more, with the test schematics that show it firing.

References used throughout:

- **KiCad** · KiCad, *Schematic Editor* manual, 10.0, "List of ERC checks" (`#list-of-erc-checks`) and "ERC violation severity and pin conflicts map". [docs.kicad.org/10.0/en/eeschema/eeschema.html](https://docs.kicad.org/10.0/en/eeschema/eeschema.html)
- **Altium ERC** · Altium, *Validating Your Design Project* (Altium Designer documentation). [altium.com/documentation/altium-designer/schematic/design-validation](https://www.altium.com/documentation/altium-designer/schematic/design-validation)
- **SDYA009** · TI, *Designing With Logic*, SDYA009C (1997). [ti.com/lit/pdf/sdya009](https://www.ti.com/lit/pdf/sdya009)
- **SCBA004** · TI, *Implications of Slow or Floating CMOS Inputs*, SCBA004E (1994, rev. 2021). [ti.com/lit/pdf/scba004](https://www.ti.com/lit/pdf/scba004)
- **Toshiba unused inputs** · Toshiba, *Handling of Unused Input Pins* (CMOS logic usage considerations, e-learning; fetched through a headless browser). [toshiba.semicon-storage.com](https://toshiba.semicon-storage.com/us/semiconductor/knowledge/e-learning/cmos-logic-usage-considerations/usage-1.html)
- **SSZB130** · TI, *System-Level ESD Protection Guide*, SSZB130E (2025). [ti.com/lit/pdf/sszb130](https://www.ti.com/lit/pdf/sszb130)
- **ROHM TVS** · ROHM, *Selection Method and Usage of TVS Diodes*, 66AN046E Rev. 001 (2023). [fscdn.rohm.com](https://fscdn.rohm.com/en/products/databook/applinote/discrete/diodes/selection_method_and_usage_of_tvs_diodes_an-e.pdf)
- **SLVA139** · TI, *Reverse Current/Battery Protection Circuits*, SLVA139 (2003). [ti.com/lit/an/slva139](https://www.ti.com/lit/an/slva139/slva139.pdf)
- **Wikipedia** · *Bus contention*, *Open collector*, *Transient-voltage-suppression diode*: readable overviews. [en.wikipedia.org/wiki/Bus_contention](https://en.wikipedia.org/wiki/Bus_contention)

## Checks

<!-- berc:checks (written by `just book`) -->

| Check | Severity | Status |
|---|---|---|
| [`SHORT-1` Net shorts out a part](short-1.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`SHORT-2` Accidental net name collision](short-2.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`SHORT-3` Mounted part shorts out another mounted part](short-3.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`SHORT-4` Power to ground through low-value resistors](short-4.md) | error | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`SHORT-5` Supply pin shorted to ground, or ground pin to a rail](short-5.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`SHORT-6` Input shorted to ground or power without a resistor](short-6.md) | error | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`SHORT-7` IO pins shorted together](short-7.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`SHORT-8` Direct connection to a battery or other high-energy net](short-8.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`SHORT-9` Power to ground through a forward-biased diode](short-9.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`SHORT-10` Power to ground through a TVS or zener](short-10.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`SHORT-11` Two push-pull outputs on one net](short-11.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`SHORT-12` Differential pair with P tied to N](short-12.md) | error | <span class="berc-dot berc-done">●</span> done |

<!-- berc:checks-end -->
