# `LAY-31` Hot loop of a converter too large

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | hard, depends on TOOL-3 |

<!-- berc:facts-end -->

**Looks at.** The input capacitor, the switch and the rectifier of each switching converter, and the area of the loop through their pads.

**What it catches.** An input capacitor far from the switch pins or on the other side of the board, a loop that closes only through long tracks, and a switch node with much more copper than it needs.

**Why it matters.** The current in this loop is switched on and off in nanoseconds. Its inductance makes the ringing at the switch node, which stresses the switch and is the main source of the converter's noise.

**Example.** A buck converter has its 10 µF input capacitor 12 mm from VIN and PGND.

**How to check.** Find the capacitor nearest to the supply and ground pins of the switch. Measure the loop: capacitor, supply pin, ground pin, back to the capacitor. For a boost converter it is the output capacitor and the rectifier.

**Fix.** Put a small ceramic capacitor across the pins on the same side, with ground copper on the next layer under the loop.

**References.** TI SNVA054C, *AN-1229 SIMPLE SWITCHER PCB Layout Guidelines* ([ti.com](https://www.ti.com/lit/an/snva054c/snva054c.pdf)).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
