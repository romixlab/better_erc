# `LAY-5` Ground pours joined by too few stitching vias

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | hard, depends on TOOL-3, CFG-2 |

**Data it needs:** graph, rails, layout, board copper, board fills, project file: LAY-5.frequency.

<!-- berc:facts-end -->

**Looks at.** The fills of the ground zones on each copper layer, the vias and plated holes of their nets, the permittivity in the stackup, and the highest frequency on the board from the project (`frequency` of `LAY-5`).

**What it catches.** Ground pours on two layers joined by too few vias: a place farther from any ground via than a grid of six vias per wavelength of the highest frequency would leave, so that the two planes can resonate as a cavity. Also ground copper that hangs at one end: an island with one via or none, and a long narrow strip without a via at its end.

**Why it matters.** Two planes form a parallel-plate cavity with resonances whose wavelength is set by the board size. Fast edges switching between layers (a signal via changing reference planes) inject current into that cavity; without stitching vias nearby, it rings and radiates from the board edge. Pours on outer layers connected at one point are worse: they become patch antennas.

**Example.** A board with 0.35 ns clock edges has content up to about 1 GHz. In FR-4 (εr around 4.3) the wavelength at 1 GHz is about 300 mm / √4.3 ≈ 145 mm, so six vias per wavelength means a ground via at least every 24 mm across the plane pair, and next to every signal via that changes reference planes.

**How to check.** Set the highest frequency with real content under `[checks."LAY-5"]`, in MHz: 0.35 divided by the rise time of the fastest edges. Without it the check does not run. The via spacing is the wavelength in the board divided by `per_wavelength`. For each ground net, take the pours on two layers that follow one another, and find the place with copper of both that is farthest from every via and plated hole joining them. It is reported when it is farther away than the middle of a square of vias at that spacing, once for each net. A piece of a fill that is as long as the via spacing needs vias of its own: those that do not touch it do not count there. The fills of two zones of the net that meet on a layer are one piece. A zone that was never filled, or whose fill lies over copper of another net is taken to reach its outline, less the zones of other nets and rule areas, and a note names it: fill the zones and save the board before the check. In the fills of these nets the check also looks for copper that hangs at one end. Such copper resonates when it is a quarter of a wavelength long, half the length of copper that is held at both ends, so it may reach half the via spacing from where it is held. Reported are a piece of a pour that nothing joins to another layer, a piece joined at one place only that reaches farther from there, and a strip no wider than `strip` with copper farther than that from its nearest via and from wider copper. A wide piece with several vias is reported where its copper reaches as far from the nearest one as two pours may, also where no other layer has copper below it. The largest piece of the net is what the others hang on: of it only the strips count. Lengths are measured through the copper and rounded down, by up to 8 %. A pour on a single layer is not looked at. All that is found on a net is one finding. A ground via beside each via of a fast signal that changes its reference plane is `LAY-27`. The six vias per wavelength, the 3 mm of `strip` and the εr of 4.3 are chosen values: set `epsilon` from the data of the laminate.

**Fix.** Stitch ground pours on a grid at the computed spacing, along board edges, and next to every via where a fast signal changes layers. Put a via at the far end of each strip and island, or keep the pour out of there with a rule area.

