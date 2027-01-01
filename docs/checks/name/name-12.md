# `NAME-12` Unannotated or duplicate reference designator

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-done">●</span> done | easy, depends on netlist |

**Data it needs:** graph.

<!-- berc:facts-end -->

**Looks at.** Reference designators. For sheets that are used several times: the `Reference Suffix` of each (KiCad after version 10), and the project's setting to number the copies by suffix.

**What it catches.** Parts still carrying `R?`, `U?` (never annotated), or two parts with the same designator. The copies of a reused sheet with one set of designators are one finding. And a part on a reused sheet whose designator lacks the sheet's suffix, or has another number than the same part on the first copy.

**Why it matters.** The designator is the key that joins schematic, layout, BOM and placement file. An unannotated part may not reach the layout at all, and duplicates merge two parts into one in the netlist or the BOM: one of them is never bought, or both pads get the same net.

**Example.** A block copied between two projects with its designators, pasted next to parts already called R12 and C5: the netlist export resolves the clash by dropping one, and the layout misses a capacitor.

**How to check.** Designators ending in `?`, and designators used more than once across the hierarchy (units of one multi-unit part excepted).

Where the project numbers reused sheets by suffix, `R2_A` and `R2_B` are the same resistor of two channels. A designator that does not follow that is a warning: the board is right, but a reader or a copied layout takes the wrong part for the channel's other one. Without that setting the numbers of the copies may differ. Symbols with several units are left out of this, and so are suffixes written with a text variable.

**Fix.** Give each copy of a sheet a suffix of its own, or annotate the whole schematic (KiCad's annotation tool), keeping existing numbers on later revisions.

**References.** KiCad Eeschema "Annotation tool"; Wikipedia, Reference designator.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only NAME-12` reports on it.

### `name-12_designators`

<div class="berc-sheet" markdown>
![The test schematic name-12_designators](../../assets/schematics/name-12_designators.svg#only-light){ width="1101" }
![The test schematic name-12_designators](../../assets/schematics/name-12_designators-dark.svg#only-dark){ width="1101" }
</div>

```text
  error      NAME-12 #akq   C5 is placed 2 times (on /, /): two parts share one designator
                            part C5
                            fix: re-annotate the duplicates; a netlist or BOM merges them into one part
  error      NAME-12 #0ad   R? (10k) is not annotated
                            part R?
                            fix: annotate the schematic (keep existing numbers on later revisions)
```

### `name-12_reused_sheets`

```text
  error      NAME-12 #xf1   The sheets /CH3/ and /CH4/ are copies of name-12_reused_sheets_channel.kicad_sch with the same designators: C1_C, R1_C and R2_C each stand for 2 parts
                            part C1_C, part R1_C, part R2_C
                            fix: annotate the copies, or give each sheet a Reference Suffix of its own; a netlist or BOM merges the parts into one
  warning    NAME-12 #s78   The project numbers reused sheets by suffix, and the sheet /CH2/ has C1 without its suffix _B, and R5_B with other numbers than the first copy has (R2_A)
                            part C1, part R5_B
                            related: part R2_A
                            annotation = by sheet suffix (pro name-12_reused_sheets.kicad_pro)
                            fix: annotate the schematic again, so that the copies of a part differ only by the suffix
```

<!-- berc:generated-end -->
