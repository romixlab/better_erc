# `SEQ-10` Switch that no listed state changes

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-done">●</span> done | hard, depends on NET-29 |

**Data it needs:** graph, part classes, rails, pin roles, power states.

<!-- berc:facts-end -->

**Looks at.** The switches of the product (linked boards, connectors and batteries that bring power, supplies that go off by themselves) and the states the project file lists.

**What it catches.** A switch that is in its usual position in every state the checks look at. The checks read only the listed states: All on, Off, and those of the project file. A sensor supply that firmware switches off, with no state that has it off, is never checked while it is off.

**Why it matters.** Most backfeed and leakage faults show only while one supply is off and another is on. Without a state for that, a board with such a fault gets a clean report.

**Example.** A sensor on `+3V3_SENS`, behind an LDO that the microcontroller enables, with its I2C pull-ups on `+3V3`. All on is fine and so is Off. While the board sleeps, the pull-ups feed the sensor through its inputs. `BKF-8` reports it once the project file lists the state.

**How to check.** One finding per board names every such switch, with the rails it takes down. A state counts for a switch when it changes it and the change has an effect there (a supply behind an absent source has none), or when the switch alone gives every rail the level it has in that state: the only source of a board is covered by Off, a connector that brings nothing by All on. A second source that keeps some rails up is not. A rail that no source is known for does not count here. A rail behind a transistor or regulator whose control is not known is named too: only the project file can say that it is off. The core supply that a chip makes for itself, with only capacitors on it, is not. Sources that each keep a rail on alone are named as a group, `J1 + J2 absent together`, when another rail stays on without all of them. So are several supplies of one rail, and a source with a supply. Other switches are not combined: which combinations the product is used in is for its designer to say.

**Fix.** List the states the product is used in, such as sleep, running from the battery, or without the display board. Each is a table in the [project file](../../project-file.md), and `berc states set` writes one:

```toml
[states.sleep]
off = ["+3V3_SENS"]
absent = ["J1"]
```

Where a combination never happens, waive the finding. It comes back when the board gets another switch.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only SEQ-10` reports on it.

### `seq-10_product_states`

<div class="berc-sheet" markdown>
![The test schematic seq-10_product_states](../../assets/schematics/seq-10_product_states.svg#only-light){ width="1435" }
![The test schematic seq-10_product_states](../../assets/schematics/seq-10_product_states-dark.svg#only-dark){ width="1435" }
</div>

```text
  suggestion SEQ-10 #48s    no listed state has BT1 absent (takes down +VBAT), J1 absent (takes down +5V_USB) and +3V3_SENS off: no check looks at the product like that
                            board seq-10_product_states
                            related: net +3V3_SENS, net +5V_USB, net +VBAT, part BT1, part J1, pin U2.3
                            fix: for each combination the product is used in, `berc states set NAME source:BT1 source:J1 supply:+3V3_SENS` with only the switches that are changed in it; in the project file it is [states.NAME] with absent = ["BT1"]
                            input in1:32ffb329fcfee5ca