**References.** The catalogue's video ([youtu.be/kdCJxdR7L_I](https://youtu.be/kdCJxdR7L_I)); Ott chapter 16; Altair Pollex DFE, *Stability Copper* ([help.altair.com](https://help.altair.com/Pollex/topics/pollex/verification/dfe_stability_copper_r.htm)) and *Antenna Ground* ([help.altair.com](https://help.altair.com/Pollex/topics/pollex/verification/dfe_antenna_ground_r.htm)).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."LAY-5"]`, or for one run with `--set LAY-5.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `LAY-5.frequency` | 1000 MHz | the highest frequency with real content on the board: 0.35 / rise time of its fastest edges |
| `LAY-5.per_wavelength` | 6 | ground vias wanted in each wavelength |
| `LAY-5.epsilon` | 4.3 | relative permittivity of the board, where the stackup of the board file gives none |
| `LAY-5.strip` | 3 mm | the widest copper that counts as a strip, which needs vias of its own |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only LAY-5` reports on it.

### `lay-5_ground_fingers`

<div class="berc-sheet" markdown>
![The test schematic lay-5_ground_fingers](../../assets/schematics/lay-5_ground_fingers.svg#only-light){ width="1524" }
![The test schematic lay-5_ground_fingers](../../assets/schematics/lay-5_ground_fingers-dark.svg#only-dark){ width="1524" }
</div>

```text
  warning    LAY-5 #9p3     a piece of the /AGND pour on F.Cu is joined to the other layers at one place and reaches 14.4 mm from there, to x 116.9 y 131.1; at 1000 MHz copper held at one end may be 12 mm long
                            net /AGND
                            frequency = 1000 MHz (project lay-5_ground_fingers.berc.toml checks.LAY-5.frequency)
                            permittivity = 4.3 (pcb lay-5_ground_fingers.kicad_pcb)
                            vias per wavelength = 6 (derived LAY-5 default)
                            fix: a ground via at the far end of the copper, or a rule area that keeps the pour out of there
  warning    LAY-5 #awp     a piece of the /DGND pour on F.Cu at x 162.5 y 134, 13 mm long, is joined to no other layer; at 1000 MHz copper held at one end may be 12 mm long
                            net /DGND
                            frequency = 1000 MHz (project lay-5_ground_fingers.berc.toml checks.LAY-5.frequency)
                            permittivity = 4.3 (pcb lay-5_ground_fingers.kicad_pcb)
                            vias per wavelength = 6 (derived LAY-5 default)
                            fix: a ground via at the far end of the copper, or a rule area that keeps the pour out of there
  warning    LAY-5 #qwx     a strip of the /GND pour on F.Cu has copper 12.9 mm from its nearest via and from wider copper, at x 135.3 y 111.9; at 1000 MHz that may be 12 mm at most
                            net /GND
                            frequency = 1000 MHz (project lay-5_ground_fingers.berc.toml checks.LAY-5.frequency)
                            permittivity = 4.3 (pcb lay-5_ground_fingers.kicad_pcb)
                            vias per wavelength = 6 (derived LAY-5 default)
                            strip = 3 mm (derived LAY-5 default)
                            fix: a ground via at the far end of the copper, or a rule area that keeps the pour out of there
```

### `lay-5_ground_islands`

<div class="berc-sheet" markdown>
![The test schematic lay-5_ground_islands](../../assets/schematics/lay-5_ground_islands.svg#only-light){ width="1044" }
![The test schematic lay-5_ground_islands](../../assets/schematics/lay-5_ground_islands-dark.svg#only-dark){ width="1044" }
</div>

```text
  warning    LAY-5 #5qt     the pieces of the /GND pours on F.Cu and B.Cu at x 122.09 y 102.01 have no via between them; at 1000 MHz they need one at least every 24.1 mm
                            net /GND
                            frequency = 1000 MHz (project lay-5_ground_islands.berc.toml checks.LAY-5.frequency)
                            permittivity = 4.3 (derived LAY-5 default)
                            vias per wavelength = 6 (derived LAY-5 default)
                            fix: ground vias on a grid of this spacing over the pours, along the board edge and beside each via of a fast signal that changes layers
```

### `lay-5_ground_stitching`

<div class="berc-sheet" markdown>
![The test schematic lay-5_ground_stitching](../../assets/schematics/lay-5_ground_stitching.svg#only-light){ width="1044" }
![The test schematic lay-5_ground_stitching](../../assets/schematics/lay-5_ground_stitching-dark.svg#only-dark){ width="1044" }
</div>

```text
  warning    LAY-5 #ccp     the /GND pours on F.Cu and B.Cu have no via between them within 76.5 mm of x 178.31 y 110.04; at 1000 MHz they need one at least every 24.1 mm
                            net /GND
                            frequency = 1000 MHz (project lay-5_ground_stitching.berc.toml checks.LAY-5.frequency)
                            permittivity = 4.3 (derived LAY-5 default)
                            vias per wavelength = 6 (derived LAY-5 default)
                            fix: ground vias on a grid of this spacing over the pours, along the board edge and beside each via of a fast signal that changes layers
```

<!-- berc:generated-end -->
