# `BOM-1` Resistor or capacitor values a step apart

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-done">●</span> done | easy, depends on `IMP-6` |

**Data it needs:** graph, part classes, values.

<!-- berc:facts-end -->

**Looks at.** Parsed values (`IMP-6`), the role of each part.

**What it catches.** Two values one E-series step apart (33 Ω and 39 Ω, 4.7 kΩ and 5.1 kΩ, 1 µF and 2.2 µF) in roles where either would do.

**Why it matters.** Every distinct value is a BOM line, a feeder on the pick-and-place machine, a reel to stock and a chance for the wrong reel. Where the exact value does not matter (pull-ups, LED resistors, series terminations, bulk decoupling), merging them is free. Where it does matter (dividers, filters) the finding is noise and is waived.

**Example.** A board has one 33 Ω and one 39 Ω series resistor of the same size and rating. If either value works in both places, the BOM loses a line.

**How to check.** Collect values per class (`IMP-6`), find pairs one step apart in the E24 or E96 grid and report them with their designators; a role filter (pull-up, series, decoupling) cuts the noise. better_erc (`erc_checks/src/bom/bom_1.rs`) takes the distinct values of the fitted resistors and of the fitted capacitors and reports two values one step apart in the smallest series that has both (`ESeries::steps`): 33 Ω and 39 Ω in E12, 4.7 kΩ and 5.1 kΩ in E24, 4.99 kΩ and 5.11 kΩ in E96, 1 µF and 2.2 µF in E3, with the parts of both. The role filter waits for pin roles (`NET-7`); until then every pair is listed and the ones in dividers and filters are waived.

Two values can become one only if one part can replace both. better_erc therefore pairs only parts of one kind: the same case size, power rating, voltage rating, tolerance and dielectric. The case size comes from the `Package` field, else from the footprint name. The ratings come from the `Power`, `Voltage`, `Tolerance` and `Dielectric` fields, else from the board's defaults (`DEFAULT_R_POWER` and the others), else from the value text (`100nF 50V X7R`). A property that one part states and the other does not also keeps them apart. For example, a 1 kΩ 0402 63 mW resistor and a 1.2 kΩ 0805 500 mW resistor are never paired, and neither are a 1 µF 6.3 V and a 2.2 µF 25 V capacitor in one case. A polarized capacitor (electrolytic, tantalum, polymer, hybrid) and a non-polarized one are never paired either. The finding names the shared case size (`in 0402`). Values that follow each other (2.2 kΩ, 2.7 kΩ and 3.3 kΩ) are one finding, not one per pair.

**Fix.** Pick one value where the circuit allows; leave dividers and filters alone.

**References.** E series (step sizes per series).

<!-- berc:generated (written by `just book`) -->

## Facts about the board

