# `BOM-3` Mixed part sizes or mounting types on one board

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-done">●</span> done | easy, depends on netlist |

**Data it needs:** graph, part classes, fitted parts.

<!-- berc:facts-end -->

**Looks at.** Footprints (package, mount type).

**What it catches.** A report of assembly mixes that cost money: through-hole parts on an otherwise SMT board, one 0201 among 0603s, one connector family different from the rest, parts on both sides.

**Why it matters.** Each mix can add a process step: a single THT part means wave or selective soldering or a hand step; a second passive size means more nozzles and feeders; a part on the bottom side means a second reflow pass. Often the odd part is there by accident and has an SMT or same-size twin.

**Example.** A Y-rated capacitor footprint far bigger than needed, or a few 0402 parts on a board meant for hand assembly.

**How to check.** Group footprints by package size and mount type from the footprint name or library data; report minorities. better_erc (`erc_checks/src/bom/bom_3.rs`, `erc_analysis::package`) reads each fitted part's footprint: the chip case size (`R_0402_1005Metric` is 0402), SMD or through-hole and the side (board file). With the board file, the pads give the mount type: through-hole only when a soldered pin is a plated through-hole pad, so thermal vias and shell pegs do not count (`LIB-31` lists them). Without it, or for a footprint left out of the BOM, the footprint's attribute or name gives it. Among the fitted parts it reports the minority mount type, each minority case size, each minority connector family (the footprint name up to its part number, with the pitch: `JST_PH P2.00mm`, `PinHeader P2.54mm`; only connectors whose family is a choice, not USB, HDMI, RJ45, card or coax), and the minority side; a minority is a group of at most `minority` (0.2) of its kind. Test points, net ties, the pads of a Tag-Connect cable and parts out of the BOM are left out: nobody places them. Each of the four aspects (mount, case size, connector family, side) gives one finding that lists its minorities. A part in two minorities (a THT header that is also the odd family) is one finding.

When the project file states how the board is mounted (`mounting` in `[intent]`), a part mounted another way is a finding of its own. The mix that `mounting` accepts, for example through-hole connectors with `smd_tht_connectors`, is toned down and still listed.

**Fix.** Pick an SMT or same-size alternative where it exists; if a mix stays, plan the assembly step for it.

**References.** Catalogue `LAY-11`.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."BOM-3"]`, or for one run with `--set BOM-3.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `BOM-3.minority` | 0.2 ratio | a group of parts at most this share of its kind (mount type, case size, connector family, side) is a minority |

## Facts about the board

What `[intent]` in the [project file](../../project-file.md#say-what-kind-of-board-it-is) states changes this check. A severity or a value set for the check under `[checks]` wins.

| Fact | Effect | Reason |
|---|---|---|
| `stage = "study"` | one severity lower for a mix, not for a part mounted another way than `mounting` states | a few boards are made, and soldered by hand |
| `mounting` | one severity lower for the mix of through-hole and surface mount parts; a part mounted another way than stated is a finding of its own that keeps the severity | the way of mounting is decided |

Why this hides no damage: every part works mounted the way it is.

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only BOM-3` reports on it.

### `bom-3_assembly_mix`

<div class="berc-sheet" markdown>
![The test schematic bom-3_assembly_mix](../../assets/schematics/bom-3_assembly_mix.svg#only-light){ width="1336" }
![The test schematic bom-3_assembly_mix](../../assets/schematics/bom-3_assembly_mix-dark.svg#only-dark){ width="1336" }
</div>

```text
  suggestion BOM-3 #75t     1 part THT (J4) among 7 SMD; 1 connector of the family PinHeader P2.54mm (J4) among 4 JST_PH P2.00mm
                            part J4
                            minority = 0.2 (derived BOM-3 default)
                            fix: pick an SMD (or through-hole) twin where one exists; if the mix stays, plan the extra soldering step; use the board's common connector family where the mating side allows
  suggestion BOM-3 #gy3     1 part in case 0201 (R7) among 6 0402
                            part R7
                            minority = 0.2 (derived BOM-3 default)
                            fix: move them to the common case size unless a power, voltage or DC-bias rating needs it
```

### `bom-3_grouped`

<div class="berc-sheet" markdown>
![The test schematic bom-3_grouped](../../assets/schematics/bom-3_grouped.svg#only-light){ width="1555" }
![The test schematic bom-3_grouped](../../assets/schematics/bom-3_grouped-dark.svg#only-dark){ width="1555" }
</div>

```text
  suggestion BOM-3 #nna     1 part in case 0603 (R13) and 1 part in case 0805 (R14) among 12 0402
                            part R13, part R14
                            minority = 0.2 (derived BOM-3 default)
                            fix: move them to the common case size unless a power, voltage or DC-bias rating needs it
```

BOM-3 also fires on the test schematics of other checks: `bom-19_odd_one_out`, `bom-1_different_parts`, `bom-2_second_ratings`, `bom-4_resistor_arrays`, `conn-18_supply_next_to_ground`, `conn-5_ground_per_pair`, `conn-7_turned_plugs`, `lay-11_tight_small_parts`, `lay-12_spokes`, `lay-13_sliver_contacts`, `lay-16_vias_and_pours`, `lay-17_far_capacitor`, `lay-17_tracks`, `lay-18_way_to_chip`, `lay-22_board_edge`, `lay-22_zone_fill`, `lay-28_pair_lengths`, `lay-31_hot_loops`, `lay-34_vias_in_pads`, `lay-35_uneven_copper`, `lay-38_bodies_in_one_place`, `lay-38_made_to_stand_over`, `lay-3_uneven_courtyards`, `lay-43_series_parts`, `lay-46_holes_and_leads`, `lib-12_missing_courtyard`, `lib-18_mirrored_footprint`, `lib-18_tabbed_footprint`, `lib-22_missing_model`, `lib-23_model_off_courtyard`, `lib-24_bare_pad`, `lib-25_scaled_model`, `lib-27_turned_model`, `lib-28_no_model_shown`, `lib-6_package_vs_footprint`, `lib-8_chip_pads`, `pas-17_stiff_capacitors`, `pas-19_resistor_ahead_of_clamp`, `pas-23_high_voltage_divider`, `pas-28_ntc_self_heating`, `pas-42_input_filters`, `pas-43_parts_that_cannot_exist`, `rate-1_capacitor_voltage`, `rate-29_zero_ohm_current`, `rate-2_resistor_power`, `rate-2_supply_shunts`, `short-4_power_rating`, `test-7_tall_parts`.

<!-- berc:generated-end -->
