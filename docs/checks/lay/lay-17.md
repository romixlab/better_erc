# `LAY-17` Decoupling capacitor far from its pin

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | hard, depends on TOOL-3, NET-7 |

**Missing:** rails that `DEC-7` already reports.

**Data it needs:** graph, part classes, rails, values, layout, board pads.

<!-- berc:facts-end -->

**Looks at.** The supply pins and the capacitors of each rail, paired as in [`DEC-7`](../dec/dec-7.md), and where their pads are on the board.

**What it catches.** A supply pin with no decoupling capacitor near it on the board, although the schematic has enough capacitors for the rail: they are centimetres away, or in a row somewhere else.

**Why it matters.** A decoupling capacitor works by providing current with a small loop inductance; every millimetre of track adds inductance and makes the capacitor useless at the frequencies it was meant for. A schematic with a 100 nF on every pin and a layout with all of them in a row at the board edge is the classic result.

**Example.** An MCU with four VDD pins and four 100 nF capacitors placed together 20 mm away near the regulator: at 100 MHz the tracks' inductance dominates and the pins see almost no decoupling; MT-101 asks for the small capacitor "as physically close to the power pins" as possible, with short connections to the ground plane.

**How to check.** On each rail with a capacitor for every supply pin (a rail with fewer is a finding of `DEC-7`), take the distance from each supply pin's pad to the nearest pad of a capacitor on that rail, edge to edge in a straight line, on either side of the board. Any capacitor to ground counts, except polarized ones above `DEC-7.max_decoupling`. A pin farther than `distance` from all of them is reported, one finding for each part and rail. Supply pins of connectors are left out. So is the supply pin of a converter whose capacitor [`LAY-31`](lay-31.md) judges in the same run, so that one capacitor far away is one finding. The other supply pins of the converter stay here.

Where the board file has the tracks, three more things are compared:

- The track from the pin to a capacitor may not be longer than `distance` either. Pours and vias count as no track, as the limit is one of the track alone: a capacitor on the other side of the board is right with a short track to its via. A pin that no copper joins to a capacitor is left to the straight distance.
- The supply should reach the capacitor before the pin. A pin is reported as a suggestion where each capacitor within `distance` gets its supply only over the pad of the pin.
- The track from the ground pad of a capacitor to a ground pour, over a via or not, should be shorter than `ground_via`. Longer ones are listed as one candidate for the board. A board without a ground pour has none.

The 6 mm of `distance` is a quarter of an inch, the longest track that the Microchip data sheet allows. The 2 mm of `ground_via` is a chosen value: the guides only ask for a via as close as possible.

**Fix.** Place the small capacitor next to its pin on the same side, power path through the capacitor pad to the pin, a short via to ground at the capacitor.

**References.** MT-101 (local decoupling placement, Figure 6); Ott chapter 11; Microchip DS60001320, *PIC32MZ EF Family* data sheet, 2.2: same side of the board, at most 6 mm of track, and the supply to the capacitor first, then to the pin; Espressif, *ESP32 Hardware Design Guidelines*, PCB layout: ground vias close to the ground pad of the capacitor.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."LAY-17"]`, or for one run with `--set LAY-17.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `LAY-17.distance` | 6 mm | the farthest the nearest capacitor may be from a supply pin, from pad edge to pad edge, and the longest track between them |
| `LAY-17.ground_via` | 2 mm | the longest track between the ground pad of a capacitor and the ground pour or the via to it |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only LAY-17` reports on it.

### `lay-17_far_capacitor`

<div class="berc-sheet" markdown>
![The test schematic lay-17_far_capacitor](../../assets/schematics/lay-17_far_capacitor.svg#only-light){ width="1129" }
![The test schematic lay-17_far_capacitor](../../assets/schematics/lay-17_far_capacitor-dark.svg#only-dark){ width="1129" }
</div>

```text
  warning    LAY-17 #zn3    no decoupling capacitor on /+3V3 close to U1: U1.5 is 7.72 mm from C1, the nearest capacitor
                            net /+3V3, part U1
                            related: part C1, pin U1.5
                            distance = at most 6 mm (derived LAY-17 default)
                            positions = pad edge to pad edge (pcb lay-17_far_capacitor.kicad_pcb)
                            fix: move a small capacitor of the rail next to the pin, on the same side of the board, with a short via to ground
```

### `lay-17_tracks`

<div class="berc-sheet" markdown>
![The test schematic lay-17_tracks](../../assets/schematics/lay-17_tracks.svg#only-light){ width="2847" }
![The test schematic lay-17_tracks](../../assets/schematics/lay-17_tracks-dark.svg#only-dark){ width="2847" }
</div>

```text
  warning    LAY-17 #v1v    no decoupling capacitor on /+3V3 close to U1: U1.1 is 32.4 mm of track from C5, the nearest capacitor
                            net /+3V3, part U1
                            related: part C5, pin U1.1
                            distance = at most 6 mm (derived LAY-17 default)
                            positions = pad edge to pad edge, along the track where it says so (pcb lay-17_tracks.kicad_pcb)
                            fix: move a small capacitor of the rail next to the pin, on the same side of the board, with a short via to ground
  suggestion LAY-17 #44q    the track of /+3V3 reaches U3 before its decoupling capacitor: C3 behind U3.1
                            net /+3V3, pin U3.1
                            related: part C3, part U3
                            order = along the tracks (pcb lay-17_tracks.kicad_pcb)
                            fix: run the supply to the pad of the capacitor first and from there to the pin
  warning    LAY-17 #kw3    decoupling capacitors with a long track from the ground pad to the ground pour or the via to it: C4 5.3 mm
                            part C4
                            ground_via = at most 2 mm (derived LAY-17 default)
                            track = from the edge of the pad (pcb lay-17_tracks.kicad_pcb)
                            fix: put a via to ground beside the ground pad of each of them
```

LAY-17 also fires on the test schematics of other checks: `lay-16_narrow_supply_tracks`, `lay-25_two_outputs`, `lay-27_quad_spi`.

<!-- berc:generated-end -->
