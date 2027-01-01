# CONN checks

The `CONN` checks of the [check catalogue](../../checks.md). Each check has a page of its own: what it catches, why it matters, an example, how better_erc finds it, the usual fix and where to read more, with the test schematics that show it firing.

References used throughout:

- **SSZB130** · TI, *System-Level ESD Protection Guide*, rev. E (August 2025). §2.1 working voltage, §2.2 polarity (uni- vs bidirectional), §3 devices per interface (§3.3 CAN, §3.13 RS-485). [ti.com/lit/sg/sszb130e](https://www.ti.com/lit/sg/sszb130e/sszb130e.pdf)
- **SLVA680** · TI, *ESD Protection Layout Guide*, rev. A (April 2022). §1 (the ESD path to ground, chassis connection at the connector), §2.2 (EMI from ESD onto adjacent traces), §2.4 (ground schemes). [ti.com/lit/an/slva680a](https://www.ti.com/lit/an/slva680a/slva680a.pdf)
- **DS13560** · ST, *STM32G0B1xB/xC/xE datasheet*, Rev 6 (February 2026), Table 22 (current characteristics: injected current per pin and in total). Fetched through a headless browser. [st.com/resource/en/datasheet/stm32g0b1cb.pdf](https://www.st.com/resource/en/datasheet/stm32g0b1cb.pdf)
- **Cortex-M Debug Connectors** · Arm / Keil, overview of the 10-pin Cortex Debug, 20-pin Cortex Debug+ETM, legacy 20-pin IDC JTAG and 38-pin Mictor pinouts. [documentation-service.arm.com](https://documentation-service.arm.com/static/5fce6c49e167456a35b36af1)
- **J-Link interface** · SEGGER, *J-Link Interface Description* (20-pin JTAG and SWD pinouts, VTref). [segger.com](https://www.segger.com/products/debug-probes/j-link/technology/interface-description/)
- **TE, Specifying Current** · Tyco Electronics (AMP), *Specifying Current for the Real World*: contact current ratings, temperature rise, derating for loading density. [smtnet.com copy](https://smtnet.com/library/files/upload/Specifying-Current-for-The-Real-World.pdf)
- **RPi 4 schematics** · Raspberry Pi, *Raspberry Pi 4 Model B reduced schematics* (2019): the micro HDMI (type D) connectors J1/J13 with their pin names. [datasheets.raspberrypi.com](https://datasheets.raspberrypi.com/rpi4/raspberry-pi-4-reduced-schematics.pdf)
- **Wikipedia, HDMI** · connector types A to E and the type A pinout. [en.wikipedia.org/wiki/HDMI](https://en.wikipedia.org/wiki/HDMI)
- **Wikipedia, FFC** · *Flexible flat cable*, "Specifications": type A (contacts on the same side at both ends) and type D (opposite sides). [en.wikipedia.org/wiki/Flexible_flat_cable](https://en.wikipedia.org/wiki/Flexible_flat_cable)
- **Wikipedia, CAN bus** · "Layers", physical layer: the de facto DE-9 pinout (2 CAN-L, 3 GND, 7 CAN-H, 9 V+) and the 0 V rail along the bus. [en.wikipedia.org/wiki/CAN_bus](https://en.wikipedia.org/wiki/CAN_bus)
- **Ott** · Henry W. Ott, *Electromagnetic Compatibility Engineering* (Wiley, 2009): §2.15 shield terminations, §2.16 ribbon cables, chapter 15 (ESD: §15.5 preventing ESD entry, §15.7 ESD grounding), §16.2 PCB-to-chassis ground connection.
- **Johnson & Graham** · *High-Speed Digital Design: A Handbook of Black Magic* (Prentice Hall, 1993): chapter 9 (connectors: §9.1 mutual inductance and crosstalk, §9.5 ground under a connector, §9.9 power handling), chapter 10 (ribbon cables).
- **ECSS-Q-ST-30-11C** · ECSS, *Derating - EEE components*, ECSS-Q-ST-30-11C Rev.2 (2021), clause 6.11 (connectors). [ecss.nl](https://ecss.nl/wp-content/uploads/2022/07/ECSS-Q-ST-30-11C-Rev.2(23June2021).pdf)
- **IEC 61000-4-2** · *Electromagnetic compatibility (EMC) - Part 4-2: Testing and measurement techniques - Electrostatic discharge immunity test* (by title).
- **IEC 62368-1** · *Audio/video, information and communication technology equipment - Part 1: Safety requirements* (by title; clearance and creepage).
- **IPC-2221** · *Generic Standard on Printed Board Design* (by title; conductor spacing by voltage).

## Checks

<!-- berc:checks (written by `just book`) -->

| Check | Severity | Status |
|---|---|---|
| [`CONN-1` No protection on a line to a connector](conn-1.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`CONN-2` GPIO straight to a connector without series protection](conn-2.md) | suggestion | <span class="berc-dot berc-done">●</span> done |
| [`CONN-3` Unipolar protector on a bipolar signal](conn-3.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`CONN-4` Connector without a ground pin](conn-4.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`CONN-5` High-speed pairs on a connector without a ground each](conn-5.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`CONN-6` Spare connector pins that could carry power](conn-6.md) | suggestion | <span class="berc-dot berc-done">●</span> done |
| [`CONN-7` Connector that shorts power when plugged in reversed](conn-7.md) | suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`CONN-8` MicroHDMI wired with the full-size HDMI pinout](conn-8.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`CONN-9` Bipolar protector on a unipolar signal](conn-9.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`CONN-10` Many pins and few grounds on a connector](conn-10.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`CONN-11` Connector pin current rating below the current on that pin](conn-11.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`CONN-12` Connector voltage rating below the net it carries](conn-12.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`CONN-13` Mating pair pinout not mirrored](conn-13.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`CONN-14` FPC or FFC contact side does not give the pin order](conn-14.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`CONN-15` Debug header pinout differs from its standard](conn-15.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`CONN-16` Connector shell or mounting pins left floating](conn-16.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`CONN-17` Two identical connectors with incompatible pinouts](conn-17.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`CONN-18` Power and ground on adjacent pins](conn-18.md) | suggestion | <span class="berc-dot berc-done">●</span> done |
| [`CONN-19` High voltage and logic on adjacent pins](conn-19.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`CONN-20` Exposed metal without an ESD path](conn-20.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`CONN-21` Mating pair joins two different signals](conn-21.md) | warning | <span class="berc-dot berc-done">●</span> done |

<!-- berc:checks-end -->
