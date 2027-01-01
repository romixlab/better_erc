# `LAY-12` Big through-hole pad in a plane without thermal relief

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | mid, depends on TOOL-3 |

**Data it needs:** graph, part classes, layout, board pads, board nets, board fills, board drills.

<!-- berc:facts-end -->

**Looks at.** Plated holes with their nets and drill sizes, the zones over them, and the zone connection set on the pad, its footprint or the zone. For the spokes, the fills as they are, the copper thickness of the stackup and the currents in the project file.

**What it catches.** Through-hole pads with a big drill (connector pins, screw terminals, power THT parts) connected solidly to a copper plane on one or more layers. Also holes with thermal relief whose spokes are too many on all layers together, and pins whose spokes are too thin for their current.

**Why it matters.** The plane draws heat out of the joint faster than the iron or the wave can put it in: the solder does not wet the barrel, the joint is cold or needs so much heat that the part or the board is damaged. Thermal spokes limit the heat flow while keeping the electrical connection.

Each layer with a plane adds its own spokes, so a hole through a board with many planes can lose as much heat as one that is joined solidly. Spokes that are too thin for the current of the pin get hot.

**Example.** The ground pins of a DB-9 connector connect solidly to the plane: soldering them by hand is hard, and thermal relief on those pins fixes it.

**How to check.** Each plated hole of at least `drill` on a fitted part: on every copper layer, take the copper of the zones over the pad's centre. A zone counts by its fill. One whose fill is missing or lies over copper of another net (an old fill) counts by its outline, the one of the highest priority, and a note names it. It counts when it is on the pad's net, the piece of copper there has an area of at least `plane`, and the connection in effect is solid: the pad's own setting, else the footprint's, else the zone's. One finding for each part lists the pads, the net and the number of layers. Teardrops, press-fit pins, castellated edges, mounting holes and test points are left out, and so are thinner holes (thin leads, shell tabs, thermal vias). The 0.8 mm of `drill` and the 200 mm² of `plane` are chosen values. A board file without the settings of its zones still has their fills: there the connection is solid when the fill covers more than half of every line around the pad.

**The spokes of one hole together.** For the same holes, without a solid connection in the settings, the width of the spokes is measured in the fills: lines are laid around the pad at distances up to 0.95 mm, and the one that crosses the least copper of the fill gives the width. The widths on all layers with a plane are added, each times the thickness of its copper. IPC-2222 allows 4.0 mm in all for copper of 35 µm (1 oz) and 2.0 mm for 70 µm (2 oz). More than that on two or more layers is a warning. The measure is good to about 20 µm for each spoke, so the check leaves a margin of 5 %.

**The current of the spokes.** The check lists a through-hole pin as a candidate when its copper is rated for less than its current. The current must follow from the project file: `current` of the net at the output or the input of a linear regulator, at a part in series with the supply, or at the connector that alone brings the net its power. All spokes and tracks at the pads of that part on the net count, on all layers, each by the charts of IPC-2221 at a rise of `rise`. The charts are made for long tracks, and a short spoke is cooled by the plane and the pad at its ends. It carries more than they say, so this is never a warning. Ground pins are left out, as no current is stated for them, and so is a pin with a pad that is joined solidly.

Both look at current fills only. Where the stackup does not state the thickness of the copper, `copper` is assumed.

**Fix.** Thermal relief on through-hole pads: `Reliefs for PTH` as the zone's pad connection keeps SMD pads solid. Solid connection only for high-current or RF pads where it is needed, with the extra soldering effort planned. For spokes that are too wide in total: fewer or narrower ones, or no connection to planes that the pin does not need. For spokes that are too thin: wider or more of them.

