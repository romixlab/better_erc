# HS checks

The `HS` checks of the [check catalogue](../../checks.md). Each check has a page of its own: what it catches, why it matters, an example, how better_erc finds it, the usual fix and where to read more, with the test schematics that show it firing.

References used throughout:

- **SLLA414** · TI, *High-Speed Layout Guidelines for Signal Conditioners and USB Hubs*, SLLA414A (January 2026). §2.1-2.4 tabulate per interface whether AC caps are required and whether polarity inversion is allowed. [ti.com/lit/an/slla414](https://www.ti.com/lit/an/slla414/slla414.pdf)
- **SPRAAR7** · TI, *High-Speed Interface Layout Guidelines*, SPRAAR7J (February 2023). [ti.com/lit/an/spraar7](https://www.ti.com/lit/an/spraar7/spraar7.pdf)
- **SPRACP4** · TI, *Jacinto7 AM6x, TDA4x, and DRA8x High-Speed Interface Design Guidelines*, SPRACP4A (June 2024). USB, DisplayPort, PCIe and MIPI D-PHY schematics and rules in §3.1-3.4. [ti.com/lit/pdf/spracp4](https://www.ti.com/lit/pdf/spracp4)
- **AN4879** · ST, *Introduction to USB hardware and PCB guidelines using STM32 MCUs*, Rev 12 (June 2026). Fetched through a headless browser, st.com refuses plain HTTP clients. [st.com AN4879](https://www.st.com/resource/en/application_note/an4879-usb-hardware-and-pcb-guidelines-using-stm32-mcus-stmicroelectronics.pdf)
- **RP2350 HW** · Raspberry Pi, *Hardware design with RP2350*, release 3 (August 2026). [datasheets.raspberrypi.com](https://datasheets.raspberrypi.com/rp2350/hardware-design-with-rp2350.pdf)
- **CM4** · Raspberry Pi, *Compute Module 4 Datasheet*, release 4 (June 2026); §2.3 is the PCIe interface. [datasheets.raspberrypi.com](https://datasheets.raspberrypi.com/cm4/cm4-datasheet.pdf)
- **USB251xB** · Microchip, *USB251xB/xBi USB 2.0 Hi-Speed Hub Controller*, DS00001692C; §5.1.29 is the Port Swap register. [microchip.com](https://ww1.microchip.com/downloads/en/DeviceDoc/00001692C.pdf)
- **USB 2.0** · USB-IF, *Universal Serial Bus Specification*, Revision 2.0 (2000).
- **Wikipedia** · readable overviews: [USB hardware](https://en.wikipedia.org/wiki/USB_hardware), [PCI Express](https://en.wikipedia.org/wiki/PCI_Express), [HDMI](https://en.wikipedia.org/wiki/HDMI), [DisplayPort](https://en.wikipedia.org/wiki/DisplayPort), [Camera Serial Interface](https://en.wikipedia.org/wiki/Camera_Serial_Interface).
- **Bogatin** · Eric Bogatin, *Signal and Power Integrity - Simplified*, 3rd ed. (Prentice Hall, 2018), chapter "Differential Pairs and Differential Impedance".
- **Johnson & Graham** · Howard Johnson and Martin Graham, *High-Speed Digital Design: A Handbook of Black Magic* (Prentice Hall, 1993), chapter "Clock Distribution".

## Checks

<!-- berc:checks (written by `just book`) -->

| Check | Severity | Status |
|---|---|---|
| [`HS-1` PCIe, USB 3 or DP lane with wrong AC coupling capacitors](hs-1.md) | error | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`HS-2` Lane or bit swap that both ends must support](hs-2.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`HS-3` Clocked bus with only some lines through a buffer](hs-3.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`HS-4` Differential pair asymmetry](hs-4.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`HS-5` USB D+/D- series resistors missing or not wanted](hs-5.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`HS-6` USB D+ pull-up doubled or missing](hs-6.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`HS-7` USB D+ and D- swapped](hs-7.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`HS-8` Protection capacitance too high for the data rate](hs-8.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`HS-9` Common-mode choke on USB 3 or PCIe lanes](hs-9.md) | suggestion | <span class="berc-dot berc-done">●</span> done |
| [`HS-10` Differential pair polarity swapped](hs-10.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`HS-11` PCIe sideband signals missing or unpulled](hs-11.md) | error | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`HS-12` TX and RX not crossed between host and device](hs-12.md) | error | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`HS-13` HDMI +5V, DDC or HPD wired wrong](hs-13.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`HS-14` DisplayPort AUX, HPD or DP_PWR wired wrong](hs-14.md) | error | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`HS-15` Series part on a MIPI DSI or CSI lane](hs-15.md) | error | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`HS-16` Reference clock termination wrong for the receiver](hs-16.md) | error | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`HS-17` ESD array supplied below its lines](hs-17.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |

<!-- berc:checks-end -->
