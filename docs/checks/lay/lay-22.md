# `LAY-22` Copper or parts too close to the board edge or V-score

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | hard, depends on TOOL-3 |

**Missing:** parts near a routed edge.

**Data it needs:** graph, part classes, layout, board pads, board copper, board fills, board outline.

<!-- berc:facts-end -->

**Looks at.** The board outline, V-score lines, the holes of break-off tabs, tracks, vias, the pads of fitted parts, and the height of the parts by their 3D models.

**What it catches.** Copper closer than 0.5 mm to the board edge or a V-score line, and parts closer than 3 mm to a V-score line. Parts, tracks and vias closer than 3 mm to the holes of a break-off tab. Ceramic capacitors closer than 6.35 mm to such holes, or across a V-score line within that distance.

**Why it matters.** Routing and scoring tolerance moves the edge; copper too close is exposed, cut, or shorted to the next board in a panel. Depaneling bends the board along the score: ceramic capacitors near it crack (often only later, as a short), and parts near any edge can be knocked off in handling or by the clamping strip.

**Example.** An 0805 MLCC 1 mm from a V-score: depaneling by bending cracks it; the crack does not show at test and turns into a leakage path or short on the supply weeks later.

**How to check.** Measure from the edge of each track, via, zone fill and soldered pad to the outline on `Edge.Cuts` and to the V-score lines; all copper below `copper` is one finding for the board, with the nearest nets and parts first. A V-score line is a straight line on a layer named for it (`V-Cut`, `V-Score`), or one with a text such as `V-CUT` on the same layer within 10 mm of an end. Parts with a pad closer than `parts` to a V-score line are a second finding. Set `edge = "scored"` where the outline itself is scored in the fab's panel: parts are then measured to the outline too. A fill that lies over the board edge is older than the outline: a note names its zone, as it does a zone without a fill, and neither is measured. Near a curved edge the last 0.5 % of its radius is not judged. Connectors, mounting holes, test points, castellated pads, pads over the edge, pads beside a cutout of their own footprint and footprints kept out of the BOM are left out. Tracks and vias are left out within `copper` of a castellated pad or a pad over the edge that they lead to. The fab's own minimums (0.2 mm from routed edges and 0.4 mm from V-cut edges at JLCPCB) are a floor, not a target. The 0.5 mm of `copper` and the 3 mm of `parts` are chosen values above them.

A break-off tab is known by its holes: at least three in a straight line, all of one diameter up to 1.2 mm, without plating, evenly spaced at no more than 2.2 times their diameter, and the row lies along a cut edge, no farther from it than one hole from the next, or runs into an edge at both ends. Holes in a grid, such as those over a buzzer, are none, and neither is a row of vent holes farther inside the board. What is too close to them is one finding for the board; the limits are `tab` for tracks, vias and parts, and `ceramic` for ceramic capacitors. A ceramic capacitor within `ceramic` of a V-score line has to lie along it; one that lies across it is a finding of its own. Zone fills are not held against `tab`.

Most board files show a single board and not the tabs of its panel. A routed edge alone is then no finding. Set `edge = "tabs"` where the board is held by tabs that the file does not show: the parts that a tab must stay clear of are then listed as a candidate, for the maker of the panel. With `read = "yes"` under `[libraries]`, parts higher than `tall_part` by their 3D model and closer than `ceramic` to a V-score line or a tab are listed as a candidate too, because the tool that separates the boards has to clear them. The 5 mm of `tall_part` is a chosen value.

**Fix.** Pull copper and parts back from edges and scores; orient MLCCs parallel to the score line when they must be near it; use routed tabs instead of V-scores near sensitive parts, and put the tabs at free stretches of the edge.

