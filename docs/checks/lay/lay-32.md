# `LAY-32` Feedback track far from its pin or beside the switch node

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | hard, depends on TOOL-3 |

<!-- berc:facts-end -->

**Looks at.** The feedback, compensation and sense nets of each converter with a switch node on the board, and the copper of its switch node, its inductor and its diode. Behind a series resistor at the feedback pin, the tap of the divider too. A net that carries the output or a shunt current is none of these.

**What it catches.** A track of these nets that runs under the inductor or the diode with no plane between, and an output that is sensed before its first output capacitor. As candidates: a part of the divider or of the compensation farther from its pin than `distance`, and a track that runs beside the switch node, or over it, with no plane between.

**Why it matters.** The divider has an impedance of some kilohms. A few picofarads to a node that jumps by 12 V in a nanosecond are enough to add ripple to the feedback, and the output jitters or oscillates. Between the inductor and the output capacitor the full ripple current drops a voltage across the track, which the feedback then follows.

**Example.** The FB track of a buck converter runs for 10 mm under the inductor on the second layer.

**How to check.** Measure the track from the FB pin to the divider, and how long it runs within a set distance of switch-node copper on its own layer and the layers beside it without a plane between.

- Under the inductor or the diode: a warning from 1 mm on (`under`). The part counts as the strip between its two pads, as wide as the narrower one, so a track under the rim of a larger body is not seen. AN-1229 asks for no feedback track there on either side of the board; a ground plane between the two is the shield that the check accepts. For a track on another layer, a pour under the part on its own layer is one too. A pour of the switch node never is.
- Sensed too early: a warning when the track to the divider, or to a feedback pin at the output itself, leaves the output more than `tap` before the nearest output capacitor. The ROHM guide asks for a sense point at the output capacitor or behind it. An output with a pour on it is not judged, as the current has no one way there.
- Far from the pin: a candidate. The guides ask for parts close to the pin and give no limit. The 10 mm of `distance` are a chosen value.
- Beside the switch node: a candidate when a track runs longer than `beside` within `gap` of copper of the switch node, seen from above, on its own layer or on another one with no plane between. Both limits are chosen values. A short crossing does not count.
- A zone that could be the plane and is not filled: the net is left out with a note.

Not judged: a converter without a switch pin, such as a controller that only drives gates, and a track beside the gate or the bootstrap net.

**Fix.** Put the divider at the FB pin and take the long track from the output, which has a low impedance. Keep it away from the switch node and the inductor.

**References.** TI SNVA054C, *AN-1229 SIMPLE SWITCHER PCB Layout Guidelines*, section 8 ([ti.com](https://www.ti.com/lit/an/snva054c/snva054c.pdf)); ROHM 60AN066E, *PCB Layout Techniques of Buck Converter*, section 7 ([rohm.com](https://fscdn.rohm.com/en/products/databook/applinote/ic/power/switching_regulator/converter_pcb_layout_appli-e.pdf)); TI SNVA021C, *AN-1149 Layout Guidelines for Switching Power Supplies*, section 4, for the compensation ([ti.com](https://www.ti.com/lit/an/snva021c/snva021c.pdf)).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