What `[intent]` in the [project file](../../project-file.md#say-what-kind-of-board-it-is) states changes this check. A severity or a value set for the check under `[checks]` wins.

| Fact | Effect | Reason |
|---|---|---|
| `stage = "study"` | one severity lower | a few boards are made, so the count of different parts costs little |

Why this hides no damage: close values are each right where they are.

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only BOM-1` reports on it.

### `bom-1_different_parts`

<div class="berc-sheet" markdown>
![The test schematic bom-1_different_parts](../../assets/schematics/bom-1_different_parts.svg#only-light){ width="1233" }
![The test schematic bom-1_different_parts](../../assets/schematics/bom-1_different_parts-dark.svg#only-dark){ width="1233" }
</div>

```text
  suggestion BOM-1 #y25     resistors 1 kΩ (R1) and 2.2 kΩ (R3) in 0402 are one E3 step apart: could they be one value?
                            part R1, part R3
                            fix: pick one value where the circuit allows (pull-ups, LED resistors, series terminations, bulk decoupling); leave dividers and filters alone
  suggestion BOM-1 #e5w     resistors 10 kΩ (R5) and 12 kΩ (R6) in 0402 are one E12 step apart: could they be one value?
                            part R5, part R6
                            fix: pick one value where the circuit allows (pull-ups, LED resistors, series terminations, bulk decoupling); leave dividers and filters alone
```

### `bom-1_values_a_step_apart`

<div class="berc-sheet" markdown>
![The test schematic bom-1_values_a_step_apart](../../assets/schematics/bom-1_values_a_step_apart.svg#only-light){ width="1232" }
![The test schematic bom-1_values_a_step_apart](../../assets/schematics/bom-1_values_a_step_apart-dark.svg#only-dark){ width="1232" }
</div>

```text
  suggestion BOM-1 #8re     capacitors 1 µF (C1) and 2.2 µF (C2) in 0402 are one E3 step apart: could they be one value?
                            part C1, part C2
                            fix: pick one value where the circuit allows (pull-ups, LED resistors, series terminations, bulk decoupling); leave dividers and filters alone
  suggestion BOM-1 #f1c     resistors 33 Ω (R1) and 39 Ω (R2) in 0402 are one E12 step apart: could they be one value?
                            part R1, part R2
                            fix: pick one value where the circuit allows (pull-ups, LED resistors, series terminations, bulk decoupling); leave dividers and filters alone
  suggestion BOM-1 #5f8     resistors 4.7 kΩ (R3) and 5.1 kΩ (R4) in 0402 are one E24 step apart: could they be one value?
                            part R3, part R4
                            fix: pick one value where the circuit allows (pull-ups, LED resistors, series terminations, bulk decoupling); leave dividers and filters alone
```

### `bom-1_values_in_a_row`

<div class="berc-sheet" markdown>
![The test schematic bom-1_values_in_a_row](../../assets/schematics/bom-1_values_in_a_row.svg#only-light){ width="591" }
![The test schematic bom-1_values_in_a_row](../../assets/schematics/bom-1_values_in_a_row-dark.svg#only-dark){ width="591" }
</div>

```text
  suggestion BOM-1 #4dx     resistors 2.2 kΩ (R1), 2.7 kΩ (R2) and 3.3 kΩ (R3) in 0402 are each one E-series step from another: could some of them be one value?
                            part R1, part R2, part R3
                            fix: pick one value where the circuit allows (pull-ups, LED resistors, series terminations, bulk decoupling); leave dividers and filters alone
```

BOM-1 also fires on the test schematics of other checks: `ana-13_adc_full_scale`, `ana-16_gain_resistor_range`, `ana-20_analog_input_rating`, `ana-22_bias_to_supply`, `ana-6_common_mode_range`, `ana-8_input_beyond_supply`, `bat-1_bare_cells`, `bat-6_low_lockout`, `bat-6_restart_loop`, `bkf-12_pull_ups_to_switched_rail`, `bkf-9_driven_while_off`, `bom-10_values`, `bom-16_precision_tolerance`, `bom-17_order_codes`, `bom-18_left_out`, `bom-19_odd_one_out`, `bom-4_placement`, `bom-4_resistor_arrays`, `boot-10_fpga_configuration_pins`, `boot-10_mode_pins`, `boot-3_wrong_boot_level`, `boot-7_flash_on_second_select`, `boot-9_loaded_straps`, `clk-8_crystal_load`, `conn-13_mirrored_mezzanine`, `dbg-13_card_without_warning`, `dbg-13_watched_input`, `dbg-15_builds`, `dbg-16_heartbeat_led`, `dbg-20_stuck_bus`, `dbg-6_unmeasured_rails`, `dec-13_set_resistors`, `dec-5_filter_capacitors`, `dec-6_bulk_capacitance`, `dec-6_set_frequency`, `dec-7_regulator_terminals`, `draw-36_port_section`, `draw-48_block_notes`, `draw-57_cells_in_a_row`, `draw-57_repeated_circuit`, `drv-11_body_diodes`, `drv-12_base_resistor`, `drv-13_switched_ground`, `drv-15_shunt_and_bipolar`, `drv-22_parallel_leds`, `drv-23_parallel_gates`, `drv-24_braking_energy`, `drv-4_charge_pump_gates`, `drv-7_half_bridge_snubber`, `drv-7_integrated_switches`, `err-1_errata_in_the_circuit`, `eth-12_software_clocks`, `eth-4_phy_address`, `gnd-1_regulator_grounds`, `hs-16_coupled_inputs`, `hs-1_capacitor_values`, `hs-1_values_by_bus`, `hs-4_pair_partners`, `i2c-10_non_equal_pull_ups`, `i2c-12_smbus_devices`, `i2c-17_address_straps`, `i2c-1_pull_ups_on_linked_board`, `i2c-4_pull_up_to_signal`, `i2c-5_open_straps`, `i2c-7_segments`, `i2c-8_weak_pull_ups`, `io-11_line_switches`, `io-16_pull_up_and_down`, `io-17_pull_window`, `io-8_series_pull`, `io-9_bootloader_outputs`, `lay-31_hot_loops`, `lay-32_feedback_tracks`, `leak-2_pins_into_other_domains`, `leak-4_closed_contacts`, `leak-7_battery_dividers`, `logic-6_pin_currents`, `lvl-10_high_output_levels`, `lvl-15_mosfet_on_fast_lines`, `lvl-16_default_output`, `lvl-1_foreign_pull_ups`, `lvl-2_low_output_levels`, `lvl-6_free_bank`, `lvl-9_line_switches`, `mem-11_eeprom_write_protect`, `mem-8_ddr_zq`, `mem-9_vref_vtt`, `mux-5_debug_pins_reused`, `mux-8_tolerant_pins`, `mux-9_module_pins`, `pas-16_ceramic_bulk`, `pas-1_datasheet_kind`, `pas-21_unrated_safety_capacitors`, `pas-22_resistor_drift`, `pas-23_high_voltage_divider`, `pas-23_unknown_voltage`, `pas-26_antenna_line`, `pas-28_ntc_self_heating`, `pas-33_self_resonance`, `pas-34_beads_as_inductors`, `pas-35_undamped_beads`, `pas-37_flyback_transformer`, `pas-38_dcr_sensing`, `pas-3_soft_start_leakage`, `pas-41_wasted_precision`, `pas-42_input_filters`, `pas-5_megohm_dividers`, `pas-6_timing_capacitors`, `pin-14_ringing_inputs`, `pin-16_restart_loop`, `pin-16_sagging_inputs`, `pin-4_unfused_inputs`, `pin-6_unfiltered_inputs`, `pin-7_limited_source`, `rail-15_negative_ground`, `rail-16_soft_start_maximum`, `rail-19_unfiltered_analog_supply`, `rail-21_derated_output_caps`, `rail-23_sibling_frequencies`, `rail-6_current_limit`, `rate-22_zener_power`, `rate-23_optocoupler_drive`, `rate-24_led_reverse_voltage`, `rate-27_resistor_pulses`, `rate-28_inductor_heating`, `rate-2_resistor_power`, `rate-7_led_brightness`, `rf-1_tuning_network`, `rf-3_dc_blocks`, `rf-8_dc_feeds`, `seq-3_card_supply`, `seq-4_soft_start`, `seq-5_bleeder`, `seq-6_hard_turn_on`, `ser-22_parasitic_power`, `ser-23_bus_ground`, `ser-2_chip_select_grounded`, `short-4_rating_by_value`, `short-5_fixture_short`, `test-4_bootstrap_nodes`, `usb-13_vbus_sense`, `usb-14_hub_port_power`, `usb-14_hub_power_modes`, `usb-18_cc_protection`, `usb-5_device_bulk`, `usb-6_host_bulk`.

<!-- berc:generated-end -->
