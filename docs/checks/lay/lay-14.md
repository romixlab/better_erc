# `LAY-14` Creepage or clearance too small across high voltage

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-done">●</span> done | hard, depends on TOOL-3, CFG-2 |

**Data it needs:** graph, part classes, rails, signal following, layout, board pads, board nets, board copper, board fills, board outline.

<!-- berc:facts-end -->

**Looks at.** The pads, tracks, vias and zone fills on every copper layer, the cutouts and unplated holes of the board, its stackup, the nets on each side of the isolation barriers, and the voltage of the nets.

**What it catches.** Copper on two sides of an isolation barrier (digital isolator, optocoupler, isolated DC-DC) that is too close along the surface or inside the board, and two nets that are closer than the voltage between them allows.

**Why it matters.** An isolated interface is only as isolated as its narrowest copper gap. A ground pour that creeps under an isolator, a via placed in the barrier, or a trace routed across it reduces the creepage to whatever the layout left, and the board fails its hipot test or, worse, passes it new and fails in a dirty, humid installation. The barrier is also a safety feature on mains- or high-voltage-connected products.

**Example.** An isolated CAN interface with a digital isolator whose wide-body package is specified with about 8 mm creepage pin to pin: a ground via of the bus side placed under the package, 1.5 mm from a logic-side pad, reduces the board's creepage to 1.5 mm, whatever the isolator is rated for.

**How to check.** Three distances are measured. The parts with a barrier inside tell which grounds are kept apart, and every net follows the parts it is on to one side.

- **Along the surface of a barrier, an error.** Set the distance that the standard of the application asks for, in mm, as `distance` under `[checks."LAY-14"]`: it depends on the working voltage, the kind of insulation, the pollution degree, the altitude and the material group. Without it this part is not judged, and a note says so on a board with a barrier. The closest copper of the two sides is measured on the top and on the bottom. Where a cutout or an unplated hole lies between two pieces of copper, the way goes round its corners. A slot narrower than `slot` does not count, at whatever angle the way crosses it, and the way goes straight across it. For a `distance` below 3 mm a slot counts from a third of it, where that is less than `slot`. Where too many holes and cutouts lie between two pieces of copper to find the way round them, a note names their nets. A part across the barrier with narrower pads gets its own finding, and the copper between its pads is then left out of the other one.
- **Inside a barrier, a candidate.** The copper of the two sides is measured on each inner layer and from layer to layer. IEC 62368-1 asks for at least 0.4 mm of supplementary or reinforced insulation between two layers, and for basic insulation it asks for no thickness. So what is closer than that is a candidate. With `inner_distance` set it is an error. On one inner layer the standard may ask for more than 0.4 mm, by the voltage.
- **Between two nets by their voltage, a warning.** Two nets with more than `from_volts` between them are held to Table 6-1 of IPC-2221B, on every layer and from layer to layer. Up to 30 V the table asks for so little that the rules of the board's maker already keep it. The voltage between two nets is the largest that their ranges allow. Grounds have 0 V, rails the voltage that the project file, a regulator or the name gives, and a net on a pin of a microcontroller stays below the supply of that pin.

The table asks for this much, in mm:

| Voltage | Inside the board, and layer to layer (B1) | Outside under solder mask (B4) | Two bare pads (A6) | Two pads under conformal coating (A7) |
|---|---|---|---|---|
| to 50 V | 0.1 | 0.13 | 0.4 | 0.13 |
| to 100 V | 0.1 | 0.13 | 0.5 | 0.13 |
| to 250 V | 0.2 | 0.4 | 0.8 | 0.4 |
| to 300 V | 0.2 | 0.4 | 0.8 | 0.8 |
| to 500 V | 0.25 | 0.8 | 1.5 | 0.8 |
| each volt above | 0.0025 | 0.00305 | 0.00305 | 0.00305 |

