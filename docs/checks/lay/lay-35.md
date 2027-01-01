# `LAY-35` Small part with uneven copper on its two pads

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-done">●</span> done | hard, depends on TOOL-3 |

**Data it needs:** graph, part classes, layout, board pads, board nets, board copper, board fills, current fills.

<!-- berc:facts-end -->

**Looks at.** The fitted parts with two surface-mount pads and a case size of 0603 or smaller, and the copper that leaves each of their pads on the side of the part.

**What it catches.** A small part with one pad solid in a pour and the other on a thin track.

**Why it matters.** The pad in the pour heats more slowly in the oven. The solder of the other pad melts first, and its surface tension can pull the part upright. This is called tombstoning, and the smaller and lighter the part, the more likely it is.

**Example.** An 0201 capacitor has its ground pad flooded solidly and a 0.1 mm track at the other pad.

**How to check.** Go around the edge of each pad and measure over how much of it copper of the same net goes on: tracks, pours and other pads, each place once. A part is a candidate when copper leaves over at least `share` of the edge of one pad, and that is at least `ratio` times as much as at the other pad.

A pad without any copper is not routed yet, and a via at the pad with less copper draws heat away there too: both are left out. Thermal spokes count with their width: four spokes of 0.5 mm cover about 85 % of the edge of an 0402 pad, nearly as much as a solid join. `size` sets the largest case size. Where the name of the footprint gives no size, the distance between the middles of the two pads decides: at most the length of that case and 0.1 mm more. Teardrops do not count, and the check is not run while a zone has no current fill.

The parts with their solid pads on one net and side are one candidate, with the figures of the part that differs most. No standard gives a limit for the difference, so the check never reports an error or a warning. The half of the edge, the factor of 3 and the 0.1 mm are chosen values.

**Fix.** Thermal spokes at the pad in the pour, two narrow ones where four wide ones cover most of its edge, or tracks of like width at both pads.

**References.** Eurocircuits, *Tombstoning* ([eurocircuits.com](https://www.eurocircuits.com/technical-guidelines/pcb-assembly-guidelines/tombstoning/)), which names track width, the number of tracks and large copper areas at one pad as causes; IPC-7351, *Generic Requirements for Surface Mount Design and Land Pattern Standard*.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."LAY-35"]`, or for one run with `--set LAY-35.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `LAY-35.size` | `0603` | the largest case size that is looked at, by its imperial code |
| `LAY-35.share` | 0.5 | share of a pad's edge from which copper over it counts as solid |
| `LAY-35.ratio` | 3 | how many times as much copper as the other pad the solid one has at least |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only LAY-35` reports on it.

### `lay-35_uneven_copper`

<div class="berc-sheet" markdown>
![The test schematic lay-35_uneven_copper](../../assets/schematics/lay-35_uneven_copper.svg#only-light){ width="2374" }
![The test schematic lay-35_uneven_copper](../../assets/schematics/lay-35_uneven_copper-dark.svg#only-dark){ width="2374" }
</div>

```text
  suggestion LAY-35 #gnx    C1, C2 and C8 on the top: copper goes on over 100 % of the edge of the pad on /GND, and over 6 % at the other pad, at C2 for example
                            part C1, part C2, part C8
                            related: net /GND
                            copper = 3.7 mm against 0.21 mm (pcb lay-35_uneven_copper.kicad_pcb)
                            ratio = 17.6, looked at from 3 (derived LAY-35 default)
                            fix: join the pad to the pour with thermal spokes, fewer or narrower ones where it has them, or lead tracks of like width to both pads
```

<!-- berc:generated-end -->
