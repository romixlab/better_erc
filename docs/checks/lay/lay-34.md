# `LAY-34` Open via in a solder pad

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | mid, depends on TOOL-3 |

**Data it needs:** graph, layout, board pads, board nets, board copper, board drills, board paste.

<!-- berc:facts-end -->

**Looks at.** The vias whose hole is in the solder pad of a surface-mount part, and what the board file states of their filling.

**What it catches.** An unfilled via inside a small surface-mount pad, or so close to it that no mask dam is left. Thermal vias in an exposed pad are not counted.

**Why it matters.** The molten solder runs down the open hole. The joint is left with too little, and a bump of solder may appear on the other side.

**Example.** A 0.3 mm via in the pad of an 0402 decoupling capacitor.

**How to check.** Look at each hole that goes through the whole board and is in a solder pad of its own net that gets paste. A hole that the edge of the pad cuts counts too. So does one beside the pad when nothing keeps the solder away: the via is not tented, and the strip of solder mask between the two openings is gone, or is narrower than the smallest strip that the board keeps.

What the board file states of the hole decides:

- A via that is filled, capped or plugged is right.
- A via that is stated as not filled is a warning.
- Where the file does not say, the pad is a candidate, and the fab notes decide. KiCad states the filling from version 10 on. No file states it for the holes that a footprint brings.

Left out are exposed pads, whose thermal vias are [LAY-33](lay-33.md)'s, pads of `area` or more, which have solder to spare (a custom shape counts with all of its copper, and is left out when it has arcs), and blind vias, which end on copper. The default of 4 mm² is the large pad of [LAY-10](lay-10.md). The parts on one kind of footprint make one finding.

**Fix.** Move the via out of the pad with a mask dam between them, or order filled and capped vias (IPC-4761 type VII) and set it in the board file.

**References.** IPC-4761, *Design Guide for Protection of Printed Board Via Structures*. Eurocircuits, *Solder Escape/Wick* ([eurocircuits.com](https://www.eurocircuits.com/technical-guidelines/pcb-assembly-guidelines/solder-escape-wick/)), which asks for a strip of solder mask between the pad and the via.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."LAY-34"]`, or for one run with `--set LAY-34.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `LAY-34.area` | 4 mm² | pad area from which a pad has solder to spare for a via |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only LAY-34` reports on it.

### `lay-34_filling_not_stated`

<div class="berc-sheet" markdown>
![The test schematic lay-34_filling_not_stated](../../assets/schematics/lay-34_filling_not_stated.svg#only-light){ width="1302" }
![The test schematic lay-34_filling_not_stated](../../assets/schematics/lay-34_filling_not_stated-dark.svg#only-dark){ width="1302" }
</div>

```text
  warning    LAY-34 #m57    C1: one via in the solder pad C1.2; the board file does not say whether the hole is filled and capped
                            part C1
                            related: pin C1.2
                            pads with a via = C1.2 (pcb lay-34_filling_not_stated.kicad_pcb)
                            area = pads smaller than 4 mm² (derived LAY-34 default)
                            via filling = not stated (pcb lay-34_filling_not_stated.kicad_pcb)
                            fix: check that the fab notes order the vias in pads filled and capped (IPC-4761 type VII); set tenting, plugging, filling and capping in the board setup (KiCad 10), or state it in the fab notes
```

### `lay-34_vias_in_pads`

<div class="berc-sheet" markdown>
![The test schematic lay-34_vias_in_pads](../../assets/schematics/lay-34_vias_in_pads.svg#only-light){ width="2359" }
![The test schematic lay-34_vias_in_pads](../../assets/schematics/lay-34_vias_in_pads-dark.svg#only-dark){ width="2359" }
</div>

```text
  warning    LAY-34 #r3m    C1 and C4: one via in and one via beside the solder pads C1.2 and C4.2, with no solder mask in between; the board file states that nothing fills or plugs the hole, and the solder of the pad runs down it
                            part C1, part C4
                            related: pin C1.2, pin C4.2
                            pads with a via = C1.2, C4.2 (pcb lay-34_vias_in_pads.kicad_pcb)
                            area = pads smaller than 4 mm² (derived LAY-34 default)
                            via filling = none (pcb lay-34_vias_in_pads.kicad_pcb)
                            fix: move the via out of the pad with solder mask between them, or order it filled and capped (IPC-4761 type VII) and set that in the board file
```

LAY-34 also fires on the test schematics of other checks: `lay-35_uneven_copper`, `lay-36_closed_pads`.

<!-- berc:generated-end -->
