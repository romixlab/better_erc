# `LVL-7` Part with several power rails and no banks defined

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | easy, depends on NET-5 |

**Data it needs:** graph, part classes, rails.

<!-- berc:facts-end -->

**Looks at.** Rails on each part's power pins.

**What it catches.** A part whose supply pins land on two or more different rails (VDD and VDDIO, VCCA and VCCB, VDDIO2) while nothing says which of them its signal pins follow.

**Why it matters.** Every level check in this category needs to know which supply a pin's thresholds follow. Without banks better_erc would have to guess, and the guess is wrong exactly on the parts where it matters: level translators, MCUs with a separate VDDIO2, sensors with a VDDIO.

**Example.** A translator symbol with VCCA on `+1V8` and VCCB on `+3V3` whose signal pins are named `IO1` to `IO4`: `LVL-1` and `LVL-2` cannot tell which side each is on.

**How to check.** Count distinct rails (`NET-5`) on the power pins of each part; with more than one and a signal pin whose supply is not known, report it, and report the level checks on its pins as not run (`DIAG-2`). The supply of a pin is known from the part data, or from its name on a part with VCCA and VCCB: `A1` follows VCCA and `B1` follows VCCB. Direction and enable pins are not asked, and neither are analog pins: inputs, outputs, sense, reference and compensation pins, and passive pins of no known use (`CAPA`) on a symbol that types its other lines as inputs or outputs. Supplies that no digital line follows do not count: analog, PLL and reference supplies, the backup battery beside VDD, a regulator's input, a display's panel drive, a core supply beside one named for the I/O, and a rail the part makes itself. Such a rail does count when a supply named for the I/O is on it (`VCCIO`, `VDDIO`, `IOVDD`, `VIO`): a USB bridge's `VCCIO` on its own `3V3OUT`. A part with an isolation barrier (an isolator, an isolated transceiver or gate driver) has a supply for each side by design, so it is reported only with more rails than sides: with VCC and VIO on its logic side next to the supply of its bus side. The sides are counted by its grounds, at least two.

**Fix.** Add bank data to the library part (a pin property, a units-per-bank symbol, or a pin file via `IMP-10`).

**References.** AN4899 §5.2.2 (pins supplied from several rails); SN74LVC2T45 (VCCA/VCCB referenced pins).

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only LVL-7` reports on it.

### `lvl-7_supplies_without_signals`

<div class="berc-sheet" markdown>
![The test schematic lvl-7_supplies_without_signals](../../assets/schematics/lvl-7_supplies_without_signals.svg#only-light){ width="1736" }
![The test schematic lvl-7_supplies_without_signals](../../assets/schematics/lvl-7_supplies_without_signals-dark.svg#only-dark){ width="1736" }
</div>

```text
  warning    LVL-7 #d71     U2 is supplied from 2 rails (+1V8, +3V3) and nothing says which supply its signal pins follow
                            net +1V8, net +3V3, part U2
                            fix: add bank data to the library part (a pin property, a unit per bank, or a pin file via IMP-10)
  warning    LVL-7 #bg8     U4 is supplied from 2 rails (+1V8, +3V3) and nothing says which supply its signal pins follow
                            net +1V8, net +3V3, part U4
                            fix: add bank data to the library part (a pin property, a unit per bank, or a pin file via IMP-10)
  warning    LVL-7 #gn5     U5 is supplied from 2 rails (+3V3_USB, +5V) and nothing says which supply its signal pins follow
                            net +3V3_USB, net +5V, part U5
                            fix: add bank data to the library part (a pin property, a unit per bank, or a pin file via IMP-10)
```

LVL-7 also fires on the test schematics of other checks: `boot-3_module_straps`, `conn-1_bare_lines`, `conn-3_one_way_on_bus`, `conn-4_no_ground`, `conn-9_two_way_on_logic`, `dec-7_caps_per_sheet`, `hs-4_pair_asymmetry`, `i2c-14_push_pull_translator`, `i2c-18_internal_pull_ups`, `i2c-18_isolated_segment`, `i2c-18_weak_internal_pull_ups`, `i2c-19_segment_pull_ups_off`, `i2c-22_several_masters`, `i2c-5_address_collision`, `i2c-7_segments`, `io-16_outside_supply`, `lay-12_spokes`, `lvl-3_dead_weight_translators`, `lvl-6_free_bank`, `lvl-6_shared_free_pins`, `mem-1_sd_pull_ups`, `mem-6_emmc_supply_and_reset`, `pas-4_backup_leakage`, `pin-4_small_cells`, `seq-13_supply_levels`, `ser-12_swapped_bus_lines`, `ser-13_can_termination_place`, `ser-14_can_split_termination`, `ser-15_can_mode_pins`, `ser-16_can_fd_data_rate`, `ser-17_logic_supply`, `ser-1_uart_not_crossed`, `ser-23_bus_ground`, `ser-25_termination_without_power`, `ser-3_can_termination_switch`, `short-2_name_collision`, `short-5_unused_functions`.

<!-- berc:generated-end -->
