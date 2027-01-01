# `LAY-37` Board feature below the fab's limits

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on TOOL-3, CFG-2 |

**Missing:** the depth of blind and buried vias against their width, for which none of the fabs states a limit; pads with a shape per layer.

**Data it needs:** layout, board pads, board copper, project file: LAY-37.fab.

<!-- berc:facts-end -->

**Looks at.** Track widths, gaps, drills, annular rings, the depth of holes against their width, mask webs and milled inner corners, and the limits of the chosen fab.

**What it catches.** A feature of the board below what the fab can make. The design rule check of the layout tool compares only with the limits typed into the project.

The features are the track widths, the gaps between copper of two nets, the finished diameter of round holes, the width of slots, the copper ring around plated holes, the depth of through holes, the solder mask between two openings, and the inner corners of the edge and of openings in the board.

**Why it matters.** The fab asks back, changes the data, or builds boards with a low yield. Holes that are too deep for their width are plated thin and crack after some heating cycles.

**Example.** 0.2 mm drills in a board of 2.4 mm (12:1) at a fab that plates 10:1.

**How to check.** Name the fab in the project file:

```toml
[checks."LAY-37"]
fab = "pcbway"
```

The limits are then those of the fab's page for the number of copper layers and the weight of the copper, as read on 1 Jan 2027. A number set beside `fab` takes the place of the fab's limit, and `fab = "own"` uses such numbers alone. Without `fab` the check is not run. Each kind is one finding, with the count and the place farthest below the limit. A limit that the page does not state is not compared.