**References.** JLCPCB capabilities (outline: copper clearance from routed and V-cut edges); KiCad PCB "Design rules checking" ("Board edge clearance violation"); Electronic Design, *PCB Designers Need to Know These Panelization Guidelines* (3 mm from the holes of a tab, 6.35 mm for ceramic capacitors, and along the V-score within 6.35 mm; [electronicdesign.com](https://www.electronicdesign.com/technologies/industrial/boards/article/21801451/pcb-designers-need-to-know-these-panelization-guidelines)); Vishay 49088 (ceramic capacitors 5 mm from the edge of the board; [vishay.com](https://www.vishay.com/docs/49088/49088_technicalpaper.pdf)).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."LAY-22"]`, or for one run with `--set LAY-22.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `LAY-22.copper` | 0.5 mm | least distance from tracks, vias, pads and zone fills to the board edge or a V-score line |
| `LAY-22.parts` | 3 mm | least distance from the pads of a part to a V-score line, where the board bends when it is broken out |
| `LAY-22.edge` | `routed` | how the board outline is cut: routed, or scored, which makes every edge a V-score line |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only LAY-22` reports on it.

### `lay-22_board_edge`

<div class="berc-sheet" markdown>
![The test schematic lay-22_board_edge](../../assets/schematics/lay-22_board_edge.svg#only-light){ width="912" }
![The test schematic lay-22_board_edge](../../assets/schematics/lay-22_board_edge-dark.svg#only-dark){ width="912" }
</div>

```text
  warning    LAY-22 #gaw    copper closer than 0.5 mm to where the board is cut: tracks or vias of /GND (0.3 mm) and /SIG (0.3 mm); pads of R1 (0.3 mm)
                            board lay-22_board_edge
                            related: net /GND, net /SIG, part R1
                            copper = tracks or vias of /GND (0.3 mm) and /SIG (0.3 mm); pads of R1 (0.3 mm) (pcb lay-22_board_edge.kicad_pcb)
                            limit = 0.5 mm (derived LAY-22 default)
                            fix: move the copper back, and set the board edge clearance in the design rules so that zones keep it too
                            input in1:f81875561851614b
  warning    LAY-22 #pg4    closer than 3 mm to a V-score line: C1 (1 mm); breaking the board out bends it there and can crack ceramic capacitors
                            part C1
                            distance = C1 (1 mm) (pcb lay-22_board_edge.kicad_pcb)
                            limit = 3 mm (derived LAY-22 default)
                            fix: move the parts back, turn ceramic capacitors parallel to the line, or separate the boards with routed tabs there
                            input in1:6f69def8bb9060fb
```

### `lay-22_zone_fill`

<div class="berc-sheet" markdown>
![The test schematic lay-22_zone_fill](../../assets/schematics/lay-22_zone_fill.svg#only-light){ width="912" }
![The test schematic lay-22_zone_fill](../../assets/schematics/lay-22_zone_fill-dark.svg#only-dark){ width="912" }
</div>

```text
  warning    LAY-22 #fz8    copper closer than 0.5 mm to where the board is cut: zones of /GND (0.2 mm)
                            board lay-22_zone_fill
                            related: net /GND
                            copper = zones of /GND (0.2 mm) (pcb lay-22_zone_fill.kicad_pcb)
                            limit = 0.5 mm (derived LAY-22 default)
                            fix: move the copper back, and set the board edge clearance in the design rules so that zones keep it too
                            input in1:cf4bca3adb918440
  warning    LAY-22 #fhn    closer than 3 mm to a V-score line: C1 (1 mm); breaking the board out bends it there and can crack ceramic capacitors
                            part C1
                            distance = C1 (1 mm) (pcb lay-22_zone_fill.kicad_pcb)
                            limit = 3 mm (derived LAY-22 default)
                            fix: move the parts back, turn ceramic capacitors parallel to the line, or separate the boards with routed tabs there
                            input in1:6f69def8bb9060fb
```

LAY-22 also fires on the test schematics of other checks: `lay-6_mark_past_the_edge`.

<!-- berc:generated-end -->