```

SEQ-10 also fires on the test schematics of other checks: `ana-13_separate_adc`, `ana-27_battery_shunt`, `ana-27_motor_phase`, `ana-27_stated_direction`, `ana-6_common_mode_range`, `ana-8_input_beyond_supply`, `bat-1_bare_cells`, `bat-3_load_on_battery`, `bat-4_primary_cells`, `bat-5_battery_polarity`, `bat-6_low_lockout`, `bat-6_restart_loop`, `bat-7_gauge_sense_leg`, `bat-8_fixed_battery`, `bkf-10_translator_pull_ups`, `bkf-11_vbus_on_rail`, `bkf-4_live_output`, `bkf-4_swapped_input`, `bkf-5_ldo_live_output`, `bom-19_odd_one_out`, `boot-6_switch_defaults`, `clk-10_function_clocks`, `clk-16_rtc_without_crystal`, `conn-11_contact_current`, `conn-11_contact_margin`, `conn-15_debug_pinouts`, `conn-17_look_alike_pinouts`, `conn-18_supply_next_to_ground`, `conn-19_high_voltage_next_to_logic`, `conn-1_bare_lines`, `conn-2_gpio_protection`, `conn-3_one_way_on_bus`, `conn-6_rated_types`, `conn-6_spare_contacts`, `dbg-13_card_without_warning`, `dbg-19_target_voltage`, `dbg-20_stuck_bus`, `dbg-24_no_log_storage`, `dbg-25_two_hosts`, `dbg-26_jtag_voltages`, `dbg-28_shared_debug_lines`, `dbg-5_silent_flags`, `dbg-6_unmeasured_rails`, `dbg-7_enable_pulls`, `dbg-9_switch_bypass`, `dec-2_too_little_on_a_rail`, `dec-6_bulk_capacitance`, `dec-7_caps_per_sheet`, `drv-13_switched_ground`, `drv-21_gate_with_diodes`, `drv-23_parallel_gates`, `drv-4_charge_pump_gates`, `drv-6_back_to_back`, `drv-8_minimum_load`, `err-1_mcu_errata`, `gnd-1_split_grounds`, `gnd-2_isolated_converters`, `gnd-4_net_across_barrier`, `gnd-5_optocoupler_one_ground`, `gnd-6_barrier_ratings`, `gnd-6_coupler_ratings`, `hs-10_linked_board`, `hs-13_source_side`, `hs-14_source_side`, `hs-17_esd_array_supply`, `hs-1_coupling_capacitors`, `hs-4_pair_partners`, `hs-8_line_capacitance`, `i2c-18_isolated_segment`, `i2c-1_pull_ups_on_linked_board`, `i2c-5_same_address_on_linked_board`, `i2c-8_weak_pull_ups`, `io-11_line_switches`, `io-16_outside_supply`, `io-2_switch_selects`, `io-3_held_off`, `io-4_default_states`, `io-5_random_outputs`, `io-9_bootloader_outputs`, `lay-14_barrier_distance`, `lay-14_barrier_inside`, `lay-16_narrow_supply_tracks`, `lay-16_vias_and_pours`, `lay-25_hot_switches`, `lay-26_split_planes`, `lay-28_pair_lengths`, `lay-30_line_resistors`, `lay-31_hot_loops`, `lay-32_feedback_tracks`, `lay-42_clock_beside_cable`, `lay-42_lines_and_pairs`, `leak-5_battery_leds`, `lib-10_exposed_pads`, `lib-2_standard_pinouts`, `lib-4_pin_types`, `lib-5_pin_counts`, `logic-1_contradicting_outputs`, `logic-5_switched_supply`, `logic-5_waiting_controllers`, `logic-8_port_power`, `lvl-11_loaded_shifters`, `lvl-11_receiver_pulls`, `lvl-12_direction_pins`, `lvl-13_output_enables`, `lvl-14_channel_directions`, `lvl-16_default_output`, `lvl-5_one_way_signals`, `lvl-8_shifted_ground`, `mem-12_card_power`, `mux-3_free_pins`, `name-3_unnamed_voltage`, `name-8_moving_rails`, `pas-15_capacitors_that_reverse`, `pas-16_ceramic_bulk`, `pas-17_stiff_capacitors`, `pas-22_resistor_drift`, `pas-23_high_voltage_divider`, `pas-24_current_noise`, `pas-25_sense_terminals`, `pas-25_shunt_technology`, `pas-28_ntc_self_heating`, `pas-29_inrush_bypass`, `pas-32_inductor_pairs`, `pas-34_beads_as_inductors`, `pas-37_flyback_transformer`, `pas-40_mixed_grades`, `pas-42_input_filters`, `pas-4_backup_leakage`, `pas-5_megohm_dividers`, `pin-11_series_switches`, `pin-12_joined_sources`, `pin-13_series_diode`, `pin-14_ringing_inputs`, `pin-16_restart_loop`, `pin-17_reverse_switch_gates`, `pin-18_usb_on_low_supply`, `pin-19_joined_pins`, `pin-1_reversed_inputs`, `pin-2_fuse_inrush`, `pin-3_unprotected_outputs`, `pin-4_main_cells`, `pin-4_small_cells`, `pin-4_unfused_inputs`, `pin-5_unclamped_inputs`, `pin-6_two_inputs`, `pin-6_unfiltered_inputs`, `pin-7_limited_source`, `pin-8_tvs_standoff`, `pin-9_tvs_clamp`, `rail-12_on_time_and_duty`, `rail-12_usb_ports`, `rail-20_reference_inputs`, `rail-21_derated_output_caps`, `rail-22_inductor_values`, `rail-23_sibling_voltages`, `rail-25_low_input`, `rail-25_usb_ports`, `rail-27_power_selectors`, `rail-27_shunt_in_the_bom`, `rail-3_linked_board_names_voltage`, `rail-3_wrong_voltage_names`, `rail-5_unsourced_rail`, `rail-6_current_limit`, `rail-7_feedback_dividers`, `rail-9_no_headroom`, `rail-9_usb_ports`, `rate-11_voltage_drop`, `rate-13_diode_ratings`, `rate-18_coil_voltage`, `rate-19_pd_vbus_ratings`, `rate-20_termination_fault`, `rate-25_ripple_current`, `rate-26_electrolytic_life`, `rate-27_resistor_pulses`, `rate-3_fault_current`, `rate-5_mosfet_heat`, `rate-5_shared_and_switched`, `rate-7_dimmed_leds`, `rate-7_led_brightness`, `rate-8_temperature_ranges`, `seq-13_supply_levels`, `seq-14_supply_ramps`, `seq-2_enable_loops`, `seq-3_card_supply`, `seq-4_soft_start`, `seq-7_rise_together`, `seq-9_processor_supplies`, `seq-9_switched_supplies`, `ser-25_termination_without_power`, `short-5_fixture_short`, `short-5_unused_functions`, `short-8_ahead_of_the_fuse`, `test-4_forty_rails`, `usb-12_battery_devices`, `usb-12_vbus_open`, `usb-13_vbus_sense`, `usb-14_hub_port_power`, `usb-14_hub_power_modes`, `usb-14_hub_straps`, `usb-15_one_lane`, `usb-16_vbus_gnd_pins`, `usb-17_id_pin`, `usb-18_cc_protection`, `usb-19_receptacle_variant`, `usb-1_no_rd`, `usb-20_dead_battery`, `usb-2_side_contacts`, `usb-3_sbu_pull_downs`, `usb-5_device_bulk`, `usb-7_two_terminations`, `usb-8_cc_role`, `usb-8_hub_ports`, `usb-8_linked_board`, `wire-9_flagged_required_pins`.

<!-- berc:generated-end -->
