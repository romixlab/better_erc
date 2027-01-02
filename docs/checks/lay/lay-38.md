# `LAY-38` Part bodies overlap or hang over a cutout

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-done">●</span> done | hard, depends on TOOL-3 |

**Data it needs:** graph, part classes, layout, board pads, board outline.

<!-- berc:facts-end -->

**Looks at.** The courtyards, fab drawings and pads of the fitted parts, the board outline and its cutouts.

**What it catches.** Parts on one side whose courtyards overlap, a part on the leads of a part from the other side, pads over a cutout or past the edge of the board, and bodies that hang over a cutout or the edge.

**Why it matters.** Two bodies in one place cannot both be fitted. A pad over a cutout makes no joint. A body that hangs over an edge has no support there and is in the way of a housing or the next board in the panel.

**Example.** A capacitor sits under the overhang of a USB socket.

**How to check.** Compare the courtyards on each side pair by pair. Where the fab drawing of one part lies on the fab drawing or the pads of the other, the two are in each other's way: an error. Where only the courtyards overlap, the parts may still fit, closer than the footprints ask for. All such pairs of a side are one finding, with the distance between the bodies and the tightest first: a suggestion, and a warning when two bodies are closer than `spacing`. The 0.25 mm of `spacing` is the least that NextPCB and others ask for between small surface-mount parts; take the figure of the assembler. The body is the outline on the fab layer that the rest of the drawing lies in, such as the circle of a round capacitor. Without one it is the box around the lines there. A part without a closed courtyard on a side counts there by its pads, such as the leads of a through-hole part on the bottom; the vias in an exposed pad do not count. Two parts without courtyards are in each other's way where their drawn bodies overlap. Two outlines that share less than 0.05 mm only touch. Parts whose bodies meet on one side are one finding for each group.

Some parts are made to stand over others, and are known by their description, value or the names of their symbol and footprint. A light pipe or an LED holder may stand over an LED, but not over another part. A shield can or a heat sink may stand over any part, and so may a module or a display whose pads are all holes, as it comes on headers; a DC/DC converter or a 7-segment display stands flat on the board and may not. The part under it still has to keep off its pads. With `read = "yes"` under `[libraries]`, two parts of which one ends below the other by their 3D models are not in each other's way either.

Then hold each part against the outline. Soldered pads over a cutout or past the edge are an error. Castellated pads, contact fingers and plated holes cut by the edge belong there. A body that reaches more than `overhang` over an opening, past its outermost pads, is only listed as a candidate: a sensor may look through the hole. The 0.5 mm of `overhang` is a chosen value. A slot between the pads of a part is meant to be there, such as the isolation slot under an optocoupler. Connectors are not held against the outline, and neither is the body of a switch, an LED, a light pipe or a battery. A cutout that a footprint brings itself does not count against its own part.

Parts that are not fitted, mounting holes, test points, net ties and footprints kept out of the BOM are left out. A board file without courtyards, a courtyard that is not closed, a part with neither a courtyard nor a fab drawing, and an outline that is not closed are named in a note. Other parts stacked on purpose get a waiver.

**Fix.** Move one of the parts, or change the outline.

