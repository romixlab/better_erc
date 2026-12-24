# USB checks

The `USB` checks of the [check catalogue](../../checks.md). Each check has a page of its own: what it catches, why it matters, an example, how better_erc finds it, the usual fix and where to read more, with the test schematics that show it firing.

References used throughout:

- **Type-C** · USB-IF, *USB Type-C® Cable and Connector Specification*, Release 2.5 (March 2026). Section and table numbers below refer to it (the PDF is in the zip on the document library page). [usb.org/document-library/usb-type-cr-cable-and-connector-specification-release-25](https://www.usb.org/document-library/usb-type-cr-cable-and-connector-specification-release-25)
- **USB 2.0** · USB-IF, *Universal Serial Bus Specification*, Revision 2.0, with its ECNs (zip of 3 Jun 2025, file `usb_20.pdf`). [usb.org/document-library/usb-20-specification](https://www.usb.org/document-library/usb-20-specification)
- **Micro-USB** · USB-IF, *Micro-USB Cables and Connectors Specification*, Rev. 1.01 (April 2007), in the same USB 2.0 zip.
- **AN4879** · ST, *Introduction to USB hardware and PCB guidelines using STM32 MCUs*, Rev 12 (June 2026), fetched through a headless browser (st.com refuses plain HTTP clients). [st.com/resource/en/application_note/an4879](https://www.st.com/resource/en/application_note/an4879-usb-hardware-and-pcb-guidelines-using-stm32-mcus-stmicroelectronics.pdf)
- **AN5225** · ST, *Introduction to USB Type-C® Power Delivery for STM32 MCUs and MPUs*, Rev 7 (June 2023). [st.com/resource/en/application_note/an5225](https://www.st.com/resource/en/application_note/an5225-usb-typec-power-delivery-using-stm32-mcus-and-mpus-stmicroelectronics.pdf)
- **RM0444** · ST, *STM32G0x1 reference manual*, Rev 6 (December 2024), in the document library. Dead-battery support §7.3.16, UCPD §38.
- **RM0440** · ST, *STM32G4 Series reference manual*, Rev 9 (March 2025), in the document library. UCPD §46.
- **RM0438** · ST, *STM32L552xx and STM32L562xx reference manual*, Rev 8 (June 2025), in the document library. UCPD §51.
- **RM0456** · ST, *STM32U5 Series reference manual*, Rev 7 (March 2026), in the document library. UCPD §74.
- **RM0481** · ST, *STM32H523/533xx, STM32H543/553xx, STM32H562xx and STM32H563/573xx reference manual*, Rev 6 (November 2026), in the document library. UCPD §62.
- **TPD6S300A** · TI, *TPD6S300A USB Type-C™ Port Protector: Short-to-VBUS Overvoltage and IEC ESD Protection*, SLVSEL8 (June 2018). [ti.com/lit/ds/symlink/tpd6s300a.pdf](https://www.ti.com/lit/ds/symlink/tpd6s300a.pdf)
- **USB251xB** · Microchip, *USB251xB/xBi USB 2.0 Hi-Speed Hub Controller*, DS00001692C (2015). [ww1.microchip.com/downloads/en/DeviceDoc/00001692C.pdf](https://ww1.microchip.com/downloads/en/DeviceDoc/00001692C.pdf)
- **Wikipedia, USB-C** · a readable overview of CC roles, receptacles, Debug Accessory Mode and the pin usage per mode. [en.wikipedia.org/wiki/USB-C](https://en.wikipedia.org/wiki/USB-C)
- **Wikipedia, USB hardware** · connectors, pin assignments and power of the legacy connectors. [en.wikipedia.org/wiki/USB_hardware](https://en.wikipedia.org/wiki/USB_hardware)
- **Ott** · Henry W. Ott, *Electromagnetic Compatibility Engineering* (Wiley, 2009), §2.15 (shield terminations), §3.3 (equipment and system grounding), §16.2 (PCB-to-chassis ground connection).

## Checks

<!-- berc:checks (written by `just book`) -->

| Check | Severity | Status |
|---|---|---|
| [`USB-1` Type-C port without 5.1k CC resistors](usb-1.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`USB-2` No overvoltage protection on Type-C CC or SBU](usb-2.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`USB-3` Exposed Type-C SBU with too strong a pull-down](usb-3.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`USB-4` USB shield not connected, or reaching no ground](usb-4.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`USB-5` USB device with more than 10 µF on VBUS](usb-5.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`USB-6` USB host port with less than 120 µF bulk on VBUS](usb-6.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`USB-7` More than one Rd or Rp on a CC line](usb-7.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`USB-8` CC resistor against the port role](usb-8.md) | error | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`USB-9` CC1 and CC2 tied together on a receptacle](usb-9.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`USB-10` Plug or captive cable with Rd on both CC pins](usb-10.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`USB-11` Type-C USB 2.0 wired to one orientation only](usb-11.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`USB-12` Self-powered USB device without VBUS detection](usb-12.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`USB-13` VBUS straight into a sense pin above its rating](usb-13.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`USB-14` USB hub straps or VBUS detect not per the datasheet](usb-14.md) | error | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`USB-15` Type-C SuperSpeed pairs without an orientation mux](usb-15.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`USB-16` Type-C receptacle with VBUS or GND pins unconnected](usb-16.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`USB-17` Micro-B or Mini-B ID pin wrong for the port's role](usb-17.md) | suggestion | <span class="berc-dot berc-done">●</span> done |
| [`USB-18` CC or SBU protection clamps in range or loads the line](usb-18.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`USB-19` Type-C receptacle without the pins the design needs](usb-19.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`USB-20` STM32 UCPD dead-battery pins wired against the port role](usb-20.md) | error | <span class="berc-dot berc-done">●</span> done |

<!-- berc:checks-end -->