Revision C of the standard asks for more under solder mask. Set `factor` to hold the board to larger distances. A pair of copper with only one bare pad is measured as under solder mask. The pads of one part are not compared with each other, because the part sets their distance.

**A net without a known voltage.** A relay contact, a fuse or a terminal block is rated for a voltage, and its nets stay below it. They also stay below the rating of a capacitor to ground on them. When no net of such a part has a known voltage and copper is closer than the table asks at that rating, the part is a candidate. State the voltage under `[nets]` in the project file: the nets are then judged by it.

**Left out.** Two nets on different sides of a barrier are not compared by voltage. A zone without a fill, or with one that lies over copper of another net, is no finding: a note names it, and with `distance` also when its outline comes too close across a barrier. Fill the zones and save the board to have them measured. Without the thickness of each layer in the stackup the distance from layer to layer is not judged, and a note says so. Inside the board and between nets by voltage, a pair with a cutout between them is left out. So is a pad whose copper cannot be measured, such as a custom pad drawn with arcs.

**Fix.** A copper keep-out across the full barrier on all layers, a slot under the part where creepage is short, parts with the right package rating; the required distances from the applicable safety standard. Between two nets: a clearance rule in the board for the net with the high voltage.

**References.** IPC-2221B, *Generic Standard on Printed Board Design*, section 6.3 and Table 6-1, as shown in [Altium's guide to the table](https://resources.altium.com/p/using-an-ipc-2221-calculator-for-high-voltage-design); IEC 62368-1:2014, G.13.4 (one inner layer), G.13.5 (between layers) and Table O.1 (the width from which a slot counts: 0.25, 1.0 and 1.5 mm at pollution degree 1, 2 and 3, and at most a third of a required clearance below 3 mm); KiCad PCB "Rule areas (keepouts)".

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."LAY-14"]`, or for one run with `--set LAY-14.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `LAY-14.distance` | 8 mm | the distance the standard of the application asks for along the surface between the two sides of an isolation barrier, for its voltage, insulation, pollution degree and material group; the surface is judged only when it is set |
| `LAY-14.slot` | 1 mm | the width from which a slot makes the way along the surface longer, by the pollution degree: 0.25 at 1, 1 at 2, 1.5 at 3; at most a third of a `distance` below 3 |
| `LAY-14.inner_distance` | 0.4 mm | the distance between the two sides of an isolation barrier inside the board, on one inner layer and from layer to layer; candidates with the default, errors when it is set |
| `LAY-14.from_volts` | 30 V | two nets are held to the distances of IPC-2221 when more than this lies between them |
| `LAY-14.factor` | 1 | the distances of IPC-2221 are multiplied by this |
| `LAY-14.coating` | `none` | whether the assembled board gets a conformal coating, which allows shorter distances between pads |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only LAY-14` reports on it.

### `lay-14_barrier_distance`

<div class="berc-sheet" markdown>
![The test schematic lay-14_barrier_distance](../../assets/schematics/lay-14_barrier_distance.svg#only-light){ width="1658" }
![The test schematic lay-14_barrier_distance](../../assets/schematics/lay-14_barrier_distance-dark.svg#only-dark){ width="1658" }
</div>

```text
  error      LAY-14 #sjw    copper on the /GND side and on the /GND_ISO side of the barrier is 1.4 mm apart on the top, and 6 mm is required: a track of /LINK and the zone of /GND, at x 162 y 146.45
                            net /GND, net /GND_ISO
                            related: net /LINK
                            measured = 1.4 mm (pcb lay-14_barrier_distance.kicad_pcb)
                            required = 6 mm (project lay-14_barrier_distance.berc.toml checks.LAY-14.distance)
                            fix: keep a strip of the required width free of copper on all layers along the whole barrier
  error      LAY-14 #gkz    the pads of C1 between /GND and /GND_ISO are 3.4 mm apart on the top, and 6 mm is required: pad C1.1 on /GND and pad C1.2 on /GND_ISO
                            part C1
                            related: net /GND, net /GND_ISO, pin C1.1, pin C1.2
                            measured = 3.4 mm (pcb lay-14_barrier_distance.kicad_pcb)
                            required = 6 mm (project lay-14_barrier_distance.berc.toml checks.LAY-14.distance)
                            fix: a package with a wider body, or a slot in the board between its two rows of pads
