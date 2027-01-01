# `LAY-32` Feedback or sense track far from its pin or beside the switch node

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | hard, depends on TOOL-3 |

<!-- berc:facts-end -->

**Looks at.** The feedback, current-sense and other high-impedance tracks of each converter, and the copper of its switch node and inductor.

**What it catches.** A feedback divider far from the FB pin, a sense track that runs beside the switch node or under the inductor with no plane between, and a track that does not start at the point it should sense.

**Why it matters.** The divider has an impedance of some kilohms. A few picofarads to a node that jumps by 12 V in a nanosecond are enough to add ripple to the feedback, and the output jitters or oscillates.

**Example.** The FB track of a buck converter runs for 10 mm under the inductor on the second layer.

**How to check.** Measure the track from the FB pin to the divider, and how long it runs within a set distance of switch-node copper on its own layer and the layers beside it without a plane between.

**Fix.** Put the divider at the FB pin and take the long track from the output, which has a low impedance. Keep it away from the switch node and the inductor.

**References.** TI SNVA054C, *AN-1229 SIMPLE SWITCHER PCB Layout Guidelines* ([ti.com](https://www.ti.com/lit/an/snva054c/snva054c.pdf)).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
