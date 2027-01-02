# `NAME-5` Gap in a designator series

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-done">●</span> done | easy, depends on netlist |

**Data it needs:** graph.

<!-- berc:facts-end -->

**Looks at.** Reference designators.

**What it catches.** Gaps in the numbering of a designator series (R1-R12, R14-R20: no R13) on a first revision or a board that is not part of a family.

**Why it matters.** On a first revision a gap usually means a deleted part, and sometimes a part deleted by mistake; it also makes the BOM look incomplete to the assembler, who asks. On later revisions gaps are normal and wanted: re-annotating would renumber parts and break every document that refers to them.

**Example.** A rev A board whose resistors run R1-R40 with R17 missing: a pull-up was deleted while moving a block and never placed again.

**How to check.** Per prefix and per sheet block (`NAME-6`), list missing numbers; only on a first revision (`A`, `1`, or none stated), or on every one with `later_revisions = "report"` in the project file.

**Fix.** Re-annotate before the first release; afterwards keep gaps and document removals in the change list.

**References.** KiCad Eeschema "Annotation tool"; Wikipedia, Reference designator.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."NAME-5"]`, or for one run with `--set NAME-5.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `NAME-5.later_revisions` | `keep` | keep: a board past its first revision keeps its gaps, as the numbers of removed parts are not used again; report: its gaps are listed too |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only NAME-5` reports on it.

### `name-5_designator_gaps`

<div class="berc-sheet" markdown>
![The test schematic name-5_designator_gaps](../../assets/schematics/name-5_designator_gaps.svg#only-light){ width="2075" }
![The test schematic name-5_designator_gaps](../../assets/schematics/name-5_designator_gaps-dark.svg#only-dark){ width="2075" }
</div>

```text
  suggestion NAME-5 #eny    R1-R5: R3 missing
                            part R2, part R4
                            related: part R1, part R5
                            revision = A (sch name-5_designator_gaps.kicad_sch)
                            fix: re-annotate before the first release; afterwards keep gaps and note removals in the change list
