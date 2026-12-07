# `DRAW-45` Section headings just off a shared row or column

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-26 |

**Data it needs:** drawing geometry. **Folds in:** [`DRAW-36`](draw-36.md).

<!-- berc:facts-end -->

**Looks at.** The schematic drawing (geometry).

Section tops line up on one row and left edges on one column. Heading positions closer than `drawing.section.snap`, and not equal, form one line; the finding names the line and the headings off it.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."DRAW-45"]`, or for one run with `--set DRAW-45.NAME=VALUE`. A name that starts with `drawing.` is shared by several checks and is set under that name alone.

| Setting | Default | Meaning |
|---|---|---|
| `drawing.section.snap` | 10.16 mm | offsets of section tops or left edges below this (and above zero) are near misses |
| `drawing.heading_size` | 2.54 mm | height of a section heading; larger bold text is a title |
| `drawing.section.reach` | 5.08 mm | how far left of its heading a section's parts may stand |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only DRAW-45` reports on it.

### `draw-45_section_row`

<div class="berc-sheet" markdown>
![The test schematic draw-45_section_row](../../assets/schematics/draw-45_section_row.svg#only-light){ width="952" }
![The test schematic draw-45_section_row](../../assets/schematics/draw-45_section_row-dark.svg#only-dark){ width="952" }
</div>

```text
  suggestion DRAW-45 #x1s   section row at y 24.82, off it: text "Just below" at y 29.9
                            sheet /, item text "Just below"
                            fix: put the sections on one row or column
  suggestion DRAW-45 #t1n   section column at x 30.48, off it: text "Just right" at x 35.56
                            sheet /, item text "Just right"
                            fix: put the sections on one row or column
```

<!-- berc:generated-end -->
