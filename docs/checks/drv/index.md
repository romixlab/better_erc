# DRV checks

The `DRV` checks of the [check catalogue](../../checks.md). Each check has a page of its own: what it catches, why it matters, an example, how better_erc finds it, the usual fix and where to read more, with the test schematics that show it firing.

Most checks here need two facts the netlist does not carry: the transistor's type and ratings (N or P channel, VGS(th), VGS(max), RDS(on) and the gate voltage it is specified at), and the voltage that drives it. The first comes from the MPN or the library, the second from the power structure and the pin model.

References used throughout:

- **SLUA618** · TI (L. Balogh), *Fundamentals of MOSFET and IGBT Gate Driver Circuits*, SLUA618A (2017, rev. 2018). [ti.com/lit/an/slua618a](https://www.ti.com/lit/an/slua618a/slua618a.pdf)
- **SLUA887** · TI, *Bootstrap Circuitry Selection for Half-Bridge Configurations*, SLUA887A (2018, rev. 2023). [ti.com/lit/an/slua887](https://www.ti.com/lit/an/slua887/slua887.pdf)
- **AN11158** · Nexperia, *Understanding power MOSFET data sheet parameters*, Rev. 7.0 (2025; fetched through a headless browser). [assets.nexperia.com/documents/application-note/AN11158.pdf](https://assets.nexperia.com/documents/application-note/AN11158.pdf)
- **AN11160** · Nexperia, *Designing RC snubbers*, Rev. 3.1 (2024; fetched through a headless browser). [assets.nexperia.com/documents/application-note/AN11160.pdf](https://assets.nexperia.com/documents/application-note/AN11160.pdf)
- **Toshiba gate drive** · Toshiba, *MOSFET Gate Drive Circuit*, application note (2018; fetched through a headless browser). [toshiba.semicon-storage.com](https://toshiba.semicon-storage.com/info/docget.jsp?did=59460)
- **AN2007-04** · Infineon, *How to calculate and minimize the dead time requirement for IGBTs properly*, AN2007-04 V1.0 (2007; Mouser's copy of the English edition). [mouser.com/pdfDocs](https://www.mouser.com/pdfDocs/Infineon-Deadtime_calculation_for_IGBT_modules-ApplicationNotes-v01_00-EN.pdf)
- **SLVAE57** · TI, *Basics of Ideal Diodes*, SLVAE57B (2021). [ti.com/lit/an/slvae57](https://www.ti.com/lit/an/slvae57/slvae57.pdf)
- **SLVA716** · TI, *Integrated Load Switches Versus Discrete MOSFETs*, SLVA716A (2015, rev. 2019). [ti.com/lit/an/slva716](https://www.ti.com/lit/an/slva716/slva716.pdf)
- **SLVA139** · TI, *Reverse Current/Battery Protection Circuits*, SLVA139 (2003). [ti.com/lit/an/slva139](https://www.ti.com/lit/an/slva139/slva139.pdf)
- **AN10909** · Nexperia, *Low VCEsat transistors in medium power load switch applications*, Rev. 2 (2013; fetched through a headless browser). [assets.nexperia.com/documents/application-note/AN10909.pdf](https://assets.nexperia.com/documents/application-note/AN10909.pdf)
- **SN6501** · TI, *SN6501 Transformer Driver for Isolated Power Supplies*, SLLSEA0I (2012, rev. 2021). [ti.com/lit/ds/symlink/sn6501.pdf](https://www.ti.com/lit/ds/symlink/sn6501.pdf)
- **TE coil suppression** · TE Connectivity, *Relay Coil Suppression with DC Relays* (application note, web page; fetched through a headless browser). [te.com](https://www.te.com/en/products/relays-and-contactors/electromechanical-relays/intersection/relay-coil-suppression-dc-relays.html)
- **KiCad Schematic Review** · *KiCad schematic review skill*, checklists for motor control and half-bridge gate drive. [github.com/settchan2003-design](https://github.com/settchan2003-design/kicad-schematic-review-skill/tree/main/references/checklists)
- **EasyEDA schematic checklist** · *EasyEDA schematic review skill*, review checklist. [github.com/easyeda](https://github.com/easyeda/easyeda-schematic-review-skill/blob/main/references/review-checklist.md)
- **ECSS-Q-ST-30-11C** · ECSS, *Derating - EEE components*, ECSS-Q-ST-30-11C Rev.2 (2021), clause 6.25 (relays and switches) and table 6-24. [ecss.nl](https://ecss.nl/wp-content/uploads/2022/07/ECSS-Q-ST-30-11C-Rev.2(23June2021).pdf)
- **Wikipedia** · *Flyback diode*, *Snubber*, *H-bridge*, *Flyback converter*, *LED circuit*: readable overviews. [en.wikipedia.org/wiki/Flyback_diode](https://en.wikipedia.org/wiki/Flyback_diode)
- **AoE3** · Horowitz & Hill, *The Art of Electronics*, 3rd ed. (Cambridge, 2015), chapter 2 (bipolar transistors), chapter 3 (field-effect transistors).

## Checks

<!-- berc:checks (written by `just book`) -->

| Check | Severity | Status |
|---|---|---|
| [`DRV-1` MOSFET gate threshold too high for its drive level](drv-1.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`DRV-2` High-side MOSFET driven incorrectly](drv-2.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`DRV-3` PWM from an MCU or SoC pin drives a transistor directly](drv-3.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`DRV-4` Too many gates for one driver's charge pump](drv-4.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`DRV-5` MOSFET inverter without a gate resistor](drv-5.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`DRV-6` MOSFET pair not back to back](drv-6.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`DRV-7` No snubber on a half-bridge output](drv-7.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`DRV-8` Open-loop flyback without a minimum load](drv-8.md) | error | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`DRV-9` Relay without a flyback diode](drv-9.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`DRV-10` Gate drive beyond Vgs(max)](drv-10.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`DRV-11` MOSFET body diode conducts in the off state](drv-11.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`DRV-12` BJT base driven from a logic pin without a base resistor](drv-12.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`DRV-13` Low-side switch under a load with ground-referenced signals](drv-13.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`DRV-14` Inductive load switched without a freewheel path](drv-14.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`DRV-15` Half bridge driven without dead time](drv-15.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`DRV-16` Gate driver bootstrap diode or capacitor missing](drv-16.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`DRV-17` LED without a series resistor or current limit](drv-17.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`DRV-18` LED forward voltage above its rail](drv-18.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`DRV-19` No gate resistor between a gate driver and a MOSFET](drv-19.md) | suggestion | <span class="berc-dot berc-done">●</span> done |
| [`DRV-20` Rds(on) only specified above the available gate voltage](drv-20.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`DRV-21` MOSFET gate held near its threshold](drv-21.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`DRV-22` Parallel LEDs share one resistor](drv-22.md) | suggestion | <span class="berc-dot berc-done">●</span> done |
| [`DRV-23` Parallel MOSFETs without a gate resistor each](drv-23.md) | suggestion | <span class="berc-dot berc-done">●</span> done |
| [`DRV-24` Motor energy with no way out of the supply](drv-24.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`DRV-25` Relay contact loaded beyond its rating](drv-25.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`DRV-26` Changeover contact between a supply and ground](drv-26.md) | warning | <span class="berc-dot berc-done">●</span> done |

<!-- berc:checks-end -->
