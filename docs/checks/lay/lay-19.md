# `LAY-19` Assembly drawing without marking codes

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress | judgement, depends on CFG-5 |

**Missing:** the cells of KiCad tables; marking codes of parts whose datasheet gives them only in a drawing.

**Data it needs:** graph, layout, board texts.

<!-- berc:facts-end -->

**Looks at.** Parts that look alike (same package, different MPN), their marking codes, the assembly drawing.

**What it catches.** An assembly drawing that does not give the top marking of parts that are hard to tell apart: several SOT-23 or SOT-23-5 parts with different functions, diodes in one package with different ratings.

**Why it matters.** A SOT-23 carries a two- or three-letter code, not the part number. If three different SOT-23 ICs sit next to each other, the person who checks the assembly (or reworks a board) cannot tell from the drawing which one belongs where, and swapped parts survive inspection.

**Example.** A board has three ICs in small SOT-23 style packages, and the assembly drawing gives only their designators. With the marking code of each part on the drawing, the board can be checked by eye.

**How to check.** better_erc lists candidates, because the drawing may be a document that it does not see. It takes the fitted parts in packages too small for a part number (SOT-23 and smaller, SOD-123 and smaller) and looks for packages that hold more than one part number. The part number is the MPN field, or a Value with a digit in it.

Each of these parts needs its marking code in a text of the KiCad board file, on any layer but copper: in its own footprint, or in a text of the board that also names its designator or part number, such as `Q1, Q3: K38`. For a code whose last character tells the date (`43%` in the part data), the drawing may give that character or leave it out. All parts without one are listed in one finding for the board, with the code where it is known. The code comes from a field `Marking` of the symbol, or else from the part data (`[[part.marking]]`, see [the part database](../../part-database.md)). For a part without a known code, add the field and show it on the fab layer as `${Marking}`. The check does not read the cells of KiCad tables, and it does not run on a file that draws its texts as lines without the words, as some IPC-2581 and ODB++ exports do.

**Fix.** Put the marking codes on the assembly drawing's fab layer next to the parts, or in a table on the drawing.

**References.** KLC F5.2 (fabrication layer content).

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only LAY-19` reports on it.

### `lay-19_look_alikes`

<div class="berc-sheet" markdown>
![The test schematic lay-19_look_alikes](../../assets/schematics/lay-19_look_alikes.svg#only-light){ width="1298" }
![The test schematic lay-19_look_alikes](../../assets/schematics/lay-19_look_alikes-dark.svg#only-dark){ width="1298" }
</div>

```text
  suggestion LAY-19 #kp6    parts with different part numbers look alike, and no text on the board gives their marking codes: SOT-23: Q1 (BSS138-7-F, marked K38), Q2 (EX3401) and Q3 (BSS138-7-F, marked K38)
                            board lay-19_look_alikes
                            related: part Q1, part Q2, part Q3
                            board file = texts of the board and its footprints (pcb lay-19_look_alikes.kicad_pcb)
                            marking of BSS138-7-F = K38 (datasheet DS30144 marking information p. 1)
                            fix: write the marking code of each part on the fab layer beside it, or in a list with the designators; state a code that is not known here in a field `Marking` of the symbol
                            input in1:282186582208ddc5
```

<!-- berc:generated-end -->