**References.** IPC-7351B, *Generic Requirements for Surface Mount Design and Land Pattern Standard*, courtyard: the smallest area that keeps a minimum electrical and mechanical clearance around the body and the land pattern; KiCad Library Convention F5.3, courtyard layer requirements; NextPCB, *PCB Assembly DFM Guidelines*, clearances and spacing rules ([nextpcb.com](https://www.nextpcb.com/blog/pcb-assembly-dfm-guidelines)).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."LAY-38"]`, or for one run with `--set LAY-38.NAME=VALUE`. A name that starts with `libraries.` is shared by several checks and is set under that name alone.

| Setting | Default | Meaning |
|---|---|---|
| `LAY-38.overhang` | 0.5 mm | how far a body may reach past its pads over the edge of the board or a cutout before it is listed |
| `LAY-38.spacing` | 0.25 mm | the least distance between two bodies that the assembler places without trouble |
| `libraries.read` | `no` | whether the KiCad libraries and the 3D model files of this PC are read: the result depends on what is installed, and reading the models of a large board takes up to a minute |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only LAY-38` reports on it.

### `lay-38_bodies_by_shape`

<div class="berc-sheet" markdown>
![The test schematic lay-38_bodies_by_shape](../../assets/schematics/lay-38_bodies_by_shape.svg#only-light){ width="2715" }
![The test schematic lay-38_bodies_by_shape](../../assets/schematics/lay-38_bodies_by_shape-dark.svg#only-dark){ width="2715" }
</div>

```text
  error      LAY-38 #kn8    the body of one part lies on another part on the top: C3 and J1 (6.43 mm)
                            part C3, part J1
                            overlap = C3 and J1 (6.43 mm) (pcb lay-38_bodies_by_shape.kicad_pcb)
                            fix: move one of the parts; for parts stacked on purpose, waive the finding
                            input in1:83ad0279f68d4180
  error      LAY-38 #x13    the body of one part lies on another part on the top: R1 and R2 (0.26 mm)
                            part R1, part R2
                            overlap = R1 and R2 (0.26 mm) (pcb lay-38_bodies_by_shape.kicad_pcb)
                            fix: move one of the parts; for parts stacked on purpose, waive the finding
                            input in1:373263933bffa81c
  suggestion LAY-38 #5g2    courtyards overlap on the top, with this distance between the bodies: C1 to C2 (0.53 mm); the drawn bodies have 0.25 mm or more between them
                            part C1, part C2
                            between the bodies = C1 to C2 (0.53 mm) (pcb lay-38_bodies_by_shape.kicad_pcb)
                            spacing = 0.25 mm (derived LAY-38 default)
                            fix: move the parts apart, or draw the courtyard smaller where the assembler can place them so close
                            input in1:eeb1e059e6e87605
```

### `lay-38_bodies_in_one_place`

<div class="berc-sheet" markdown>
![The test schematic lay-38_bodies_in_one_place](../../assets/schematics/lay-38_bodies_in_one_place.svg#only-light){ width="2715" }
![The test schematic lay-38_bodies_in_one_place](../../assets/schematics/lay-38_bodies_in_one_place-dark.svg#only-dark){ width="2715" }
</div>

```text
  error      LAY-38 #v3x    the body of one part lies on another part on the top: C1 and J1 (2.51 mm)
                            part C1, part J1
                            overlap = C1 and J1 (2.51 mm) (pcb lay-38_bodies_in_one_place.kicad_pcb)
                            fix: move one of the parts; for parts stacked on purpose, waive the finding
                            input in1:32fbae0ea0ba5822
  error      LAY-38 #xzw    the body of one part lies on another part on the bottom: C2 and J2 (0.38 mm)
                            part C2, part J2
                            overlap = C2 and J2 (0.38 mm) (pcb lay-38_bodies_in_one_place.kicad_pcb)
                            fix: move one of the parts; for parts stacked on purpose, waive the finding
                            input in1:8fa0a91991e52a90
  error      LAY-38 #5n7    pads lie over a cutout or past the edge of the board: R3 (0.63 mm)
                            part R3
                            past the edge = R3 (0.63 mm) (pcb lay-38_bodies_in_one_place.kicad_pcb)
                            fix: move the part onto the board, or change the outline
                            input in1:b9addcc4551266a1
  suggestion LAY-38 #8h3    courtyards overlap on the top, with this distance between the bodies: R1 to R2 (1.06 mm); the drawn bodies have 0.25 mm or more between them
                            part R1, part R2
                            between the bodies = R1 to R2 (1.06 mm) (pcb lay-38_bodies_in_one_place.kicad_pcb)
                            spacing = 0.25 mm (derived LAY-38 default)
                            fix: move the parts apart, or draw the courtyard smaller where the assembler can place them so close
                            input in1:3cebbea0671f2064
  suggestion LAY-38 #qmj    bodies hang over a cutout or the edge of the board with no pads around the place: R8 (2 mm)
                            part R8
                            overhang = R8 (2 mm) (pcb lay-38_bodies_in_one_place.kicad_pcb)
                            limit = 0.5 mm (derived LAY-38 default)
                            fix: move the part, or waive the finding where the part is made to stand over the opening
                            input in1:33c263a2dee24c83
```

### `lay-38_made_to_stand_over`

<div class="berc-sheet" markdown>
![The test schematic lay-38_made_to_stand_over](../../assets/schematics/lay-38_made_to_stand_over.svg#only-light){ width="2717" }
![The test schematic lay-38_made_to_stand_over](../../assets/schematics/lay-38_made_to_stand_over-dark.svg#only-dark){ width="2717" }
</div>

```text
  error      LAY-38 #ppy    the body of one part lies on another part on the top: C4 and J1 (2.2 mm)
                            part C4, part J1
                            overlap = C4 and J1 (2.2 mm) (pcb lay-38_made_to_stand_over.kicad_pcb)
                            fix: move one of the parts; for parts stacked on purpose, waive the finding
                            input in1:b6729150b4da1aaa
  warning    LAY-38 #feq    courtyards overlap on the top, with this distance between the bodies: R1 to R2 (0.16 mm) and R3 to R4 (1.06 mm); the closest bodies have less than 0.25 mm between them
                            part R1, part R2, part R3, part R4
                            between the bodies = R1 to R2 (0.16 mm), R3 to R4 (1.06 mm) (pcb lay-38_made_to_stand_over.kicad_pcb)
                            spacing = 0.25 mm (derived LAY-38 default)
                            fix: move the parts apart, or draw the courtyard smaller where the assembler can place them so close
                            input in1:3c5c3211ef3e5172
```

LAY-38 also fires on the test schematics of other checks: `lay-6_hidden_marks`.

<!-- berc:generated-end -->
