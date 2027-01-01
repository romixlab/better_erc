# `LAY-21` Silk without revision, date code or serial blank

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on TOOL-3 |

**Missing:** the board file's own title block, and logos drawn as shapes.

**Data it needs:** graph, layout, board silk, board texts, board outline.

<!-- berc:facts-end -->

**Looks at.** The board's own texts on silk, bare copper and solder mask, its silk rectangles, and the revision in the schematic's title block.

**What it catches.** A board with no revision or no date code that can be read on it, and, where the project asks for one, no place for a serial number and the assembly revision.

**Why it matters.** Boards outlive their documentation. A board on the bench with no revision on it makes every bug report ambiguous; a board with no field for a serial number cannot be traced to its test results or rework history. Rev A, rev B and a reworked rev A look the same without it.

**Example.** A board whose silk shows the project name only: two revisions in the lab, a rework on some rev A units, and no way to tell which board a measurement came from without reading the BOM differences.

**How to check.** Read the visible texts on silk, copper and mask: board texts, and those of footprints without pads, which are labels. Text variables of the project are replaced.

- **Revision:** `Rev`, `V2`, a variable such as `${REVISION}`, a board number with its letter (`XY310C`), but no voltage (`VIN24V`), or the title block's revision after the board's name.
- **Date:** a month with a number, a date in digits, a year, or a variable such as `${ISSUE_DATE}`.
- **Serial number:** a field labelled `S/N` or `Serial`, or a silk rectangle of at least `blank`. A rectangle drawn as four lines or as an area counts when no pad is in it. It is asked for only with `serial = "required"` under `[checks."LAY-21"]`.

One finding lists what is missing. A variable without a known value may print a revision or a date, so it counts as both. A logo drawn as a shape cannot be read. The check does not run on an IPC-2581 or ODB++ file that draws its texts as lines without the words. An ODB++ job does not say which texts and rectangles belong to a part, so there those of the parts count too. A board file without an outline or without parts is a draft and is not looked at. The 40 mm² of `blank` is a chosen value.

**Fix.** Board name and revision on the silk (from the project's title block variables so they stay in sync), a date code, and a blank rectangle for serial number and assembly revision.

**References.** KiCad PCB "Board setup" (text variables) ([docs.kicad.org/9.0/en/pcbnew](https://docs.kicad.org/9.0/en/pcbnew/pcbnew.html#board_setup)).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."LAY-21"]`, or for one run with `--set LAY-21.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `LAY-21.serial` | `optional` | whether a board needs a place for a serial number and its assembly revision |
| `LAY-21.blank` | 40 mm² | area from which a rectangle on the silk is a blank to write on |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only LAY-21` reports on it.

### `lay-21_no_revision`

<div class="berc-sheet" markdown>
![The test schematic lay-21_no_revision](../../assets/schematics/lay-21_no_revision.svg#only-light){ width="110" }
![The test schematic lay-21_no_revision](../../assets/schematics/lay-21_no_revision-dark.svg#only-dark){ width="110" }
</div>

```text
  suggestion LAY-21 #3q4    the board's texts on silk, copper and mask have no revision and no date code
                            board lay-21_no_revision
                            missing = no revision and no date code (pcb lay-21_no_revision.kicad_pcb)
                            serial = optional (derived LAY-21 default)
                            fix: print the board's name and revision from text variables (${REVISION}, ${ISSUE_DATE}), a date code, and a blank rectangle for the serial number and assembly revision
```

LAY-21 also fires on the test schematics of other checks: `ana-23_kelvin_lines`, `bom-24_fresh_exports`, `bom-24_old_exports`, `lay-10_small_openings`, `lay-12_spokes`, `lay-14_barrier_distance`, `lay-14_barrier_inside`, `lay-14_voltage_distance`, `lay-15_bodies_under_screws`, `lay-15_mounting_holes`, `lay-16_narrow_supply_tracks`, `lay-16_vias_and_pours`, `lay-17_far_capacitor`, `lay-17_tracks`, `lay-18_keepouts`, `lay-18_load_capacitors`, `lay-18_way_to_chip`, `lay-1_flags_and_copies`, `lay-22_board_edge`, `lay-22_break_off_tabs`, `lay-22_castellated_and_vents`, `lay-22_tall_parts`, `lay-22_zone_fill`, `lay-23_silk_lines`, `lay-24_no_stackup`, `lay-24_stackup_stated`, `lay-25_hot_diode`, `lay-25_hot_neighbours`, `lay-25_hot_switches`, `lay-25_two_outputs`, `lay-26_split_planes`, `lay-27_quad_spi`, `lay-27_return_vias`, `lay-28_pair_lengths`, `lay-29_bus_lengths`, `lay-30_line_resistors`, `lay-30_protection_order`, `lay-31_hot_loops`, `lay-32_feedback_tracks`, `lay-33_exposed_pads`, `lay-34_filling_not_stated`, `lay-34_vias_in_pads`, `lay-35_uneven_copper`, `lay-36_closed_pads`, `lay-37_at_the_limits`, `lay-37_below_the_limits`, `lay-38_bodies_by_shape`, `lay-38_bodies_in_one_place`, `lay-38_made_to_stand_over`, `lay-39_connector_facing`, `lay-39_narrow_slots`, `lay-40_flex_tail`, `lay-41_plane_edge`, `lay-41_quad_spi`, `lay-42_clock_beside_cable`, `lay-42_lines_and_pairs`, `lay-43_rmii_resistors`, `lay-43_series_parts`, `lay-44_long_lines`, `lay-45_stubs`, `lay-46_holes_and_leads`, `lay-47_under_a_bga`, `lay-4_cut_ground_planes`, `lay-4_split_power_plane`, `lay-4_two_ground_planes`, `lay-5_ground_fingers`, `lay-5_ground_islands`, `lay-5_ground_stitching`, `lay-5_touching_fills`, `lay-6_mark_past_the_edge`, `lay-9_one_tooling_hole`, `lib-9_free_holes`, `pas-32_inductor_pairs`, `pas-32_stray_fields`, `test-7_bodies_and_vias`, `test-7_small_and_close_points`, `test-7_tall_parts`, `wire-19_open_drc`.

<!-- berc:generated-end -->
