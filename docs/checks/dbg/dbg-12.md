# `DBG-12` No 0R series resistor where one would help debugging

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress | judgement, depends on netlist (candidates only |

**Missing:** signals that may need inverting; nets to a part that is new to the team.

**Data it needs:** graph, part classes, rails, pin roles, signal following.

<!-- berc:facts-end -->

**Looks at.** The channels of level translators and the strap pins of ICs, with the resistor and jumper footprints on their nets, fitted or not.

**What it catches.** Places where a 0 Ω footprint would make a later fix cheap, beyond the fixed rules of `DBG-9`, `DBG-10` and `DBG-11`: a signal that may need inverting, a strap that may need the other level, a level shifter that may need bypassing.

**Why it matters.** The cheapest rework is fitting or removing a part that is already on the board. Which nets are uncertain is a judgement on the design's risk, not a rule: a new part, an unclear datasheet, a protocol the team has not used.

**Example.** A board has unpopulated 0 Ω footprints that bypass its TXS0102 level shifter. When the shifter turns out to be weak for push-pull signals, the bypass is the obvious fallback.

**How to check.** better_erc lists candidates for a reviewer or an LLM to rank; the decision stays with a person. All places of a board are one candidate that names the parts. There are two kinds:

- a channel in use of a translator that finds the direction by itself or is a pass gate, with no resistor or jumper footprint from one side to the other. An array that only pulls up both sides is no such footprint. A translator with a direction pin and a buffer are left out.
- a strap pin that is tied straight to a rail or ground, with no resistor between. A strap with a pull is left out, because that resistor can move.

A signal that may need inverting, and a net to a part that is new to the team, are not in a schematic.

**Fix.** Add the footprints the reviewer picks, DNP by default where the straight path is the expected one.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only DBG-12` reports on it.

### `dbg-12_pull_up_array`

<div class="berc-sheet" markdown>
![The test schematic dbg-12_pull_up_array](../../assets/schematics/dbg-12_pull_up_array.svg#only-light){ width="1401" }
![The test schematic dbg-12_pull_up_array](../../assets/schematics/dbg-12_pull_up_array-dark.svg#only-dark){ width="1401" }
</div>

```text
  suggestion DBG-12 #nmq    places where a change after assembly takes a wire or a cut trace: no footprint bypasses a channel of U1
                            part U1
                            related: pin U1.4, pin U1.5, pin U1.6, pin U1.7
                            fix: an unfitted 0 Ω footprint across a translator channel, where both sides stand the higher level
```

### `dbg-12_rework_footprints`

<div class="berc-sheet" markdown>
![The test schematic dbg-12_rework_footprints](../../assets/schematics/dbg-12_rework_footprints.svg#only-light){ width="2116" }
![The test schematic dbg-12_rework_footprints](../../assets/schematics/dbg-12_rework_footprints-dark.svg#only-dark){ width="2116" }
</div>

```text
  suggestion DBG-12 #0rw    places where a change after assembly takes a wire or a cut trace: no footprint bypasses a channel of U1; no resistor to move between a rail or ground and U3.3 (BOOT0)
                            part U1, part U3
                            related: pin U1.4, pin U1.5, pin U1.6, pin U1.7, pin U3.3
                            fix: an unfitted 0 Ω footprint across a translator channel, where both sides stand the higher level; a resistor from an uncertain strap to the level in use, and an unfitted footprint to the other
```

DBG-12 also fires on the test schematics of other checks: `bkf-10_translator_pull_ups`, `boot-1_floating_boot_pin`, `boot-3_wrong_boot_level`, `boot-5_no_bootloader_entry`, `boot-6_blocked_bootloader`, `dec-7_caps_per_sheet`, `hs-3_buffered_clock`, `i2c-14_push_pull_translator`, `i2c-18_internal_pull_ups`, `i2c-18_isolated_segment`, `i2c-18_weak_internal_pull_ups`, `i2c-19_segment_pull_ups_off`, `i2c-1_pull_ups_on_linked_board`, `i2c-22_several_masters`, `i2c-5_address_collision`, `i2c-5_same_address_on_linked_board`, `i2c-7_segments`, `lvl-11_loaded_shifters`, `lvl-11_receiver_pulls`, `lvl-13_output_enables`, `lvl-1_foreign_pull_ups`, `lvl-3_dead_weight_translators`, `lvl-3_inner_pull_ups`, `lvl-5_one_way_signals`, `lvl-7_several_rails`, `rail-5_own_supply_off`, `short-2_name_collision`, `short-5_fixture_short`, `short-6_io_tied_to_rail`.

<!-- berc:generated-end -->
