# `LAY-31` Hot loop of a converter too large

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | hard, depends on TOOL-3 |

**Missing:** inverting and isolated converters, controllers without a switch pin, a current shunt under the low-side transistor, buck-boost converters with transistors outside.

**Data it needs:** graph, part classes, values, rails, pin roles, signal following, layout, board pads.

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

## Settings

Set them in the project file under `[checks."LAY-31"]`, or for one run with `--set LAY-31.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `LAY-31.distance` | 6 mm | how far the capacitor of the loop may be from a pin of the switch, along the copper, before it is listed |
| `LAY-31.far` | 20 mm | how far from the switch a capacitor no longer closes the loop, from pad edge to pad edge |
| `LAY-31.node_area` | 100 mm² | how much copper a switch node may have on all layers before it is listed |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only LAY-31` reports on it.

### `lay-31_hot_loops`

<div class="berc-sheet" markdown>
![The test schematic lay-31_hot_loops](../../assets/schematics/lay-31_hot_loops.svg#only-light){ width="4286" }
![The test schematic lay-31_hot_loops](../../assets/schematics/lay-31_hot_loops-dark.svg#only-dark){ width="4286" }
</div>

```text
  warning    LAY-31 #163    the input capacitor of U3 on /+12V_3, C31, is on the bottom of the board, and U3.1 and U3.2 are on the other side: the pulsed current goes through vias
                            net /+12V_3, part U3
                            related: part C31, pin U3.1, pin U3.2
                            capacitor = on the side of the switch, without vias on the way (derived TI SNVA054C (AN-1229), section 5; ROHM 60AN066E Rev.004, input capacitor placement)
                            C31 to U3 = 2.85 mm and 2.85 mm straight (pcb lay-31_hot_loops.kicad_pcb)
                            loop = 16 mm², 19.54 mm round (pcb lay-31_hot_loops.kicad_pcb)
                            fix: put a ceramic capacitor of 0.1 µF or more across U3.1 and U3.2, on the same side of the board, with a ground plane on the next layer
  warning    LAY-31 #ztt    no input capacitor of U4 on /+12V_4 is near U4.1 and U4.2: C41 is the nearest, 23.85 mm away
                            net /+12V_4, part U4
                            related: part C41, pin U4.1, pin U4.2
                            far = at most 20 mm (derived LAY-31 default)
                            C41 to U4 = 23.85 mm and 23.85 mm straight (pcb lay-31_hot_loops.kicad_pcb)
                            loop = 95 mm², 58.14 mm round (pcb lay-31_hot_loops.kicad_pcb)
                            fix: put a ceramic capacitor of 0.1 µF or more across U4.1 and U4.2, on the same side of the board, with a ground plane on the next layer
  warning    LAY-31 #j1y    the input capacitor of U2 on /+12V_2, C21, is 9.85 mm from U2.1 and 12.31 mm from U2.2 along the copper
                            net /+12V_2, part U2
                            related: part C21, pin U2.1, pin U2.2
                            distance = at most 6 mm (derived LAY-31 default)
                            C21 to U2 = 9.85 mm and 9.85 mm straight (pcb lay-31_hot_loops.kicad_pcb)
                            loop = 43 mm², 30.14 mm round (pcb lay-31_hot_loops.kicad_pcb)
                            fix: put a ceramic capacitor of 0.1 µF or more across U2.1 and U2.2, on the same side of the board, with a ground plane on the next layer
  warning    LAY-31 #g0g    the output capacitor of U5 on /+12V_5, C52, is 11.52 mm from D5.1 and 17.31 mm from U5.2 along the copper
                            net /+12V_5, part U5
                            related: part C52, pin D5.1, pin U5.2
                            distance = at most 6 mm (derived LAY-31 default)
                            C52 to U5 = 8.47 mm and 14.85 mm straight (pcb lay-31_hot_loops.kicad_pcb)
                            loop = 65 mm², 43.86 mm round (pcb lay-31_hot_loops.kicad_pcb)
                            fix: put a ceramic capacitor of 0.1 µF or more across D5.1 and U5.2, on the same side of the board, with a ground plane on the next layer
  warning    LAY-31 #m79    the input capacitor of U8 on /+12V_8, C81, is 9.85 mm from U8.1 and 12.31 mm from U8.2 along the copper
                            net /+12V_8, part U8
                            related: part C81, pin U8.1, pin U8.2
                            distance = at most 6 mm (derived LAY-31 default)
                            C81 to U8 = 9.85 mm and 9.85 mm straight (pcb lay-31_hot_loops.kicad_pcb)
                            loop = 43 mm², 30.14 mm round (pcb lay-31_hot_loops.kicad_pcb)
                            fix: put a ceramic capacitor of 0.1 µF or more across U8.1 and U8.2, on the same side of the board, with a ground plane on the next layer
  warning    LAY-31 #pna    the input capacitor of U9 on /+12V_9, C92, is 13.55 mm from U9.5 and 16.35 mm from U9.7 along the copper
                            net /+12V_9, part U9
                            related: part C92, pin U9.5, pin U9.7
                            distance = at most 6 mm (derived LAY-31 default)
                            C92 to U9 = 13.55 mm and 13.55 mm straight (pcb lay-31_hot_loops.kicad_pcb)
                            loop = 60 mm², 37.88 mm round (pcb lay-31_hot_loops.kicad_pcb)
                            fix: put a ceramic capacitor of 0.1 µF or more across U9.5 and U9.7, on the same side of the board, with a ground plane on the next layer
  warning    LAY-31 #336    the switch node of U7, /SW7, has 183 mm² of copper on all layers; the box around its pads is 17 mm²
                            net /SW7, part U7
                            node_area = at most 100 mm² (derived LAY-31 default)
                            /SW7 copper = 183 mm² (pcb lay-31_hot_loops.kicad_pcb)
                            fix: keep the node to the copper that its current and the heat need, on the side of the converter only
```

LAY-31 also fires on the test schematics of other checks: `pas-32_stray_fields`.

<!-- berc:generated-end -->
