# LAY checks

The `LAY` checks of the [check catalogue](../../checks.md). Each check has a page of its own: what it catches, why it matters, an example, how better_erc finds it, the usual fix and where to read more, with the test schematics that show it firing.

References used throughout:

- **KiCad PCB** · KiCad 9 PCB Editor manual: forward annotation, design rules checking, rule areas, zones, board stackup, fabrication outputs. [docs.kicad.org/9.0/en/pcbnew](https://docs.kicad.org/9.0/en/pcbnew/pcbnew.html)
- **KLC** · KiCad Library Conventions, rules F5.1 (silkscreen) and F5.3 (courtyard). Read from the source repository (klc.kicad.org sits behind a bot check). [gitlab.com/kicad/libraries/klc](https://gitlab.com/kicad/libraries/klc)
- **JLCPCB capabilities** · a typical low-cost fab's published limits: edge clearances, V-cut, silkscreen, panel rails and fiducials (fetched 22 Oct 2026). [jlcpcb.com/capabilities/pcb-capabilities](https://jlcpcb.com/capabilities/pcb-capabilities)
- **SLUA271** · TI, *QFN and SON PCB Attachment*, Rev. C (2023): land patterns, stencil design for exposed pads. [ti.com/lit/an/slua271](https://www.ti.com/lit/an/slua271/slua271.pdf)
- **MT-101** · Analog Devices, *Decoupling Techniques*, tutorial MT-101 (fetched through a headless browser, analog.com refuses plain HTTP clients). [analog.com/.../MT-101.pdf](https://www.analog.com/media/en/training-seminars/tutorials/MT-101.pdf)
- **AN2867** · ST, *Guidelines for oscillator design on STM8AF/AL/S and STM32 MCUs/MPUs*, Rev. 24 (February 2026), fetched through a headless browser. [st.com AN2867](https://www.st.com/resource/en/application_note/an2867-guidelines-for-oscillator-design-on-stm8afals-and-stm32-mcusmpus-stmicroelectronics.pdf)
- **ESP32 HW guide** · Espressif, *ESP32 Hardware Design Guidelines*, "PCB Layout Design". [docs.espressif.com/.../pcb-layout-design.html](https://docs.espressif.com/projects/esp-hardware-design-guidelines/en/latest/esp32/pcb-layout-design.html)
- **IPC-2221B** · IPC, *Generic Standard on Printed Board Design*: conductor spacing by voltage, conductor sizing. **IPC-2152** · IPC, *Standard for Determining Current Carrying Capacity in Printed Board Design*. **IPC-D-356A** · IPC, *Bare Substrate Electrical Test Data Format*. **IEC 62368-1** · *Audio/video, information and communication technology equipment, Part 1: Safety requirements* (creepage and clearance for insulation). By title.
- **Ott** · Henry W. Ott, *Electromagnetic Compatibility Engineering* (Wiley, 2009), chapter 11 (digital circuit power distribution) and chapter 16 (PCB layout and stackup).

## Checks

<!-- berc:checks (written by `just book`) -->

| Check | Severity | Status |
|---|---|---|
| [`LAY-1` Schematic and layout do not match](lay-1.md) | error | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`LAY-2` Part or test point outside its area](lay-2.md) | warning | <span class="berc-dot berc-planned">○</span> planned |
| [`LAY-3` Courtyard missing or uneven around its part](lay-3.md) | warning | <span class="berc-dot berc-planned">○</span> planned |
| [`LAY-4` Signal layer without a ground plane beside it](lay-4.md) | suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`LAY-5` Ground pours joined by too few stitching vias](lay-5.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`LAY-6` Polarized part without a pin-1 mark on the silk](lay-6.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`LAY-7` Test point without its net name on the silk](lay-7.md) | suggestion | <span class="berc-dot berc-done">●</span> done |
| [`LAY-8` No fiducials on a machine-assembled board](lay-8.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`LAY-9` No tooling holes or panel rails](lay-9.md) | suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`LAY-10` Large pad with a full paste aperture](lay-10.md) | suggestion | <span class="berc-dot berc-done">●</span> done |
| [`LAY-11` Small parts too close for hand assembly](lay-11.md) | suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`LAY-12` Big through-hole pad in a plane without thermal relief](lay-12.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`LAY-13` Track barely touching a via or pad](lay-13.md) | error | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`LAY-14` Creepage or clearance too small across high voltage](lay-14.md) | error | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`LAY-15` Mounting hole without a ground or isolation decision](lay-15.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`LAY-16` Trace width below the current it carries](lay-16.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`LAY-17` Decoupling capacitor far from its pin](lay-17.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`LAY-18` No keep-out under the antenna or around the crystal](lay-18.md) | suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`LAY-19` Assembly drawing without marking codes](lay-19.md) | suggestion | <span class="berc-dot berc-planned">○</span> planned |
| [`LAY-20` Pin 1 turned differently on connectors of one type](lay-20.md) | suggestion | <span class="berc-dot berc-done">●</span> done |
| [`LAY-21` Silk without revision, date code or serial blank](lay-21.md) | suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`LAY-22` Copper or parts too close to the board edge or V-score](lay-22.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`LAY-23` Silk over pads, text too small, bottom text not mirrored](lay-23.md) | suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`LAY-24` Fab notes without stackup, impedance or IPC-356 netlist](lay-24.md) | suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`LAY-25` Hot part next to a sensitive one](lay-25.md) | suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress |

<!-- berc:checks-end -->
