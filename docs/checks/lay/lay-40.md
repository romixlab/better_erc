# `LAY-40` Part, via or copper step in a flex bend

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-done">●</span> done | hard, depends on TOOL-3, CFG-2 |

**Data it needs:** graph, layout, board pads, board copper, project file: bends.

<!-- berc:facts-end -->

**Looks at.** The bends and the stiffeners of a flexible board as the project file states them ([`bends` and `stiffeners`](../../project-file.md#say-where-a-flex-board-bends)), and the pads, vias and tracks in each bend.

**What it catches.** A part, a via or a stiffener in a bend, a track that changes its width or does not cross at a right angle there, and a bend radius too small for the thickness and the number of copper layers.

**Why it matters.** All strain of the bend gathers at a step in the copper or the thickness. The track cracks there, after some bends or at once. The barrel of a via and the solder joints of a part cannot stretch at all.

**Example.** The edge of a stiffener and a via sit in the bend line of a two-layer flex.

**How to check.** A board file is flat and does not say where the board will be bent, so the project file states each bend: its line, its inside radius and its angle. Without `[bends]` the check does not run. A bend takes a strip of the board on both sides of its line, as wide as the arc in the middle of the thickness, or as `width` says. Each kind of problem is one finding for a bend:

- A part is in the bend when one of its pads is, or when it stands across the bend with pads on both sides.
- A via counts when its ring reaches into the strip.
- A stiffener counts when any of it lies in the strip. One that ends right where the bend begins is fine.
- A track counts when its middle line runs more than `angle` off a right angle to the bend line, or when it joins a track of another width inside the strip. These two findings are warnings. The 5° of `angle` are a chosen value.
- The radius is held against the thickness: 6 times for a fixed bend with one or two copper layers and 12 times with more; 100, 150 and 200 times for a bend that moves in use, with one, two and more layers. Published guides do not agree on these multiples. These are the lowest ones that the references below give, so set `ratio` when the maker of the board asks for more, or allows less. A bend without `flexing` is judged as a fixed one. Without `thickness` the radius is not judged, and a note says so. Without `layers`, the layers with copper in the bend are counted. Zones without a current fill may add layers: when the radius is enough only without them, it is not judged, and a note says so.

Zones poured across a bend are not reported. A hole without plating is no finding either.

**Fix.** Move the features out of the bend, cross it at a right angle with an even width, and use rounded corners.

**References.** IPC-2223, *Sectional Design Standard for Flexible and Rigid-Flexible Printed Boards*, as quoted by two guides: Cadence, *Rigid-Flex PCB Design Review Checklist*, sections 1.1, 1.2 and 2.5 ([cadence.com](https://www5.cadence.com/rs/070-BII-206/images/Rigid_Flex_Checklist-web.pdf)), and JLCPCB, *Flex PCB Bend Radius* ([jlcpcb.com](https://jlcpcb.com/blog/flex-pcb-bend-radius)), which gives 10 times for a fixed bend with one or two layers and 20 times with more.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."LAY-40"]`, or for one run with `--set LAY-40.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `LAY-40.angle` | 5 degrees | how far from a right angle a track may cross a bend |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only LAY-40` reports on it.

### `lay-40_flex_tail`

<div class="berc-sheet" markdown>
![The test schematic lay-40_flex_tail](../../assets/schematics/lay-40_flex_tail.svg#only-light){ width="830" }
![The test schematic lay-40_flex_tail](../../assets/schematics/lay-40_flex_tail-dark.svg#only-dark){ width="830" }
</div>

```text
  error      LAY-40 #9fz    the stiffener tail reaches into the bend hinge
                            board lay-40_flex_tail
                            stiffener = tail (project lay-40_flex_tail.berc.toml stiffeners.tail.outline)
                            bend line = x 120 y 100 to x 120 y 120 (project lay-40_flex_tail.berc.toml bends.hinge.line)
                            fix: end the stiffener before the bend begins
  error      LAY-40 #a38    the bend hinge has a radius of 1 mm, and a fixed bend with 2 copper layers and a thickness of 0.2 mm needs 1.2 mm
                            board lay-40_flex_tail
                            radius = 1 mm (project lay-40_flex_tail.berc.toml bends.hinge.radius)
                            thickness = 0.2 mm (project lay-40_flex_tail.berc.toml bends.hinge.thickness)
                            copper layers = 2 (pcb lay-40_flex_tail.kicad_pcb)
                            radius over thickness = 6 (derived IPC-2223)
                            fix: bend the board around a larger radius, or make it thinner or with fewer copper layers there
  error      LAY-40 #gjq    a via of /GND lies in the bend hinge, at x 120 y 106
                            net /GND
                            vias in the bend = 1 (pcb lay-40_flex_tail.kicad_pcb)
                            bend line = x 120 y 100 to x 120 y 120 (project lay-40_flex_tail.berc.toml bends.hinge.line)
                            fix: move the via to a place that stays flat: its barrel cracks when the board around it bends
  error      LAY-40 #pkn    R1 lies in the bend hinge, at x 120 y 103
                            part R1
                            parts in the bend = 1 (pcb lay-40_flex_tail.kicad_pcb)
                            bend line = x 120 y 100 to x 120 y 120 (project lay-40_flex_tail.berc.toml bends.hinge.line)
                            fix: move the part to a place that stays flat, or move the bend
  warning    LAY-40 #hr2    /SIG_B changes the track width in the bend hinge: 0.2 mm to 0.4 mm on F.Cu at x 120 y 109
                            net /SIG_B
                            widths = 0.2 mm and 0.4 mm (pcb lay-40_flex_tail.kicad_pcb)
                            bend line = x 120 y 100 to x 120 y 120 (project lay-40_flex_tail.berc.toml bends.hinge.line)
                            fix: keep one width through the bend and change it where the board stays flat
  warning    LAY-40 #r11    /SIG_C runs through the bend hinge up to 45° off a right angle, on F.Cu at x 120 y 113
                            net /SIG_C
                            off a right angle = 45.0° (pcb lay-40_flex_tail.kicad_pcb)
                            allowed = 5° (derived LAY-40 default)
                            bend line = x 120 y 100 to x 120 y 120 (project lay-40_flex_tail.berc.toml bends.hinge.line)
                            fix: cross the bend straight, at a right angle to its line, and turn outside it
```

<!-- berc:generated-end -->
