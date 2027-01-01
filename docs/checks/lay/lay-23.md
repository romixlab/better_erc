# `LAY-23` Silk over pads, text too small, bottom text not mirrored

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress | hard, depends on TOOL-3 |

**Missing:** silk text on vias, text whose anchor is off the pad: both need the extents of a text.

**Data it needs:** graph, layout, board pads, board silk, board mask.

<!-- berc:facts-end -->

**Looks at.** Silk lines and texts of the board and its footprints, the pads and vias open in the solder mask, the width of silk lines, the height and mirror flag of texts, and where the designators stand.

**What it catches.** Silkscreen on pads (clipped by the fab, or printed on solderable copper), silk text below the fab's minimum height, text that reads backwards: not mirrored on the bottom side, or mirrored on the top, silk lines over open vias or thinner than the fab prints, and a designator beside another part.

**Why it matters.** Silk on a pad hinders soldering; the fab clips it, so the reference designator or pin-1 mark the designer counted on disappears. Text below the minimum becomes an illegible smear. Unmirrored bottom text is a sign the item is on the wrong layer or was flipped by hand.

**Example.** Reference designators at 0.6 mm height with 0.1 mm lines, sent to a fab whose minimum is 1.0 mm text and 0.15 mm lines: the assembly house sees blurred blobs and works from the drawing only.

**How to check.** Follow each silk line and count its length on a pad that is open in the mask on that side: from `overlap` on, it is reported, once per library footprint that draws it, apart for its own pads and for pads of others. A text counts when its anchor lies on a pad. Silk texts lower than `text_height` are one finding for the board. Texts on the silk or outer copper of a side that read backwards from it are one finding per side. A footprint kept out of the BOM, such as a logo of silk and copper, may draw over its own pads. An ODB++ job does not say which part the silk belongs to, so there all silk on pads is one candidate. It does not say either which way a text reads.

Silk lines that run over a via for `overlap` or more are one finding for the board. Only a via that the board file says is free of solder mask counts. Lines and texts drawn thinner than `line_width` are one finding too. Its default of 0.1 mm is the least width of KLC F5.1, since the KiCad libraries draw at 0.12 mm. Raise it for a fab that asks for more, such as 0.15 mm. The edge of a filled area does not count, and neither does a text in an outline font, which has no line width.

A designator is a candidate when its anchor is nearer to another part on the same side than to its own, by more than 0.25 mm (a chosen value). A part is the box around its fab outline and its pads. A part that stands around the designator's own part, such as a module, is left out.

The 0.2 mm of `overlap` is a chosen value.

**Fix.** Keep silk clear of pads (KLC asks for 0.2 mm), text at or above the fab's minimum, bottom text mirrored, designators beside their own parts.

**References.** KLC F5.1 (silkscreen line width 0.10 to 0.15 mm, never over pads, 0.2 mm recommended clearance); JLCPCB capabilities (legend: minimum line width 0.15 mm, minimum text height 1.0 mm, pad to silkscreen 0.15 mm); Altair PollEx DFM, *Min silk width* and *U-name overlap*.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."LAY-23"]`, or for one run with `--set LAY-23.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `LAY-23.text_height` | 1 mm | least height of a silk text the fab prints readably |
| `LAY-23.overlap` | 0.2 mm | length of a silk line on a pad or an open via from which it counts |
| `LAY-23.line_width` | 0.1 mm | least width of a silk line, and of the lines of a silk text, that the fab prints |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only LAY-23` reports on it.

### `lay-23_silk_lines`

<div class="berc-sheet" markdown>
![The test schematic lay-23_silk_lines](../../assets/schematics/lay-23_silk_lines.svg#only-light){ width="1514" }
![The test schematic lay-23_silk_lines](../../assets/schematics/lay-23_silk_lines-dark.svg#only-dark){ width="1514" }
</div>

```text
  suggestion LAY-23 #wfn    2 lines and 1 text on the silk drawn thinner than 0.1 mm, down to 0.08 mm
                            board lay-23_silk_lines
                            related: part R3
                            thinnest line = 0.08 mm (pcb lay-23_silk_lines.kicad_pcb)
                            least width = 0.1 mm (derived LAY-23 default)
                            fix: draw the silk as wide as the fab's minimum, or set line_width to what the fab prints
                            input in1:ab89ab3b61de1eaa
  suggestion LAY-23 #cf4    silk lines over 1 open via: the line breaks at the hole, at x 107.5 y 102.5
                            board lay-23_silk_lines
                            vias = x 107.5 y 102.5 (pcb lay-23_silk_lines.kicad_pcb)
                            fix: move the silk or the via, or cover the via with solder mask
                            input in1:ec7b7b6d1a522058
  suggestion LAY-23 #art    designators nearer to another part than to their own: R2 (beside C1)
                            board lay-23_silk_lines
                            related: part C1, part R2
                            designators = R2 (beside C1) (pcb lay-23_silk_lines.kicad_pcb)
                            fix: move each designator beside its own part
                            input in1:d7b2706605d1fcf7
