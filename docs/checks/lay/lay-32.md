# `LAY-32` Feedback track far from its pin or beside the switch node

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | hard, depends on TOOL-3 |

**Missing:** controllers without a switch pin, the gate and bootstrap nets as sources of noise, the body of an inductor wider than its pads, sensing an output that is a pour.

**Data it needs:** graph, part classes, values, rails, pin roles, signal following, layout, board pads, board nets, board copper, board fills.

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

## Settings

Set them in the project file under `[checks."LAY-32"]`, or for one run with `--set LAY-32.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `LAY-32.distance` | 10 mm | how far along the copper a part of the divider or of the compensation may be from its pin before it is listed |
| `LAY-32.gap` | 1 mm | how near to copper of the switch node a track counts as beside it |
| `LAY-32.beside` | 5 mm | how long a track may run beside the switch node before it is listed |
| `LAY-32.under` | 1 mm | how long a track may run under the inductor or the diode |
| `LAY-32.tap` | 5 mm | how far before the first output capacitor the output may be sensed |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only LAY-32` reports on it.

### `lay-32_feedback_tracks`

<div class="berc-sheet" markdown>
![The test schematic lay-32_feedback_tracks](../../assets/schematics/lay-32_feedback_tracks.svg#only-light){ width="4351" }
![The test schematic lay-32_feedback_tracks](../../assets/schematics/lay-32_feedback_tracks-dark.svg#only-dark){ width="4351" }
</div>

```text
  warning    LAY-32 #yc9    U5 senses /+5V_5 at L5.2 before its output capacitor: the track to R51.2 leaves 13.5 mm before C52, the nearest one
                            net /+5V_5, part U5
                            related: part C52, pin L5.2, pin R51.2
                            sense point = at the output capacitor or behind it (derived ROHM 60AN066E Rev.004, section 7: sense the output at the output capacitor or behind it)
                            tap = at most 5 mm (derived LAY-32 default)
                            sense point to C52 = 13.5 mm (pcb lay-32_feedback_tracks.kicad_pcb)
                            fix: take the track to R51.2 from the pad of C52
  warning    LAY-32 #kqm    the feedback track /FB3 of U3 runs 3 mm under L3 on F.Cu at x 129 y 80.1, with no plane between
                            net /FB3, part L3
                            related: part U3
                            feedback track = not under the inductor or the diode (derived TI SNVA054C (AN-1229), section 8: a feedback trace must not pass under the inductor or the diode)
                            under = at most 1 mm (derived LAY-32 default)
                            under L3 = 3 mm (pcb lay-32_feedback_tracks.kicad_pcb)
                            fix: route the track around L3, or on a layer behind a ground plane
  warning    LAY-32 #9cq    R63 on the compensation net /COMP6 is up to 24.33 mm along the copper from U6.5
                            net /COMP6, part U6
                            related: part R63, pin U6.5
                            distance = at most 10 mm (derived LAY-32 default)
                            way = 24.33 mm from pad to pad (pcb lay-32_feedback_tracks.kicad_pcb)
                            fix: put these parts at the pin; the long track belongs on the side with the low impedance, such as the output
  warning    LAY-32 #tbe    R21 and R22 on the feedback net /FB2 are up to 16.73 mm along the copper from U2.4
                            net /FB2, part U2
                            related: part R21, part R22, pin U2.4
                            distance = at most 10 mm (derived LAY-32 default)
                            way = 16.73 mm from pad to pad (pcb lay-32_feedback_tracks.kicad_pcb)
                            fix: put these parts at the pin; the long track belongs on the side with the low impedance, such as the output
  warning    LAY-32 #dms    R31 and R32 on the feedback net /FB3 are up to 15.6 mm along the copper from U3.4
                            net /FB3, part U3
                            related: part R31, part R32, pin U3.4
                            distance = at most 10 mm (derived LAY-32 default)
                            way = 15.6 mm from pad to pad (pcb lay-32_feedback_tracks.kicad_pcb)
                            fix: put these parts at the pin; the long track belongs on the side with the low impedance, such as the output
  warning    LAY-32 #9a2    the feedback track /FB4 of U4 runs 5.58 mm within 1 mm of the switch node /SW4 on F.Cu
                            net /FB4, net /SW4
                            related: part U4
                            beside = at most 5 mm (derived LAY-32 default)
                            closest = 0.85 mm at x 174.1 y 80 (pcb lay-32_feedback_tracks.kicad_pcb)
                            fix: route the track away from the switch node, or on a layer behind a ground plane
```

<!-- berc:generated-end -->
