# `LAY-31` Hot loop of a converter too large

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | hard, depends on TOOL-3 |

<!-- berc:facts-end -->

**Looks at.** The buck, boost and buck-boost converters with a switch node and an inductor of their own. For each, the capacitor that closes the loop of the pulsed current: at the input of a buck converter, at the output of a boost converter, at both for a buck-boost converter with its switches inside. The switches are the pins of the converter, or the transistors and the diode at its switch node.

**What it catches.** A loop capacitor on the other side of the board, or none near the switch. As candidates: a loop capacitor farther away than `distance`, and a switch node with much more copper than its pads need.

**Why it matters.** The current in this loop is switched on and off in nanoseconds. Its inductance makes the ringing at the switch node, which stresses the switch and is the main source of the converter's noise. AN-1229 counts about 20 nH for each inch of track, and 0.7 V across an inch at 1 A. The switch node itself is an antenna, and grows with its copper.

**Example.** A buck converter has its 10 µF input capacitor 12 mm from VIN and PGND. Another one has it under the converter, on the bottom of the board, joined through vias.

**How to check.** Find the capacitor nearest to the supply and ground pins of the switch. Measure the loop: capacitor, supply pin, ground pin, back to the capacitor. For a boost converter it is the output capacitor and the rectifier.

- Where a converter has pins named for its power stage, such as `PVIN` and `PGND`, only these and an exposed pad count: a capacitor at `AVIN` and `AGND` does not close the loop. Beside an `AVIN`, a `VIN` is the power pin.
- A capacitor counts from 0.1 µF on, the smallest bypass capacitor that AN-1229 names, and when its value does not read. Electrolytic, tantalum and other polarized capacitors do not close the loop.
- The way is measured from pad edge to pad edge along the copper, or straight where the board file does not state tracks and fills or a zone on the way is not filled.
- On the other side: a warning when no capacitor within `far` shares a side with the switch. The ROHM guide shows this layout as one not to use, and AN-1229 reports failures in the field with a bypass capacitor joined through vias. A part with through-hole pads is on both sides.
- None near: a warning when the nearest capacitor is farther than `far`, 20 mm. The ROHM guide lets a bulk capacitor be that far away only when a bypass capacitor is at the pins.
- Farther than `distance`: a candidate. No guide gives a limit: each asks for the shortest way. The 6 mm are a chosen value, as in [`LAY-17`](lay-17.md).
- The switch node: a candidate when its copper on all layers is more than `node_area` and more than twice the box around its pads. Both are chosen values. The guides ask for a node no larger than its current and its heat need.

Not judged: an inverting or isolated converter, a module with its inductor inside, a controller that has no switch pin, a converter with a current shunt between its low-side transistor and ground, and a buck-boost converter with transistors outside.

**Fix.** Put a small ceramic capacitor across the pins on the same side, with ground copper on the next layer under the loop.

**References.** TI SNVA054C, *AN-1229 SIMPLE SWITCHER PCB Layout Guidelines*, sections 2 to 5 ([ti.com](https://www.ti.com/lit/an/snva054c/snva054c.pdf)); ROHM 60AN066E, *PCB Layout Techniques of Buck Converter* ([rohm.com](https://fscdn.rohm.com/en/products/databook/applinote/ic/power/switching_regulator/converter_pcb_layout_appli-e.pdf)).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