**References.** Wikipedia, Thermal relief ([en.wikipedia.org/wiki/Thermal_relief](https://en.wikipedia.org/wiki/Thermal_relief)); KiCad PCB "Working with zones"; IPC-2222 (February 1998), section 9.1.2, *Thermal Relief in Conductor Planes*; IPC-2221, the charts of current against conductor width.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."LAY-12"]`, or for one run with `--set LAY-12.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `LAY-12.drill` | 0.8 mm | hole width from which a through-hole pad counts as big; below it are thin leads, shell tabs and thermal vias |
| `LAY-12.plane` | 200 mm² | area of one piece of a zone's copper from which it counts as a plane that draws the heat away |
| `LAY-12.webs` | 4 mm | the most width that the spokes of one hole may have on all layers together, in copper of 35 µm; half of it in copper of 70 µm |
| `LAY-12.copper` | 35 µm | the thickness of the copper where the board's stackup does not state it |
| `LAY-12.rise` | 20 °C | how much the spokes of a pin may warm up by the charts of IPC-2221 at its current |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only LAY-12` reports on it.

### `lay-12_filled_planes`

<div class="berc-sheet" markdown>
![The test schematic lay-12_filled_planes](../../assets/schematics/lay-12_filled_planes.svg#only-light){ width="1394" }
![The test schematic lay-12_filled_planes](../../assets/schematics/lay-12_filled_planes-dark.svg#only-dark){ width="1394" }
</div>

```text
  warning    LAY-12 #0rq    J1 joins planes without thermal relief: pad 2 into /GND on 1 layer
                            part J1
                            related: net /GND, pin J1.2
                            solid connection = set by the zone (pcb lay-12_filled_planes.kicad_pcb)
                            plane = from 200 mm² (derived LAY-12 default)
                            fix: thermal relief on through-hole pads: the zone's pad connection `Reliefs for PTH`, or the pad's own setting; keep a solid joint only where the current needs it
```

### `lay-12_solid_pads`

<div class="berc-sheet" markdown>
![The test schematic lay-12_solid_pads](../../assets/schematics/lay-12_solid_pads.svg#only-light){ width="1394" }
![The test schematic lay-12_solid_pads](../../assets/schematics/lay-12_solid_pads-dark.svg#only-dark){ width="1394" }
</div>

```text
  warning    LAY-12 #mkm    J1 joins planes without thermal relief: pad 2 into /GND on 1 layer
                            part J1
                            related: net /GND, pin J1.2
                            solid connection = set by the zone (pcb lay-12_solid_pads.kicad_pcb)
                            plane = from 200 mm² (derived LAY-12 default)
                            fix: thermal relief on through-hole pads: the zone's pad connection `Reliefs for PTH`, or the pad's own setting; keep a solid joint only where the current needs it
  warning    LAY-12 #n9z    J3 joins planes without thermal relief: pad 1 into /VMAIN on 1 layer
                            part J3
                            related: net /VMAIN, pin J3.1
                            solid connection = set by the footprint (pcb lay-12_solid_pads.kicad_pcb)
                            plane = from 200 mm² (derived LAY-12 default)
                            fix: thermal relief on through-hole pads: the zone's pad connection `Reliefs for PTH`, or the pad's own setting; keep a solid joint only where the current needs it
```

### `lay-12_spokes`

<div class="berc-sheet" markdown>
![The test schematic lay-12_spokes](../../assets/schematics/lay-12_spokes.svg#only-light){ width="1307" }
![The test schematic lay-12_spokes](../../assets/schematics/lay-12_spokes-dark.svg#only-dark){ width="1307" }
</div>

```text
  warning    LAY-12 #8qe    J1 has too little thermal relief in total at pad 2: the spokes of pad 2 on 5 layers are as wide as 8 mm of 35 µm copper, more than 4 mm, and draw the heat of the joint away
                            part J1
                            related: net /GND, pin J1.2
                            spokes = 8 mm (pcb lay-12_spokes.kicad_pcb)
                            webs = at most 4 mm in copper of 35 µm (derived LAY-12 default)
                            fix: fewer or narrower spokes on the inner layers, or the pad left out of planes that it does not need; the spokes that stay must carry the current of the pin
  warning    LAY-12 #pem    J5 has too little thermal relief in total at pad 2: the spokes of pad 2 on 5 layers are as wide as 23.2 mm of 35 µm copper, more than 4 mm, and draw the heat of the joint away
                            part J5
                            related: net /GND, pin J5.2
                            spokes = 23.2 mm (pcb lay-12_spokes.kicad_pcb)
                            webs = at most 4 mm in copper of 35 µm (derived LAY-12 default)
                            fix: fewer or narrower spokes on the inner layers, or the pad left out of planes that it does not need; the spokes that stay must carry the current of the pin
  warning    LAY-12 #zay    J4 joins /VMAIN at pad 1 with 4 spokes, the narrowest 0.25 mm wide: by the charts of IPC-2221 all copper there carries 4.74 A at a rise of 20 °C, less than the 8 A of /VMAIN
                            part J4
                            related: net /VMAIN, pin J4.1
                            spokes = 4 at 1 pads (pcb lay-12_spokes.kicad_pcb)
                            rise = 20 °C (derived LAY-12 default)
                            /VMAIN current = 8 A (project lay-12_spokes.berc.toml nets."/VMAIN".current)
                            fix: wider or more spokes, or a solid joint where the soldering allows for it
                            input in1:fa8262cd7a9c666d
```

<!-- berc:generated-end -->
