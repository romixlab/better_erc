# `DRAW-54` Part far from the other parts of its nets

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-5, NET-26 |

**Data it needs:** drawing geometry, part classes, rails.

<!-- berc:facts-end -->

**Looks at.** Part classes, the power structure, the schematic drawing (geometry).

**What it catches.** A part drawn far from every other part it shares a signal net with on its sheet: a pull-down in a corner while the MCU it serves sits at the other side, joined by a label.

**Why it matters.** Parts that work together belong together on the sheet. A part placed away from its function is easy to miss in review, and a reader who finds it cannot tell what it is for without searching for its net names.

**How to check.** On each sheet, for each part (connectors and test points aside), the nearest symbol of another part on one of its signal nets. Rails and grounds are left out: every part shares them. The distance is the gap between the two symbols' outlines, body and pins, in the sheet's own coordinates, and the message gives it in the run's units. The part is reported when that gap is above `distance_max` (100 mm by default). The units of one part are judged together: the part is near its nets when one of its units is. A part with no partner on its sheet is not judged.

**Fix.** Move the part next to the parts it works with, and wire it to them.

**References.** Catalogue `DRAW-52`, `DRAW-53`.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."DRAW-54"]`, or for one run with `--set DRAW-54.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `DRAW-54.distance_max` | 100 mm | farthest a part may stand from the nearest other part on one of its signal nets, gap between the symbols |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only DRAW-54` reports on it.

### `draw-54_scattered_parts`

<div class="berc-sheet" markdown>
![The test schematic draw-54_scattered_parts](../../assets/schematics/draw-54_scattered_parts.svg#only-light){ width="1896" }
![The test schematic draw-54_scattered_parts](../../assets/schematics/draw-54_scattered_parts-dark.svg#only-dark){ width="1896" }
</div>

```text
  suggestion DRAW-54 #hq9   R5 stands 163.32 mm from the nearest other part of its nets (TP1 on /SIG), more than 100
                            sheet /, part R5, item R5 body
                            related: net /SIG, part TP1
                            fix: move the part next to the parts it works with, and wire it to them
                            input in1:e7223ddeb5e91d81
```

<!-- berc:generated-end -->
