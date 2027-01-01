# `LAY-18` No keep-out under the antenna or around the crystal

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress | hard, depends on TOOL-3 |

**Missing:** the antenna area of radio modules.

**Data it needs:** graph, part classes, rails, layout, board pads, board nets, board copper, board fills.

<!-- berc:facts-end -->

**Looks at.** Crystals and antennas on the board, the tracks, vias, pads, zones and rule areas under and beside them, and the way from each crystal to its chip.

**What it catches.** Copper, tracks or parts under a PCB or chip antenna, signals routed under or next to a crystal, and a crystal far from its chip or joined to it over vias.

**Why it matters.** Copper near an antenna detunes it and takes most of the range. A crystal is a high-impedance, low-level oscillator: fast signals near it couple into the oscillation (jitter, frequency shift, or failure to start), and the crystal's own pins radiate if the loop is large.

**Example.** An ESP32 module with its PCB antenna over the base board's ground pour: range drops by a large factor. Espressif recommends placing the antenna outside the base board or cutting the board away under it, and a clearance of at least 15 mm in all directions inside the housing; for the crystal, a gap of at least 2.7 mm to the chip's clock pin and no signal traces under it.

**How to check.** For each crystal, take the outline around its pads and go through the copper layers from its own side: a track of another signal under the outline or within `crystal_clearance` of it is a finding, down to the first layer with a ground pour under the crystal. A via of another signal counts as a track does. The line behind a resistor at the crystal is its own, no other signal. The same holds for a track or a via under one of its load capacitors, the capacitors from a net of the crystal to ground; one beside them is not reported. A crystal farther than `pin_distance` from the pins of its oscillator is a finding, from pad edge to pad edge in a straight line, and so is a line between the two that goes through a via, over a series resistor too. All that is wrong at one crystal is one finding. For each antenna, a zone with copper at its middle, or a track or pad of another net under it, on any layer, is a finding. Zones count by their fill, and one without a fill, or with one that lies over copper of another net, by its outline, where no rule area keeps copper pour out. Patch antennas, which need a ground plane, and antennas soldered to a single pad are left out. The antenna area of a radio module is not known, so modules need a look by eye. The 0.25 mm of `crystal_clearance` is a chosen value; the 12 mm of `pin_distance` is the limit of the Microchip data sheet, half an inch.

**Fix.** Keep-out rule areas on all layers under the antenna; a ground guard ring around the crystal and its capacitors, nothing routed under them. The crystal beside its pins, on the side of the chip.

**References.** ESP32 HW guide "PCB Layout Design", sections "Crystal", "RF" and "General Principles of PCB Layout for Modules"; AN2867 §7.1 (PCB design guidelines: guard ring, dedicated ground under the oscillator, no signals near it); Microchip DS60001320, *PIC32MZ EF Family* data sheet, 2.7: crystal on the side of the chip, at most 12 mm from its pins; ESP32 HW guide, "Crystal": no vias in the clock lines.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."LAY-18"]`, or for one run with `--set LAY-18.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `LAY-18.crystal_clearance` | 0.25 mm | how close to a crystal, from the edge of its pads, another signal may run with no ground between them |
| `LAY-18.pin_distance` | 12 mm | the farthest a crystal may be from the pins of its oscillator, from pad edge to pad edge |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only LAY-18` reports on it.

### `lay-18_keepouts`

<div class="berc-sheet" markdown>
![The test schematic lay-18_keepouts](../../assets/schematics/lay-18_keepouts.svg#only-light){ width="1111" }
![The test schematic lay-18_keepouts](../../assets/schematics/lay-18_keepouts-dark.svg#only-dark){ width="1111" }
</div>

```text
  suggestion LAY-18 #c1m    copper under the antenna AE1: the zone of /GND on B.Cu
                            part AE1
                            related: net /GND
                            copper = the zone of /GND on B.Cu (pcb lay-18_keepouts.kicad_pcb)
                            fix: a rule area under the antenna, on every copper layer, that keeps out pours, tracks and pads, as large as the antenna's datasheet asks for
  suggestion LAY-18 #hfb    signals run under or beside the crystal Y1 with no ground between: /SIG on F.Cu
                            part Y1
                            related: net /SIG
                            signals = 1 (pcb lay-18_keepouts.kicad_pcb)
                            crystal_clearance = 0.25 mm (derived LAY-18 default)
                            fix: route the signals around the crystal and its load capacitors, with a ground pour under them on the next layer
  suggestion LAY-18 #s6r    signals run under or beside the crystal Y2 with no ground between: /SIG on B.Cu
                            part Y2
                            related: net /SIG
                            signals = 1 (pcb lay-18_keepouts.kicad_pcb)
                            crystal_clearance = 0.25 mm (derived LAY-18 default)
                            fix: route the signals around the crystal and its load capacitors, with a ground pour under them on the next layer
```

### `lay-18_load_capacitors`

<div class="berc-sheet" markdown>
![The test schematic lay-18_load_capacitors](../../assets/schematics/lay-18_load_capacitors.svg#only-light){ width="1385" }
![The test schematic lay-18_load_capacitors](../../assets/schematics/lay-18_load_capacitors-dark.svg#only-dark){ width="1385" }
</div>

```text
  suggestion LAY-18 #915    signals run under C1, a load capacitor of the crystal Y1, with no ground between: /SIG on F.Cu
                            part Y1
                            related: net /SIG, part C1
                            signals = 1 (pcb lay-18_load_capacitors.kicad_pcb)
                            crystal_clearance = 0.25 mm (derived LAY-18 default)
                            fix: route the signals around the crystal and its load capacitors, with a ground pour under them on the next layer
```

### `lay-18_way_to_chip`

<div class="berc-sheet" markdown>
![The test schematic lay-18_way_to_chip](../../assets/schematics/lay-18_way_to_chip.svg#only-light){ width="2389" }
![The test schematic lay-18_way_to_chip](../../assets/schematics/lay-18_way_to_chip-dark.svg#only-dark){ width="2389" }
</div>

```text
  suggestion LAY-18 #52b    the crystal Y1 is 20 mm from U1.4 and 20 mm from U1.3
                            part Y1
                            related: net /XTAL1_IN, net /XTAL1_OUT, pin U1.3, pin U1.4
                            distance = 20 mm (pcb lay-18_way_to_chip.kicad_pcb)
                            pin_distance = 12 mm (derived LAY-18 default)
                            fix: move the crystal beside the pins of its oscillator
  suggestion LAY-18 #8n9    the lines between the crystal Y2 and its chip go through vias: /XTAL2_OUT and /XTAL2_IN
                            part Y2
                            related: net /XTAL2_IN, net /XTAL2_OUT, pin U2.3, pin U2.4
                            fix: keep the crystal, its lines and the chip on one side of the board, with no via between them
  suggestion LAY-18 #je9    signals run under or beside the crystal Y3 with no ground between: a via of /SIG on F.Cu and In1.Cu
                            part Y3
                            related: net /SIG
                            signals = 1 (pcb lay-18_way_to_chip.kicad_pcb)
                            crystal_clearance = 0.25 mm (derived LAY-18 default)
                            fix: route the signals around the crystal and its load capacitors, with a ground pour under them on the next layer
```

<!-- berc:generated-end -->
