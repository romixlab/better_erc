# `BOM-24` BOM or placement file does not match the board

<!-- berc:facts (written by `just book`) -->

<!-- berc:facts-end -->

**Looks at.** The exported BOM and placement files that `BOM-24.files` names, against the schematic's fitted parts and the board file's footprints.

**What it catches.** A fitted part that a file does not list. A part that is not fitted and stands in a file without a mark of that. A designator in a file that the design no longer has. A part on the other side than on the board. A resistance, capacitance or other quantity that differs from the schematic.

**Why it matters.** The assembler builds what the files say, not what the schematic says. The files are exported once and sent days later; a change in between reaches neither. A review of the schematic and the board cannot see it.

**Example.** A 100 nF capacitor is added after the last export. The board has its pads, the BOM and the placement file have no line for it, and 50 boards come back with the pads empty.

**How to check.** Name the files in the project file, with paths relative to the project directory:

```toml
[checks."BOM-24"]
files = "fab/board-bom.csv, fab/board-pos.csv"
```

The files are CSV, or separated by tabs or semicolons. The header row tells what they are: one with designator, X and Y columns is a placement file, any other with a designator column is a BOM. Ranges such as `R1-R4` are written out. Several files of one kind are read as one list.

- **Variants.** With `--variant`, the files are held against that variant. Without it, a part of a design with variants is reported only when it is wrong for the base design and for every variant.
- **Not fitted.** A mark is a text in a `DNP` column, a no in a `Fitted` column, or a cell such as `DNP` in any column.
- **Placement files.** A file of one side, or of the SMD parts only, is not expected to have the others. Parts that KiCad keeps out of position files are not expected either. Without a board file, only the parts that are not fitted are looked for.
- **BOM.** Parts left out of the BOM in the schematic, test points, fiducials, mounting holes and net ties are not expected. A line for a kind of part the design has none of, such as `PCB1`, is there on purpose.
- **Values.** Only quantities are compared, so `4k7` and `4.7 kΩ` are the same. A value without a unit has the one of its kind of part. A text, such as a part number, is not.
- **Other designs.** When fewer than half of the designators in the files are in the schematic, or fewer than half of the expected parts are in the files, a note says so and nothing is compared.

Positions are not compared, since exports count them from different origins and some give the middle of the body: `berc diff --pnp` does that for two files or boards. Whether the schematic and the board match each other is [`LAY-1`](../lay/lay-1.md).

**Fix.** Export both files again from the design as it is, for the variant that is built, and check them as the last step before they are sent.

**References.** KiCad command-line interface, `sch export bom` and `pcb export pos` ([docs.kicad.org/10.0/en/cli](https://docs.kicad.org/10.0/en/cli/cli.html)).

<!-- berc:generated (written by `just book`) -->

<!-- berc:generated-end -->
