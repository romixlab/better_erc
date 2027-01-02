# Placing fields

<!-- berc:from page place-fields.md -->

A symbol's fields (its reference, value and ratings) end up on top of wires and other parts after every rotation and move. `berc place-fields` finds the fields that overlap something or crowd a neighbour and moves them into a tidy column beside their body. Run it before a review, or whenever [DRAW-9](https://berc.vhrd.tech/book/checks/draw/draw-9/) or [DRAW-34](https://berc.vhrd.tech/book/checks/draw/draw-34/) fire on fields.

## A first run

Point it at a project or a schematic. By default it only reports what it would do:

```console
$ berc place-fields draw-9_text_overlap.kicad_sch
R1 (draw-9_text_overlap.kicad_sch): fields right
DRAW-9: 1 -> 0 (with a field: 1 -> 0)
DRAW-34: 2 -> 1 (with a field: 1 -> 0)
Dry run: 1 symbols in 1 files to move; --write edits them.
```

Each symbol it would move gets a line with the layout it chose: here, R1's fields go into a column on the right of its body. Below them are the counts of overlaps (`DRAW-9`) and too-close items (`DRAW-34`) on the sheet before and after, in total and for those that involve a field. The remaining `DRAW-34` finding here has no field in it, so moving fields cannot fix it.

## Write the changes

Close the schematic in KiCad first, since KiCad's next save would overwrite the edit. While KiCad has one of the sheets open, `--write` changes no file and names the locked file and who has it open. KiCad locks only the root schematic, so an open design refuses its lower sheets too. Then run again with `--write`:

```sh
berc place-fields hw/board --write
```

Only the moved fields change in the `.kicad_sch` files: their position and justification, and `(hide yes)` on hidden fields. Their symbols lose `(fields_autoplaced yes)`, so KiCad keeps the new places instead of autoplacing them again. Bodies, wires, labels, power symbols and notes never move, and field text always stays upright.

One run evens out the field columns of a sheet. A second run finds nothing to do. `--sheet NAME` limits the run to one sheet, by its name in the parent sheet or its file.

## How a layout is chosen

For each symbol whose fields overlap text, a body, a wire or the sheet edge, or stand closer than the [clearance margins](https://berc.vhrd.tech/book/drawing-guide/#clearance-margins), `berc place-fields` tries these in order and takes the first that clears them:

1. **Hide ratings at a power symbol.** When only hideable rating fields touch a power symbol, those fields are hidden and the column stays where it is. Closeness alone is no reason to move a column that fits.
2. **A column.** Reference, then Value, then the other fields as they stood, justified toward the body, on the first side where the column hits nothing and no wire runs through it. The column may slide along the side by up to 5 mm, or move out by up to 2.5 mm.
3. **Ends of a packed part.** A two-pin part packed between neighbours (resistor, capacitor, diode, inductor, ferrite bead) gets its Reference and Value at its two ends and the other fields hidden, when all of those are hideable.
4. **A shorter column.** The column with its last hideable fields hidden, the fewest that clear it.
5. **The least overlap.** Else the column that overlaps least, or the fields stay where they are when nothing is better.

The sides are tried in a fixed order. A horizontal two-pin part tries above, below, right and left, off the line its wires run along. Every other part tries right, left, above and below. A one- or two-pin part tries every slide on a side before the next side, and a column above or below it is centred on the body.

### Which fields may be hidden

Only a rating that holds its kind's default may be hidden: a resistor's Package or Power, a capacitor's Package, Dielectric or Voltage. The defaults are the project's text variables `DEFAULT_R_PACKAGE`, `DEFAULT_R_POWER`, `DEFAULT_C_PACKAGE`, `DEFAULT_C_DIELECTRIC` and `DEFAULT_C_VOLTAGE`, which a drawing sheet can show.

A rating without its variable is never hidden, and neither is any other field or value. So a 250mW resistor or a C0G capacitor keeps its rating on the sheet. With `drawing.fields.hide_defaults = "always"`, every shown rating at its default is hidden first, wherever it stands, and the remaining fields are placed as above.

### Fields that fit but are off the style

Fields that overlap nothing are left alone, whatever their arrangement. The exception is a column, or a packed part's ends, that is off the style by its pitch, body gap, grid or a slide off the middle of its side. Such a column is placed again in the style, on the same side when it fits there, else on the first side where it does, and only where that conflicts no more than where it stands. Fields more than 2 mm from their body are placed again too.

## Tight or sparse spacing

`drawing.clearance.spacing` decides how close parts may be packed, here and in `berc check`:

| Spacing | What two parts' bodies, pins and fields keep between them |
|---|---|
| `tight` (default) | only `drawing.clearance.packed`, 0.127 mm each: parts packed at grid pitch pass, overlaps still count |
| `sparse` | their own margins, `drawing.clearance.part` and `.text`: 2.54 mm body to body, 1.905 mm field to body |

Everything else (wires, labels, power symbols, notes, sheets) keeps its own margins with either setting. For one run, pass `--set drawing.clearance.spacing=sparse`.

## Settings reference

The style of every layout comes from the `drawing.fields` settings, given with `--set NAME=VALUE` or in the [project file](https://berc.vhrd.tech/book/project-file/):

| Setting | Default | Meaning |
|---|---|---|
| `drawing.fields.pitch` | 2 mm | baseline-to-baseline distance between the lines of a column, whatever the text size |
| `drawing.fields.body_gap` | 0.635 mm | space between a column (or a packed part's Reference and Value) and the body and pins |
| `drawing.fields.step` | 0.25 mm | grid the anchors are placed on, and the step a column slides or moves out by |
| `drawing.fields.gap_max` | 2 mm | fields farther than this from their body are placed again |
| `drawing.fields.ends_raise` | 1.27 mm | how far above a horizontal packed part's pin line its Reference and Value sit |
| `drawing.fields.hide_defaults` | `in_the_way` | `in_the_way`: a default rating is hidden only where the fields need room; `always`: wherever it is shown |

```sh
berc place-fields [PROJECT] [--sheet NAME] [--write] [--set NAME=VALUE]
```

`PROJECT` is a directory, a `.kicad_pro` or a `.kicad_sch`, and the current directory by default. The exit code is 0 when the layout is planned or written, and 2 on a usage, read or write error. Nothing is written when any file fails to edit or is open in KiCad.

<!-- berc:from-end -->
