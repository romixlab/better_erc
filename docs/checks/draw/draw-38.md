# `DRAW-38` Leader line crosses a wire, a part or text

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-done">●</span> done | hard, depends on NET-26 |

**Data it needs:** drawing geometry.

<!-- berc:facts-end -->

**Looks at.** The schematic drawing (geometry), graphic lines.

**What it catches.** A leader that runs through a wire, a bus, a part's body or pin, a power symbol, a field, a label, a text, a table or a sheet symbol on its way from a note to what it points at. One finding per note, with everything its leaders cross.

**Why it matters.** A leader drawn through things reads as a wire or hides what it crosses.

**How to check.** A leader is a dotted or dashed line of any colour that starts on a note box's border and ends away from any note box; pieces that share an end are one leader. A line from a table's border, or from within a grid step of a free text, is one too when it ends at a part, a label or a wire; without that it may be a divider or a frame. Each of its pieces is held against the items on the sheet. Its note, and what is grouped with or inside it, do not count. Neither does its target: the symbol, label or text within `target_reach` of its tip, or the wire within `wire_reach`. A text counts as crossed when the line runs more than `text_inset` into its box.

The defaults of `target_reach`, `wire_reach` and `text_inset` are chosen values: one grid step, two grid steps and a fifth of a grid step.

**Fix.** Bend the leader around them in orthogonal or 45 degree pieces, or move the note.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."DRAW-38"]`, or for one run with `--set DRAW-38.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `DRAW-38.target_reach` | 1.27 mm | how near a leader's tip a part, a label or a text is what it points at |
| `DRAW-38.wire_reach` | 2.54 mm | how near a leader's tip a wire is what it points at |
| `DRAW-38.text_inset` | 0.254 mm | how far into the box of a text a leader has to run to cross it |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only DRAW-38` reports on it.

### `draw-38_leader_crossings`

<div class="berc-sheet" markdown>
![The test schematic draw-38_leader_crossings](../../assets/schematics/draw-38_leader_crossings.svg#only-light){ width="1832" }
![The test schematic draw-38_leader_crossings](../../assets/schematics/draw-38_leader_crossings-dark.svg#only-dark){ width="1832" }
</div>

```text
  suggestion DRAW-38 #bgx   leader of text box "Leader over a part" runs through R3 body
                            sheet /, item text box "Leader over a part"
                            fix: bend it around them in orthogonal or 45 degree pieces, or move the note
  suggestion DRAW-38 #nad   leader of text box "Leader over a wire" runs through wire of GND
                            sheet /, item text box "Leader over a wire"
                            fix: bend it around them in orthogonal or 45 degree pieces, or move the note
```

### `draw-38_texts_and_tables`

<div class="berc-sheet" markdown>
![The test schematic draw-38_texts_and_tables](../../assets/schematics/draw-38_texts_and_tables.svg#only-light){ width="1792" }
![The test schematic draw-38_texts_and_tables](../../assets/schematics/draw-38_texts_and_tables-dark.svg#only-dark){ width="1792" }
</div>

```text
  suggestion DRAW-38 #xaz   leader of table "Mode" runs through wire of x 114.3 y 71.12
                            sheet /, item table "Mode"
                            fix: bend it around them in orthogonal or 45 degree pieces, or move the note
  suggestion DRAW-38 #h6x   leader of text "Text over a wire" runs through wire of x 50.8 y 71.12
                            sheet /, item text "Text over a wire"
                            fix: bend it around them in orthogonal or 45 degree pieces, or move the note
```

<!-- berc:generated-end -->