| `fab` | Track / gap | Via: hole, ring | Pin: hole, ring | Slot: plated, bare | Depth | Mask web | Tool radius: edge, opening |
|---|---|---|---|---|---|---|---|
| [`jlcpcb`](https://jlcpcb.com/capabilities/pcb-capabilities), 1 or 2 layers, 1 oz | 0.10 / 0.10 mm | 0.15, 0.05 mm | 0.15, 0.18 mm | 0.5, 1.0 mm | | 0.10 mm | |
| `jlcpcb`, more layers, 1 oz | 0.09 / 0.09 mm | 0.15, 0.05 mm | 0.15, 0.15 mm | 0.35, 1.0 mm | | 0.10 mm | |
| [`pcbway`](https://www.pcbway.com/capabilities.html), standard service, 18 µm outside | 0.1016 / 0.127 mm | 0.2, 0.127 mm | 0.2, 0.254 mm | 0.5, 0.8 mm | 8 | 0.1016 mm | |
| [`oshpark`](https://docs.oshpark.com/services/two-layer/), 2 layers | 0.1524 / 0.1524 mm | 0.254, 0.127 mm | 0.254, 0.127 mm | 0.508, 0.508 mm | | 0.1016 mm | 0.86, 0.505 mm |
| [`oshpark`](https://docs.oshpark.com/services/four-layer/), 4 layers | 0.127 / 0.127 mm | 0.254, 0.1016 mm | 0.254, 0.1016 mm | 0.508, 0.508 mm | | 0.1016 mm | 0.86, 0.505 mm |
| `oshpark`, 6 layers | 0.127 / 0.127 mm | 0.2032, 0.1016 mm | 0.2032, 0.1016 mm | 0.508, 0.508 mm | | 0.1016 mm | 0.86, 0.505 mm |
| `eurocircuits`, class 9E | 0.09 / 0.09 mm | 0.10, 0.10 mm | 0.10, 0.10 mm | | 8 | | |
| `eurocircuits-pool`, class 6C | 0.15 / 0.15 mm | 0.25, 0.125 mm | 0.25, 0.125 mm | | 8 | | |
| [`aisler`](https://community.aisler.net/t/2-layer-1-6mm-35-m-enig-design-rules/3732), 2 or 4 layers, 35 µm, ENIG | 0.125 / 0.125 mm | 0.25, 0.1 mm | 0.5, 0.2 mm | 0.7, 0.8 mm | | 0.1 mm | |
| [`aisler-hasl`](https://community.aisler.net/t/2-layer-1-6-mm-35-m-hasl-design-rules/3735), 2 layers, 35 µm | 0.2 / 0.15 mm | 0.3, 0.2 mm | 0.45, 0.175 mm | 0.7, 0.8 mm | | 0.1 mm | |

Thicker copper has coarser limits at JLCPCB and PCBWay. The thickness comes from the stackup of the board file; where it states none, the limits of the thinnest copper hold, which ask the least. Copper thicker than the page has is not compared. Eurocircuits counts the ring and the depth from the drill, which is 0.1 mm wider than the finished hole. JLCPCB drills 0.1 mm in boards up to 1 mm and makes 0.0762 mm tracks and gaps between the balls of a BGA.

Left out: copper that touches, pads of a net tie, copper without a net, the holes of microvias, the depth of blind and buried vias, pads with a shape per layer, and the ring of a castellated pad or of a pad as small as its hole. A web counts between openings of different nets, and a via has an opening only where the file says that it is not tented. Openings that run into each other have no web, and neither have two pads of a footprint that allows bridges in the solder mask. Zones count by their fill.

A corner drawn sharper than the tool is a warning: the board is made, and the corner comes out rounder than drawn.

**Fix.** Widen the feature, or choose a fab or a service class that makes it.

**References.** IPC-2221, *Generic Standard on Printed Board Design*; IPC-6012, *Qualification and Performance Specification for Rigid Printed Boards*; the pages of the fabs in the table; Eurocircuits, *PCB classification*, table of 7 May 2024.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."LAY-37"]`, or for one run with `--set LAY-37.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `LAY-37.fab` | `own` | the fab whose limits hold; own: only the limits set below |
| `LAY-37.track` | 0 mm | narrowest track; 0 takes the fab's limit, as in each line below |
| `LAY-37.gap` | 0 mm | narrowest gap between copper of two nets |
| `LAY-37.drill` | 0 mm | smallest finished round hole |
| `LAY-37.ring` | 0 mm | narrowest copper around a plated hole, by the drawn pad and its finished hole |
| `LAY-37.aspect` | 0 | deepest plated through hole, as the thickness of the board over the finished width of the hole |
| `LAY-37.web` | 0 mm | narrowest solder mask between two openings |
| `LAY-37.corner` | 0 mm | smallest radius of an inner corner of the board's edge or of an opening in it |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only LAY-37` reports on it.

### `lay-37_below_the_limits`

<div class="berc-sheet" markdown>
![The test schematic lay-37_below_the_limits](../../assets/schematics/lay-37_below_the_limits.svg#only-light){ width="1528" }
![The test schematic lay-37_below_the_limits](../../assets/schematics/lay-37_below_the_limits-dark.svg#only-dark){ width="1528" }
</div>

```text
  error      LAY-37 #7g2    1 copper ring below the width of 0.127 mm that PCBWay makes; the least is 0.1 mm, a via of /GND at x 125 y 118
                            board lay-37_below_the_limits
                            related: net /GND
                            limit = 0.127 mm (vendor PCBWay, https://www.pcbway.com/capabilities.html)
                            worst = 0.1 mm (pcb lay-37_below_the_limits.kicad_pcb)
                            fix: a larger pad or a smaller hole
                            input in1:5d6beeed4bce1d2f
  error      LAY-37 #pfb    1 track piece below the width of 0.1016 mm that PCBWay makes; the least is 0.09 mm, on F.Cu of /SIG_A at x 110 y 110
                            board lay-37_below_the_limits
                            related: net /SIG_A
                            limit = 0.1016 mm (vendor PCBWay, https://www.pcbway.com/capabilities.html)
                            worst = 0.09 mm (pcb lay-37_below_the_limits.kicad_pcb)
                            fix: widen the track, or take a fab or a service that makes it
                            input in1:7446206e87d8605e
  error      LAY-37 #ms1    1 web of solder mask below the width of 0.1016 mm that PCBWay makes; the least is 0.04 mm, on the top (J4) at x 130 y 121.5
                            board lay-37_below_the_limits
                            related: part J4
                            limit = 0.1016 mm (vendor PCBWay, https://www.pcbway.com/capabilities.html)
                            worst = 0.04 mm (pcb lay-37_below_the_limits.kicad_pcb)
                            fix: smaller openings in the mask or pads farther apart; where no web is wanted, one opening over both
                            input in1:317c59b4da967449
  error      LAY-37 #hms    1 gap between two nets below the width of 0.127 mm that PCBWay makes; the least is 0.1 mm, on F.Cu of /SIG_A and /SIG_B at x 112.32 y 110.11
                            board lay-37_below_the_limits
                            related: net /SIG_A, net /SIG_B
                            limit = 0.127 mm (vendor PCBWay, https://www.pcbway.com/capabilities.html)
                            worst = 0.1 mm (pcb lay-37_below_the_limits.kicad_pcb)
                            fix: move the copper apart, or take a fab or a service that makes the gap
                            input in1:19bdeb8edd9c96fe
  error      LAY-37 #bex    2 slots below the width of 0.5 mm that PCBWay makes; the least is 0.4 mm, a plated hole of /GND (J3) at x 115 y 123
                            board lay-37_below_the_limits
                            related: net /GND, part J3
                            limit = 0.5 mm (vendor PCBWay, https://www.pcbway.com/capabilities.html)
                            worst = 0.4 mm (pcb lay-37_below_the_limits.kicad_pcb)
                            fix: widen the slot, or ask the fab how it makes this one
                            input in1:b952a20305e4ede6
  error      LAY-37 #5bq    1 hole below the diameter of 0.2 mm that PCBWay makes; the least is 0.15 mm, a via of /GND at x 120 y 118
                            board lay-37_below_the_limits
                            related: net /GND
                            limit = 0.2 mm (vendor PCBWay, https://www.pcbway.com/capabilities.html)
                            worst = 0.15 mm (pcb lay-37_below_the_limits.kicad_pcb)
                            fix: a wider hole, with a pad that keeps its ring around it
                            input in1:099f0b0532085802
  error      LAY-37 #xtx    2 holes deeper than the depth of 8 times the width that PCBWay makes; the deepest is 16 times the width, a via of /GND at x 120 y 118
                            board lay-37_below_the_limits
                            related: net /GND
                            limit = 8 times the width (vendor PCBWay, https://www.pcbway.com/capabilities.html)
                            worst = 16 times the width (pcb lay-37_below_the_limits.kicad_pcb)
                            board thickness = 2.4 mm (pcb lay-37_below_the_limits.kicad_pcb)
                            fix: a wider hole or a thinner board
                            input in1:3699f871dbc775d5
  warning    LAY-37 #za7    2 inner corners of the edge below the radius of 0.5 mm that the project file asks for; the least is no radius, at the rim of the board at x 118 y 103
                            board lay-37_below_the_limits
                            limit = 0.5 mm (project lay-37_below_the_limits.berc.toml checks.LAY-37.corner)
                            worst = no radius (pcb lay-37_below_the_limits.kicad_pcb)
                            fix: draw the radius of the tool into the corner, and see that what goes in there clears it; or widen the corner with a round relief
                            input in1:bdeddd4269e244d4
```

<!-- berc:generated-end -->
