# BKF checks

The `BKF` checks of the [check catalogue](../../checks.md). Each check has a page of its own: what it catches, why it matters, an example, how better_erc finds it, the usual fix and where to read more, with the test schematics that show it firing.

Backfeed is current flowing into a power domain that is meant to be off, through a path that was never drawn as a supply: input clamp diodes, MOSFET body diodes, pull-up resistors, a regulator run backwards. The off domain then sits at some undefined voltage, its parts start half-way and latch up or hold a bus, and the domain that feeds it carries a load it was not designed for. Nearly every check here needs to know which rails can be off while others are on. It looks at the listed [states of the product](../../project-file.md#states-of-the-product): one that no state shows is not found, and [`SEQ-10`](../seq/seq-10.md) names the supplies that no listed state switches off.

References used throughout:

- **SZZA036** · TI, *Understanding and Interpreting Standard-Logic Data Sheets*, SZZA036C (2002, rev. 2016). [ti.com/lit/an/szza036c](https://www.ti.com/lit/an/szza036c/szza036c.pdf)
- **SSZTAP0** · TI, *Logic Gates and Switches with Ioff or Powered-off Protection: Empowering You to Power Down*, technical article SSZTAP0 (2016). [ti.com/lit/pdf/ssztap0](https://www.ti.com/lit/pdf/ssztap0)
- **SLAA689** · TI, *ESD Diode Current Specification*, SLAA689B (2015, rev. 2021). [ti.com/lit/pdf/slaa689](https://www.ti.com/lit/pdf/slaa689)
- **AN10441** · NXP, *Level shifting techniques in I²C-bus design*, Rev. 2 (2020). nxp.com no longer serves it at its old address; fetched from Mouser's copy through a headless browser. [mouser.com/pdfDocs/AN10441.pdf](https://www.mouser.com/pdfDocs/AN10441.pdf)
- **TXS0102** · TI, *TXS0102 2-Bit Bidirectional Voltage-Level Translator for Open-Drain and Push-Pull Applications*, SCES640L (2007, rev. 2026). [ti.com/lit/ds/symlink/txs0102.pdf](https://www.ti.com/lit/ds/symlink/txs0102.pdf)
- **SLUA962** · TI, *Methods to Eliminate Damage Caused by Reverse Current in Synchronous Buck Converters*, SLUA962 (2019). [ti.com/lit/pdf/slua962](https://www.ti.com/lit/pdf/slua962)
- **SSZT658** · TI, *LDO Basics: Preventing Reverse Current*, technical article SSZT658 (2018). [ti.com/lit/pdf/sszt658](https://www.ti.com/lit/pdf/sszt658)
- **TPS7A02** · TI, *TPS7A02 datasheet*, SBVS277C (2022). [ti.com/lit/ds/symlink/tps7a02.pdf](https://www.ti.com/lit/ds/symlink/tps7a02.pdf)
- **SLVAE57** · TI, *Basics of Ideal Diodes*, SLVAE57B (2021). [ti.com/lit/an/slvae57](https://www.ti.com/lit/an/slvae57/slvae57.pdf)
- **AN4899** · ST, *Guidelines for GPIO hardware settings and low-power consumption on STM32 MCUs*, AN4899 Rev 4 (2026; fetched through a headless browser). [st.com/resource/en/application_note/an4899](https://www.st.com/resource/en/application_note/an4899-stm32-microcontroller-gpio-configuration-for-hardware-settings-and-lowpower-consumption-stmicroelectronics.pdf)
- **USB 2.0** · USB-IF, *Universal Serial Bus Specification*, Revision 2.0 (`usb_20.pdf` in the specification zip). [usb.org/document-library/usb-20-specification](https://www.usb.org/document-library/usb-20-specification)

## Checks

<!-- berc:checks (written by `just book`) -->

| Check | Severity | Status |
|---|---|---|
| [`BKF-1` Rail back-powered through an IO pin](bkf-1.md) | error | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`BKF-2` Line between two power domains feeds the one that is off](bkf-2.md) | error | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`BKF-3` Backfeed through a MOSFET body diode in a translator](bkf-3.md) | error | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`BKF-4` Backfeed through the MOSFETs of a DC-DC converter](bkf-4.md) | error | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`BKF-5` Backfeed through an LDO](bkf-5.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`BKF-6` Backfeed through a structure inside an IC](bkf-6.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`BKF-7` Part powered through its IO or I2C lines](bkf-7.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`BKF-8` I2C device on a rail that can be off](bkf-8.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`BKF-9` Connector pin can feed an unpowered board](bkf-9.md) | error | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`BKF-10` Level shifter pull-ups feed an unpowered target](bkf-10.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`BKF-11` USB VBUS joined to a system rail without a switch](bkf-11.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`BKF-12` Pull-up from a switched rail onto a bus that stays on](bkf-12.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |

<!-- berc:checks-end -->
