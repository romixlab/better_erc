# `LAY-27` Fast signal changes its reference plane without a return via

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | hard, depends on TOOL-3, NET-37 |

<!-- berc:facts-end -->

**Looks at.** The fast nets of the board (`NET-37`), the way of each from its driver to its loads, and the plane beside every stretch of it.

**What it catches.** A via that takes a fast signal from one reference plane to another with no ground via close by, or, where the new plane is a supply, with no capacitor between the two planes close by.

**Why it matters.** The return current flows in the plane beside the track. Where the signal changes planes, the return current has to change too. Without a via or a capacitor nearby it spreads between the planes, couples into every other via there and radiates at the board's edges.

**Example.** An SPI clock goes from the top layer over ground to the bottom layer over +3V3. The nearest ground via is 12 mm away.

**How to check.** For each fast net compare the planes before and after every hole of the way. On a change from ground to ground look for a ground via, on a change to a supply for a capacitor from that supply to ground. The distance allowed is a setting: 1.5 mm is the default of a commercial tool.

**Fix.** A ground via beside the signal via, a capacitor between the two planes there, or a way that stays at one plane.

**References.** Altium Designer, *High Speed Design Rules*, Return Path ([altium.com](https://www.altium.com/documentation/altium-designer/pcb/design-rule-types/high-speed)).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