```

### `lay-14_barrier_inside`

<div class="berc-sheet" markdown>
![The test schematic lay-14_barrier_inside](../../assets/schematics/lay-14_barrier_inside.svg#only-light){ width="834" }
![The test schematic lay-14_barrier_inside](../../assets/schematics/lay-14_barrier_inside-dark.svg#only-dark){ width="834" }
</div>

```text
  error      LAY-14 #khh    inside the board copper on the /GND side and on the /GND_ISO side of the barrier is 0.2 mm apart from the top to inner layer 1, and 0.4 mm is the least that IEC 62368-1 asks of reinforced insulation between two layers: a track of /GND_ISO and the zone of /GND, at x 129 y 120
                            net /GND, net /GND_ISO
                            measured = 0.2 mm (pcb lay-14_barrier_inside.kicad_pcb)
                            required = 0.4 mm (derived LAY-14 default)
                            fix: keep a strip along the whole barrier free of copper on all layers
```

### `lay-14_voltage_distance`

<div class="berc-sheet" markdown>
![The test schematic lay-14_voltage_distance](../../assets/schematics/lay-14_voltage_distance.svg#only-light){ width="831" }
![The test schematic lay-14_voltage_distance](../../assets/schematics/lay-14_voltage_distance-dark.svg#only-dark){ width="831" }
</div>

```text
  warning    LAY-14 #cb6    copper of /GND and of /HV is 0.08 mm apart from the top to inner layer 1, and IPC-2221 asks for 0.1 mm at 48 V: a track of /GND and the zone of /HV, at x 135 y 120
                            net /GND, net /HV
                            /GND = 0 V (derived ground)
                            /HV = 48 V (project lay-14_voltage_distance.berc.toml nets."/HV".voltage)
                            measured = 0.08 mm (pcb lay-14_voltage_distance.kicad_pcb)
                            required = 0.1 mm (derived IPC-2221B Table 6-1 B1)
                            fix: more distance between the two nets, as a clearance rule of the board for the high-voltage net
  warning    LAY-14 #hrr    copper of /LOGIC and of /HV is 0.1 mm apart on the top, and IPC-2221 asks for 0.13 mm at 44.7 V: a track of /LOGIC and a track of /HV, at x 114 y 112.5
                            net /HV, net /LOGIC
                            /LOGIC = 3.3 V (project lay-14_voltage_distance.berc.toml nets."/LOGIC".voltage)
                            /HV = 48 V (project lay-14_voltage_distance.berc.toml nets."/HV".voltage)
                            measured = 0.1 mm (pcb lay-14_voltage_distance.kicad_pcb)
                            required = 0.13 mm (derived IPC-2221B Table 6-1 B4)
                            fix: more distance between the two nets, as a clearance rule of the board for the high-voltage net
  error      LAY-14 #95c    K1 is rated for up to 125 V and nothing states the voltage of its nets; copper of /LINE and of /GND is 0.15 mm apart on inner layer 2, and IPC-2221 asks for 0.2 mm at 125 V: a track of /LINE and a track of /GND, at x 109 y 129.83
                            part K1
                            related: net /GND, net /LINE
                            contact_switch_voltage = 125 V (partdb builtin:omron/g5le.toml G5LE 5 V)
                            /GND = 0 V (derived ground)
                            measured = 0.15 mm (pcb lay-14_voltage_distance.kicad_pcb)
                            required = 0.2 mm (derived IPC-2221B Table 6-1 B1)
                            fix: state the voltage of the net under `[nets]` in the project file, and keep the distance it needs
```

<!-- berc:generated-end -->
