# `LAY-27` Fast signal changes its reference plane without a return via

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | hard, depends on TOOL-3, NET-37 |

<!-- berc:facts-end -->

**Looks at.** The fast nets of the board (`NET-37`), the way from one pad of each to the others, the planes beside every stretch of it, and the vias, plated holes, capacitors, net ties and 0 Ω resistors around its vias.

**What it catches.** A via that takes a fast signal from one reference plane to another with nothing close by that carries the return current over: a via between two planes of one net, or a capacitor between two planes of different nets, such as ground and a supply.

**Why it matters.** The return current flows in the plane beside the track. Where the signal changes planes, the return current has to change too. Without a via or a capacitor nearby it spreads between the planes, couples into every other via there and radiates at the board's edges.

**Example.** An SPI clock goes from the top layer over ground to the bottom layer over +3V3. The nearest ground via is 12 mm away.

**How to check.** For each fast net compare the planes before and after every via of the way. The nearest plane counts, and the one on the other side of the track when it is at most three times as far away. Where one of them goes on after the via, nothing has changed. Else look around the via: two planes of one net need a via or a plated hole that touches both within `distance`, two planes of different nets need a fitted capacitor, a net tie or a 0 Ω resistor between them there. Two capacitors over a third net, such as both supplies to ground, also do. TI asks for stitching vias between two ground planes within 200 mil (5.08 mm) of the signal's via, middle to middle, the closer the better; that is the default of `distance`. Altium Designer starts from 1.5 mm, which is the stricter setting. Both are one figure for all high-speed signals and do not follow from the edge rate, which the board files do not state. For a capacitor no document gives a distance: TI asks for 1 µF or less as close as possible, ST for 10 nF between the supply and ground without a place. A change between planes of different nets is therefore a candidate with the measured distance, not a warning, and `distance` only keeps those out that have a capacitor right there. Pieces of track between two vias that are shorter than `stretch`, such as a hop under one other track, are passed over: 1 mm is a chosen value. The first and the last piece of the way count however short they are. Where it takes two capacitors or vias, the distance is that of the farther one. The lines of a bus or a pair that change between the same two planes are one finding, with every place and the one farthest from a via or capacitor first. Zones count by their fill: a net beside a zone without a current fill is left out with a note. Nothing is said of a via where no plane is found within `distance` on one of its sides, or where a plane has no net. A USB 2.0 pair known to run slower than 480 Mbit/s is left out, as its edges take 4 ns and more (*USB 2.0 specification*, table 7-9): by the `speed` of its nets in the project file, else by the `usb_rate` in the data of the parts at its ends, else by a name for full speed on its nets or pins (`USB_FS`, `USBFS`, `OTG_FS`).

**Fix.** A ground via right beside the signal's via, a capacitor between the two planes there, or a way that stays at one plane. TI recommends ground, not a supply, as the reference of fast signals.

**References.** TI SPRAAR7J, *High-Speed Interface Layout Guidelines*, section 2.4 ([ti.com](https://www.ti.com/lit/an/spraar7j/spraar7j.pdf)); ST AN5419, *Getting started with STM32H723/733, STM32H725/735 and STM32H730 hardware development*, section 9.4 ([st.com](https://www.st.com/resource/en/application_note/an5419-getting-started-with-stm32h723733-stm32h725735-and-stm32h730-value-line-hardware-development-stmicroelectronics.pdf)); Altium Designer, *High Speed Design Rules*, Return Path ([altium.com](https://www.altium.com/documentation/altium-designer/pcb/design-rule-types/high-speed)).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