```

NAME-5 also fires on the test schematics of other checks: `ana-13_separate_adc`, `ana-15_shunt_range`, `ana-16_gain_resistor_range`, `ana-27_battery_shunt`, `ana-27_stated_direction`, `ana-9_capacitive_loads`, `bat-1_bare_cells`, `bat-5_battery_polarity`, `bat-6_low_lockout`, `bat-6_restart_loop`, `bat-7_gauge_sense_leg`, `bkf-10_translator_pull_ups`, `bkf-11_vbus_on_rail`, `bkf-12_pull_ups_to_switched_rail`, `bkf-4_live_output`, `bom-16_limit_shunts`, `bom-18_left_out`, `bom-7_bring_up_parts`, `boot-11_late_straps`, `boot-8_waiting_hubs`, `clk-19_crystal_tolerance`, `clk-1_usb_can_without_crystal`, `clk-22_spread_spectrum`, `clk-9_heavy_crystal`, `conn-11_contact_current`, `conn-20_floating_frames`, `dbg-12_rework_footprints`, `dbg-13_card_without_warning`, `dbg-19_target_voltage`, `dbg-25_two_hosts`, `dbg-28_debug_line_capacitors`, `dbg-28_shared_debug_lines`, `dbg-5_silent_flags`, `dbg-6_unmeasured_rails`, `dec-5_internal_supply`, `dec-6_bulk_capacitance`, `dec-6_set_frequency`, `dec-9_bead_current`, `draw-18_dense_sheet`, `draw-31_one_without`, `draw-40_part_placement`, `draw-52_label_islands`, `draw-57_cells_in_a_row`, `draw-7_wire_through_body`, `drv-14_fan_connector`, `drv-15_no_dead_time`, `drv-16_bootstrap`, `drv-21_gate_with_diodes`, `drv-24_braking_energy`, `drv-25_relay_contacts`, `drv-26_changeover_contacts`, `err-1_errata_in_the_circuit`, `err-1_mcu_errata`, `eth-12_reset_before_clock`, `eth-12_software_clocks`, `eth-2_rgmii_delay`, `eth-5_bob_smith`, `gnd-1_regulator_grounds`, `gnd-1_split_grounds`, `gnd-2_isolated_converters`, `gnd-5_optocoupler_one_ground`, `hs-14_source_side`, `hs-16_coupled_inputs`, `hs-1_values_by_bus`, `i2c-16_reserved_address`, `i2c-20_clock_stretching`, `i2c-21_bus_capacitance`, `i2c-2_multiple_pull_ups`, `i2c-6_coarse_connectors`, `io-18_button_debounce`, `io-4_bridges_and_switches`, `io-4_default_states`, `io-4_shared_enable`, `io-9_bootloader_outputs`, `io-9_fought_outputs`, `lay-31_hot_loops`, `lay-32_feedback_tracks`, `lay-42_lines_and_pairs`, `leak-5_battery_leds`, `lib-11_transistor_pads`, `logic-1_contradicting_outputs`, `logic-4_register_total`, `logic-4_total_current`, `logic-5_switched_supply`, `logic-6_pin_currents`, `logic-7_fan_tach`, `lvl-11_loaded_shifters`, `lvl-16_default_output`, `lvl-3_dead_weight_translators`, `lvl-4_translator_pull_ups`, `lvl-5_one_way_signals`, `lvl-8_shifted_ground`, `mem-12_card_power`, `mem-6_emmc_supply_and_reset`, `mem-8_ddr_zq`, `mem-9_vref_vtt`, `mux-2_pin_lacks_function`, `mux-7_signal_on_two_pins`, `mux-8_tolerant_pins`, `name-12_designators`, `name-6_per_sheet_designators`, `name-8_moving_rails`, `name-8_set_over_i2c`, `pas-13_output_capacitors`, `pas-16_ceramic_bulk`, `pas-1_converter_parts`, `pas-1_datasheet_kind`, `pas-25_sense_terminals`, `pas-29_inrush_bypass`, `pas-2_set_pin_leakage`, `pas-30_ferrite_saturation`, `pas-31_core_loss`, `pas-32_inductor_pairs`, `pas-33_self_resonance`, `pas-34_beads_as_inductors`, `pas-35_undamped_beads`, `pas-37_flyback_transformer`, `pas-38_dcr_sensing`, `pas-39_thermal_ageing`, `pas-3_soft_start_leakage`, `pas-42_input_filters`, `pas-4_backup_leakage`, `pas-5_megohm_dividers`, `pin-11_series_switches`, `pin-14_ringing_inputs`, `pin-16_restart_loop`, `pin-16_sagging_inputs`, `pin-1_reversed_inputs`, `pin-2_fuse_inrush`, `pin-5_unclamped_inputs`, `pin-7_fuse_load`, `pin-7_limited_source`, `rail-10_bootstrap_capacitors`, `rail-11_feedback_sense_point`, `rail-12_on_time_and_duty`, `rail-13_disabled_boost`, `rail-15_enables_held_off`, `rail-15_negative_ground`, `rail-16_soft_start_and_timing`, `rail-20_reference_inputs`, `rail-21_derated_output_caps`, `rail-22_inductor_values`, `rail-23_sibling_frequencies`, `rail-24_open_enables`, `rail-26_slow_rectifiers`, `rail-27_power_selectors`, `rail-3_wrong_voltage_names`, `rail-5_zener_shunt`, `rail-6_current_limit`, `rail-7_feedback_dividers`, `rate-11_voltage_drop`, `rate-13_diode_ratings`, `rate-18_array_total`, `rate-19_pd_vbus_ratings`, `rate-20_termination_fault`, `rate-25_ripple_current`, `rate-27_resistor_pulses`, `rate-28_inductor_heating`, `rate-28_ripple_heating`, `rate-29_zero_ohm_current`, `rate-30_film_slew`, `rate-3_fault_current`, `rate-3_shunt_power`, `rate-5_shared_and_switched`, `rate-6_summed_loads`, `rate-6_switching_converters`, `rf-8_dc_feeds`, `seq-14_supply_ramps`, `seq-1_free_supplies`, `seq-1_isolator_supplies`, `seq-1_ordered_supplies`, `seq-3_card_supply`, `seq-4_soft_start`, `seq-6_hard_turn_on`, `seq-7_rise_together`, `seq-7_supply_order`, `seq-8_reset_by_rc`, `seq-9_processor_supplies`, `seq-9_switched_supplies`, `ser-10_rs485_idle_bias`, `ser-11_rs485_enable_pulls`, `ser-13_can_termination_place`, `ser-14_can_split_termination`, `ser-15_can_mode_pins`, `ser-24_unit_loads`, `ser-25_termination_without_power`, `ser-3_can_termination_switch`, `ser-4_lvds_termination`, `ser-7_can_lines_crossed`, `ser-9_rs485_termination`, `short-4_low_resistance`, `short-5_fixture_short`, `test-3_harness_pins`, `usb-13_vbus_sense`, `usb-14_hub_straps`, `usb-15_one_lane`, `usb-17_id_pin`, `usb-18_cc_protection`, `usb-19_receptacle_variant`, `usb-1_no_rd`, `usb-20_dead_battery`, `usb-2_side_contacts`, `usb-3_sbu_pull_downs`, `usb-5_device_bulk`, `usb-6_host_bulk`, `usb-7_two_terminations`, `usb-8_cc_role`, `wire-12_two_scopes`, `wire-16_bus_members`, `wire-4_sheet_pins`.

<!-- berc:generated-end -->
