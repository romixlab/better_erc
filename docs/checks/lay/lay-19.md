# `LAY-19` Assembly drawing without marking codes

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-planned">○</span> planned | judgement, depends on CFG-5 |

<!-- berc:facts-end -->

**Looks at.** Parts that look alike (same package, different MPN), their marking codes, the assembly drawing.

**What it catches.** An assembly drawing that does not give the top marking of parts that are hard to tell apart: several SOT-23 or SOT-23-5 parts with different functions, diodes in one package with different ratings.

**Why it matters.** A SOT-23 carries a two- or three-letter code, not the part number. If three different SOT-23 ICs sit next to each other, the person who checks the assembly (or reworks a board) cannot tell from the drawing which one belongs where, and swapped parts survive inspection.

**Example.** A board has three ICs in small SOT-23 style packages, and the assembly drawing gives only their designators. With the marking code of each part on the drawing, the board can be checked by eye.

**How to check.** better_erc lists candidates, because the drawing may be a document that it does not see. It takes the fitted parts in packages too small for a part number (SOT-23 and smaller, SOD-123 and smaller) and looks for packages that hold more than one part number. The part number is the MPN field, or a Value with a digit in it.

Each of these parts needs its marking code in a text of the KiCad board file, on any layer but copper: in its own footprint, or in a text of the board that also names its designator or part number, such as `Q1, Q3: K38`. All parts without one are listed in one finding for the board, with the code where it is known. The code comes from a field `Marking` of the symbol, or else from the part data (`[[part.marking]]`, see [the part database](../../part-database.md)). For a part without a known code, add the field and show it on the fab layer as `${Marking}`. The check does not read the cells of KiCad tables.

**Fix.** Put the marking codes on the assembly drawing's fab layer next to the parts, or in a table on the drawing.

**References.** KLC F5.2 (fabrication layer content).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
