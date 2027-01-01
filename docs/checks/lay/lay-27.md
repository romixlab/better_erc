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

**How to check.** For each fast net compare the planes before and after every via of the way. The nearest plane counts, and the one on the other side of the track when it is at most three times as far away. Where one of them goes on after the via, nothing has changed. Else look around the via: two planes of one net need a via or a plated hole that touches both within `distance`, two planes of different nets need a fitted capacitor, a net tie or a 0 Ω resistor between them there. Two capacitors over a third net, such as both supplies to ground, also do. TI asks for stitching vias within 200 mil (5.08 mm) of the signal's via, middle to middle, the closer the better, and for capacitors of 1 µF or less as close as possible. 5.08 mm is the default of `distance` for both. Altium Designer starts from 1.5 mm, which is the stricter setting. Pieces of track shorter than `stretch`, such as a hop under one other track, are passed over: 1 mm is a chosen value. Two lines of a pair are one finding. Zones count by their fill: a net beside a zone without a current fill is left out with a note. Nothing is said of a via where no plane is found within `distance` on one of its sides, or where a plane has no net.

**Fix.** A ground via right beside the signal's via, a capacitor between the two planes there, or a way that stays at one plane. TI recommends ground, not a supply, as the reference of fast signals.

**References.** TI SPRAAR7J, *High-Speed Interface Layout Guidelines*, section 2.4 ([ti.com](https://www.ti.com/lit/an/spraar7j/spraar7j.pdf)); Altium Designer, *High Speed Design Rules*, Return Path ([altium.com](https://www.altium.com/documentation/altium-designer/pcb/design-rule-types/high-speed)).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