```

### `lay-23_silk_print`

<div class="berc-sheet" markdown>
![The test schematic lay-23_silk_print](../../assets/schematics/lay-23_silk_print.svg#only-light){ width="1096" }
![The test schematic lay-23_silk_print](../../assets/schematics/lay-23_silk_print-dark.svg#only-dark){ width="1096" }
</div>

```text
  suggestion LAY-23 #ye9    1 text on the silk lower than 1 mm, down to 0.7 mm: "INPUT 24V"
                            board lay-23_silk_print
                            lowest text = 0.7 mm (pcb lay-23_silk_print.kicad_pcb)
                            least height = 1 mm (derived LAY-23 default)
                            fix: make the text as high as the fab's minimum, or set text_height to what the fab prints
                            input in1:4bf285caf1d229de
  suggestion LAY-23 #5rn    1 text on the bottom side reading backwards: "BOTTOM"
                            board lay-23_silk_print
                            texts = "BOTTOM" (pcb lay-23_silk_print.kicad_pcb)
                            fix: bottom text is mirrored and top text is not: set the mirror flag, or move the text to its side
                            input in1:0a50c84c8b51119b
  suggestion LAY-23 #y33    Fixture:R_0603_SilkAcross (R1): silk lines on its own pads: the fab clips it there, or it is printed where solder goes
                            part R1
                            silk = on pads of R1 (pcb lay-23_silk_print.kicad_pcb)
                            fix: keep silk 0.2 mm clear of pads; move the text or the parts
                            input in1:bd120ffe7953e426
  suggestion LAY-23 #ekr    Fixture:R_0603 (R2): silk text on pads of C1: the fab clips it there, or it is printed where solder goes
                            part R2
                            related: part C1
                            silk = on pads of C1 (pcb lay-23_silk_print.kicad_pcb)
                            fix: keep silk 0.2 mm clear of pads; move the text or the parts
                            input in1:288678791addfaab
```

LAY-23 also fires on the test schematics of other checks: `lay-10_large_pad_paste`, `lay-11_tight_small_parts`, `lay-15_bodies_under_screws`, `lay-22_break_off_tabs`, `lay-22_castellated_and_vents`, `lay-22_tall_parts`, `lay-26_split_planes`, `lay-27_quad_spi`, `lay-27_return_vias`, `lay-28_pair_lengths`, `lay-30_line_resistors`, `lay-30_protection_order`, `lay-35_uneven_copper`, `lay-38_bodies_by_shape`, `lay-38_bodies_in_one_place`, `lay-38_made_to_stand_over`, `lay-41_plane_edge`, `lay-43_rmii_resistors`, `lay-43_series_parts`, `lay-47_under_a_bga`, `lay-6_hidden_marks`, `lib-11_diode_polarity`, `lib-12_missing_courtyard`, `lib-16_pins_and_pads`, `lib-18_mirrored_footprint`, `lib-18_tabbed_footprint`, `lib-20_board_footprint`, `lib-28_no_model_shown`, `lib-31_mount_attribute`, `lib-8_chip_pads`, `test-7_bodies_and_vias`, `test-7_tall_parts`, `test-8_pogo_needles`.

<!-- berc:generated-end -->
