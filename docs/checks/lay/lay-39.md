# `LAY-39` Connector faces into the board

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-in-progress">◐</span> in progress | hard, depends on TOOL-3 |

**Missing:** the opening from the part data or the 3D model, for a footprint that does not mark the edge of the board; the distance that a plug needs, from the part data.

**Data it needs:** graph, part classes, layout, board positions, board pads, board outline.

<!-- berc:facts-end -->

**Looks at.** The connectors that a cable or a plug goes into, the way their opening points, and the edge of the board with its cutouts.

**What it catches.** A connector whose opening points into the board. A connector that sits too far from the edge for its plug is listed as a candidate.

**Why it matters.** The cable cannot be plugged in. Nothing but the shape of the part shows it before the boards are there.

**Example.** A USB-C socket is turned by 180°.

**How to check.** The way a connector opens comes from `opening` in its table under `[connectors]` in the [project file](../../project-file.md), else from the footprint: many library footprints mark the edge of the board with the text "PCB Edge" and a line. Look from the connector that way: the board has to end at that line, or at the front of the body where the project file states the opening. The body is the outline on the fab layer, else the courtyard, which gives no exact front. A footprint with neither is left out with a note. An error needs more than `reach` of board in front of the connector and less board behind it than in front. Any other connector with more than `slack` of board in front is a candidate, and so is a card socket, as a card may go in over the board. A text without a line, like a courtyard, gives no exact edge, so only a turned connector is reported there. An opening in the board narrower than `reach` is no certain edge: the plug does not fit in a slot, but a milled gap may end the board. A connector that faces into the board only past such an opening, or has one close behind it, is a candidate. The 1 mm of `slack` and the 5 mm of `reach` are chosen values: the distance a plug needs is in the connector's datasheet. A note names the connectors with a side entry by their footprint's name and no known opening.

**Fix.** Turn the connector, or move it to the edge.

**References.** The mating drawing in the datasheet of the connector.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."LAY-39"]`, or for one run with `--set LAY-39.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `LAY-39.slack` | 1 mm | how far the board may go on in front of a connector before it is listed |
| `LAY-39.reach` | 5 mm | how far the board goes on in front of a connector that is turned the wrong way, at least |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only LAY-39` reports on it.

### `lay-39_connector_facing`

<div class="berc-sheet" markdown>
![The test schematic lay-39_connector_facing](../../assets/schematics/lay-39_connector_facing.svg#only-light){ width="2126" }
![The test schematic lay-39_connector_facing](../../assets/schematics/lay-39_connector_facing-dark.svg#only-dark){ width="2126" }
</div>

```text
  error      LAY-39 #eex    J2 opens into the board: 54.5 mm of board in front of it, and the edge behind it is nearer
                            part J2
                            board in front = 54.5 mm (pcb lay-39_connector_facing.kicad_pcb)
                            opening = to the right of the board (pcb lay-39_connector_facing.kicad_pcb)
                            reach = 5 mm (derived LAY-39 default)
                            fix: turn the connector so that its opening is at the edge of the board, or move it to the edge
  error      LAY-39 #md8    J5 opens into the board: 48.9 mm of board in front of it, and the edge behind it is nearer
                            part J5
                            board in front = 48.9 mm (pcb lay-39_connector_facing.kicad_pcb)
                            opening = to the left of the board (project lay-39_connector_facing.berc.toml connectors.J5.opening)
                            reach = 5 mm (derived LAY-39 default)
                            fix: turn the connector so that its opening is at the edge of the board, or move it to the edge
  error      LAY-39 #6fs    J6 opens into the board: 54 mm of board in front of it, and the edge behind it is nearer
                            part J6
                            board in front = 54 mm (pcb lay-39_connector_facing.kicad_pcb)
                            opening = to the bottom of the board (pcb lay-39_connector_facing.kicad_pcb)
                            reach = 5 mm (derived LAY-39 default)
                            fix: turn the connector so that its opening is at the edge of the board, or move it to the edge
  error      LAY-39 #w6h    J3 stands 3 mm back from the edge of the board it opens to: the plug may hit the board
                            part J3
                            board in front = 3 mm (pcb lay-39_connector_facing.kicad_pcb)
                            opening = to the left of the board (pcb lay-39_connector_facing.kicad_pcb)
                            slack = 1 mm (derived LAY-39 default)
                            fix: turn the connector so that its opening is at the edge of the board, or move it to the edge
  error      LAY-39 #6kb    J7 opens into the board: 49.5 mm of board in front of it, and the edge behind it is nearer
                            part J7
                            board in front = 49.5 mm (pcb lay-39_connector_facing.kicad_pcb)
                            opening = to the top of the board (pcb lay-39_connector_facing.kicad_pcb)
                            reach = 5 mm (derived LAY-39 default)
                            fix: turn the connector so that its opening is at the edge of the board, or move it to the edge
```

### `lay-39_narrow_slots`

<div class="berc-sheet" markdown>
![The test schematic lay-39_narrow_slots](../../assets/schematics/lay-39_narrow_slots.svg#only-light){ width="2126" }
![The test schematic lay-39_narrow_slots](../../assets/schematics/lay-39_narrow_slots-dark.svg#only-dark){ width="2126" }
</div>

```text
  error      LAY-39 #1gn    J1 opens into the board: 39 mm of board in front of it past a narrow opening, and the edge behind it is nearer
                            part J1
                            board in front = 39 mm (pcb lay-39_narrow_slots.kicad_pcb)
                            opening = to the right of the board (pcb lay-39_narrow_slots.kicad_pcb)
                            reach = 5 mm (derived LAY-39 default)
                            fix: turn the connector so that its opening is at the edge of the board, or move it to the edge
  error      LAY-39 #17p    J2 stands 6 mm back from the edge of the board it opens to: the plug may hit the board
                            part J2
                            board in front = 6 mm (pcb lay-39_narrow_slots.kicad_pcb)
                            opening = to the left of the board (pcb lay-39_narrow_slots.kicad_pcb)
                            slack = 1 mm (derived LAY-39 default)
                            fix: turn the connector so that its opening is at the edge of the board, or move it to the edge
```

<!-- berc:generated-end -->
