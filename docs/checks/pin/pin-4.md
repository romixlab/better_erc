# `PIN-4` No overcurrent protection on a power input

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | easy, depends on NET-5 |

**Data it needs:** graph, part classes, rails, signal following, pin roles.

<!-- berc:facts-end -->

**Looks at.** Power inputs, the parts in series with them.

**What it catches.** A power input with no fuse, polyfuse, eFuse or current-limited switch between the connector and the board.

**Why it matters.** When a part on the board fails short (a ceramic capacitor cracked in assembly, a regulator whose switch fused), the source delivers whatever it can: a lab supply its limit, a battery or a 24 V industrial supply tens of amperes. Traces fuse, connectors melt, the battery heats. A fuse turns that into a dead board with a known cause.

**Example.** A board running from a 2S Li-ion pack through a buck regulator, no fuse: a cracked 1206 input capacitor shorts the pack through a 0.3 mm trace, which glows and lifts before anything else stops the current.

**How to check.** Walk from each input pin (`NET-5`) to the first load; a part of class fuse (`F` designator, library class) or an IC the library marks as eFuse or current-limited switch must be on the way. Inputs from a source that limits by itself (a USB host port, a project setting) may be exempted. A coin cell (`CR2032`) limits its own current and is left out, and so is a cell of no stated type, with no charger on its net, that only keeps the `VBAT` domains of microcontrollers, FPGAs and real-time clocks alive. A reference input (`VREF_A` of a translator) is no load.

**Fix.** A fuse or polyfuse sized per `PIN-7`, `PIN-10`, `PIN-15`, or an eFuse that also covers inrush and overvoltage.

**References.** SLVA862A §1 (fuses, PTCs and active protection), §2 (discrete protection circuits); Fuseology "Selection Factors" 4 and 5 (overload current, maximum available fault current).

<!-- berc:generated (written by `just book`) -->

## Facts about the board

What `[intent]` in the [project file](../../project-file.md#say-what-kind-of-board-it-is) states changes this check. A severity or a value set for the check under `[checks]` wins.

| Fact | Effect | Reason |
|---|---|---|
| `host_board = true` | one severity lower at a power input on a connector to the host | the fuse or current limit is on the host board |

Why this hides no damage: the host board limits the current it hands out.

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only PIN-4` reports on it.

### `pin-4_main_cells`

<div class="berc-sheet" markdown>
![The test schematic pin-4_main_cells](../../assets/schematics/pin-4_main_cells.svg#only-light){ width="1719" }
![The test schematic pin-4_main_cells](../../assets/schematics/pin-4_main_cells-dark.svg#only-dark){ width="1719" }
</div>

```text
  warning    PIN-4 #kez     power comes in on BT2.1 (+) (/+VCHARGED) and reaches U3 with no fuse, polyfuse or eFuse on the way
                            net /+VCHARGED, pin BT2.1
                            related: part U3
                            fix: a fuse or polyfuse sized per PIN-7, PIN-10, PIN-15 right after the connector, or an eFuse that also covers inrush and overvoltage
  warning    PIN-4 #cp1     power comes in on BT1.1 (+) (/+VDISP) and reaches U1 with no fuse, polyfuse or eFuse on the way
                            net /+VDISP, pin BT1.1
                            related: part U1
                            fix: a fuse or polyfuse sized per PIN-7, PIN-10, PIN-15 right after the connector, or an eFuse that also covers inrush and overvoltage
```

### `pin-4_small_cells`

<div class="berc-sheet" markdown>
![The test schematic pin-4_small_cells](../../assets/schematics/pin-4_small_cells.svg#only-light){ width="1734" }
![The test schematic pin-4_small_cells](../../assets/schematics/pin-4_small_cells-dark.svg#only-dark){ width="1734" }
</div>

```text
  warning    PIN-4 #r7w     power comes in on BT3.1 (+) (/+VCELL) and reaches U4 with no fuse, polyfuse or eFuse on the way
                            net /+VCELL, pin BT3.1
                            related: part U4
                            fix: a fuse or polyfuse sized per PIN-7, PIN-10, PIN-15 right after the connector, or an eFuse that also covers inrush and overvoltage
  warning    PIN-4 #rds     power comes in on BT4.1 (+) (/+VMAIN) and reaches U5 with no fuse, polyfuse or eFuse on the way
                            net /+VMAIN, pin BT4.1
                            related: part U5
                            fix: a fuse or polyfuse sized per PIN-7, PIN-10, PIN-15 right after the connector, or an eFuse that also covers inrush and overvoltage
```

### `pin-4_unfused_inputs`

<div class="berc-sheet" markdown>
![The test schematic pin-4_unfused_inputs](../../assets/schematics/pin-4_unfused_inputs.svg#only-light){ width="2544" }
![The test schematic pin-4_unfused_inputs](../../assets/schematics/pin-4_unfused_inputs-dark.svg#only-dark){ width="2544" }
</div>

```text
  warning    PIN-4 #h1d     power comes in on J1.1 (Pin_1) (+12V_IN) and reaches U1 with no fuse, polyfuse or eFuse on the way
                            net +12V_IN, pin J1.1
                            related: part U1
                            fix: a fuse or polyfuse sized per PIN-7, PIN-10, PIN-15 right after the connector, or an eFuse that also covers inrush and overvoltage
  warning    PIN-4 #2hw     power comes in on BT1.1 (+) (/VBAT) and reaches U2 with no fuse, polyfuse or eFuse on the way
                            net /VBAT, pin BT1.1
                            related: part U2
                            fix: a fuse or polyfuse sized per PIN-7, PIN-10, PIN-15 right after the connector, or an eFuse that also covers inrush and overvoltage
```

PIN-4 also fires on the test schematics of other checks: `ana-10_opamp_feedback`, `ana-13_separate_adc`, `ana-18_cable_filters`, `ana-27_battery_shunt`, `ana-27_motor_phase`, `ana-27_stated_direction`, `bat-1_bare_cells`, `bat-2_thermistor_pins`, `bat-3_load_on_battery`, `bat-4_primary_cells`, `bat-5_battery_polarity`, `bat-6_low_lockout`, `bat-6_restart_loop`, `bat-7_gauge_sense_leg`, `bat-8_fixed_battery`, `bkf-10_translator_pull_ups`, `bkf-11_terminal_block`, `bkf-11_vbus_on_rail`, `bkf-12_pull_ups_to_switched_rail`, `bkf-1_switched_domain`, `bkf-2_lines_across_domains`, `bkf-3_translator_body_diodes`, `bkf-4_live_output`, `bkf-4_swapped_input`, `bkf-5_ldo_live_output`, `bkf-7_fed_through_signals`, `bkf-8_device_off_on_live_bus`, `bkf-9_clamp_total`, `bkf-9_driven_while_off`, `bkf-9_passive_element`, `bom-16_precision_tolerance`, `bom-18_left_out`, `bom-19_odd_one_out`, `bom-4_resistor_arrays`, `bom-7_bring_up_parts`, `boot-10_max_10_pins`, `boot-12_flash_reset`, `boot-13_processor_only_reset`, `boot-1_floating_boot_pin`, `boot-2_waiting_output`, `boot-3_module_straps`, `boot-3_strap_with_led`, `boot-3_wrong_boot_level`, `boot-4_ignored_boot_pin`, `boot-6_switch_defaults`, `boot-8_waiting_hubs`, `clk-10_function_clocks`, `clk-14_push_pull_reset`, `clk-16_rtc_without_crystal`, `clk-16_time_lost`, `clk-17_watchdog_wired_hard`, `clk-20_crystal_on_connector`, `clk-21_fpga_clock_pins`, `clk-22_spread_spectrum`, `conn-11_contact_current`, `conn-11_contact_margin`, `conn-15_debug_pinouts`, `conn-16_floating_shell`, `conn-17_look_alike_pinouts`, `conn-18_supply_next_to_ground`, `conn-19_high_voltage_next_to_logic`, `conn-1_bare_lines`, `conn-20_floating_frames`, `conn-2_card_socket`, `conn-2_gpio_protection`, `conn-3_one_way_on_bus`, `conn-5_ground_per_pair`, `conn-6_rated_types`, `conn-6_spare_contacts`, `conn-9_two_way_on_logic`, `dbg-10_crowded_rail`, `dbg-11_uart_spi_resistors`, `dbg-12_rework_footprints`, `dbg-13_card_without_warning`, `dbg-13_watched_input`, `dbg-14_fine_pitch_console`, `dbg-14_uart_console`, `dbg-16_heartbeat_led`, `dbg-17_swd_without_reset`, `dbg-18_bus_access`, `dbg-19_target_voltage`, `dbg-1_swd_not_connected`, `dbg-20_stuck_bus`, `dbg-21_jtag_pulls`, `dbg-22_swd_pulls`, `dbg-23_spare_gpios`, `dbg-25_two_hosts`, `dbg-26_jtag_chains`, `dbg-26_jtag_voltages`, `dbg-27_jtag_enable_level`, `dbg-28_debug_line_capacitors`, `dbg-28_shared_debug_lines`, `dbg-2_swd_series_resistors`, `dbg-3_no_leds`, `dbg-4_joined_rails`, `dbg-4_power_leds`, `dbg-5_silent_flags`, `dbg-6_free_adc_pin`, `dbg-6_unknown_adc_pins`, `dbg-6_unmeasured_rails`, `dbg-7_enable_pulls`, `dbg-8_open_drain_pull_ups`, `dbg-9_switch_bypass`, `dec-10_unsourced_bypass`, `dec-11_decade_apart`, `dec-11_external_vcc`, `dec-1_no_decoupling`, `dec-2_too_little_on_a_rail`, `dec-4_ferrite_beads`, `dec-5_internal_supply`, `dec-6_bulk_capacitance`, `dec-6_set_frequency`, `dec-7_caps_per_pin`, `dec-7_caps_per_sheet`, `dec-8_source_side_caps`, `dec-9_bead_current`, `drv-11_body_diodes`, `drv-12_base_resistor`, `drv-13_switched_ground`, `drv-14_inductive_loads`, `drv-15_no_dead_time`, `drv-15_shunt_and_bipolar`, `drv-16_bootstrap_diodes`, `drv-17_led_resistor`, `drv-20_driver_lockout`, `drv-20_on_resistance`, `drv-21_gate_near_threshold`, `drv-21_gate_with_diodes`, `drv-22_parallel_leds`, `drv-23_parallel_gates`, `drv-24_braking_energy`, `drv-25_relay_contacts`, `drv-26_changeover_contacts`, `drv-3_pwm_gate`, `drv-4_charge_pump_gates`, `drv-5_inverter_gate_resistor`, `drv-6_back_to_back`, `drv-7_filter_inductors`, `drv-7_half_bridge_snubber`, `drv-8_minimum_load`, `drv-9_relay_contacts`, `drv-9_relay_flyback`, `err-1_mcu_errata`, `eth-10_power_class`, `eth-12_reset_before_clock`, `eth-12_software_clocks`, `eth-2_rgmii_delay`, `eth-8_pair_order`, `gnd-1_regulator_grounds`, `gnd-1_split_grounds`, `gnd-2_isolated_converters`, `gnd-3_split_ground_joints`, `gnd-4_net_across_barrier`, `gnd-5_parts_across_barrier`, `gnd-6_barrier_ratings`, `gnd-6_coupler_ratings`, `hs-10_linked_board`, `hs-11_sideband`, `hs-13_source_side`, `hs-14_source_side`, `hs-16_coupled_inputs`, `hs-17_esd_array_supply`, `hs-1_coupling_capacitors`, `hs-3_buffered_clock`, `hs-4_pair_partners`, `i2c-11_device_off_on_live_bus`, `i2c-11_sensors_on_second_sheet`, `i2c-14_push_pull_translator`, `i2c-18_discrete_translator`, `i2c-18_isolated_segment`, `i2c-19_segment_pull_ups_off`, `i2c-1_bus_names`, `i2c-1_pull_ups_on_linked_board`, `i2c-1_split_pull_ups`, `i2c-20_clock_stretching`, `i2c-21_bus_capacitance`, `i2c-4_pull_up_to_signal`, `i2c-5_same_address_on_linked_board`, `i2c-6_coarse_connectors`, `i2c-8_weak_pull_ups`, `io-16_bias_without_reader`, `io-16_outside_supply`, `io-17_hot_board`, `io-17_pull_window`, `io-18_button_debounce`, `io-18_button_matrix`, `io-19_reset_limit`, `io-19_slow_edges`, `io-20_bus_hold`, `io-21_button_legs`, `io-2_switch_selects`, `io-3_held_off`, `io-4_bridges_and_switches`, `io-4_default_states`, `io-4_shared_enable`, `io-5_random_outputs`, `io-9_fought_outputs`, `io-9_power_up_pulse`, `lay-14_barrier_distance`, `lay-14_barrier_inside`, `lay-16_narrow_supply_tracks`, `lay-16_vias_and_pours`, `lay-25_hot_diode`, `lay-25_hot_neighbours`, `lay-25_hot_switches`, `lay-25_two_outputs`, `lay-26_split_planes`, `lay-27_quad_spi`, `lay-27_return_vias`, `lay-28_pair_lengths`, `lay-29_bus_lengths`, `lay-30_line_resistors`, `lay-30_protection_order`, `lay-31_hot_loops`, `lay-32_feedback_tracks`, `lay-33_exposed_pads`, `lay-34_vias_in_pads`, `lay-41_plane_edge`, `lay-41_quad_spi`, `lay-42_clock_beside_cable`, `lay-42_lines_and_pairs`, `leak-1_rail_dividers`, `leak-2_pins_into_other_domains`, `leak-3_expander_pins`, `leak-4_closed_contacts`, `leak-5_battery_leds`, `leak-6_inner_pulls`, `leak-6_pulls_in_sleep`, `leak-7_battery_dividers`, `lib-10_exposed_pads`, `lib-2_standard_pinouts`, `lib-4_pin_types`, `lib-5_pin_counts`, `logic-1_contradicting_outputs`, `logic-2_shared_events`, `logic-4_register_total`, `logic-4_total_current`, `logic-5_switched_supply`, `logic-5_waiting_controllers`, `logic-6_pin_currents`, `logic-8_port_power`, `lvl-11_loaded_shifters`, `lvl-11_receiver_pulls`, `lvl-12_direction_pins`, `lvl-13_output_enables`, `lvl-14_channel_directions`, `lvl-15_mosfet_on_fast_lines`, `lvl-16_default_output`, `lvl-1_foreign_pull_ups`, `lvl-4_translator_pull_ups`, `lvl-5_one_way_signals`, `lvl-6_free_bank`, `lvl-6_shared_free_pins`, `lvl-7_several_rails`, `lvl-8_shifted_ground`, `lvl-9_gate_reference`, `lvl-9_line_switches`, `mem-12_card_power`, `mem-13_octal_flash_strobe`, `mem-1_sd_pull_ups`, `mem-3_clk_and_detect_pulls`, `mem-3_internal_pulls`, `mem-5_detect_polarity`, `mux-3_free_pins`, `mux-5_debug_pins_reused`, `mux-7_two_roles`, `mux-8_named_functions`, `mux-9_module_pins`, `name-3_unnamed_voltage`, `name-4_port_pins`, `name-8_moving_rails`, `pas-13_output_capacitors`, `pas-15_capacitors_that_reverse`, `pas-16_ceramic_bulk`, `pas-17_stiff_capacitors`, `pas-1_datasheet_kind`, `pas-21_barrier_without_mains`, `pas-21_unrated_safety_capacitors`, `pas-22_resistor_drift`, `pas-23_high_voltage_divider`, `pas-23_unknown_voltage`, `pas-24_current_noise`, `pas-25_sense_terminals`, `pas-25_shunt_technology`, `pas-26_antenna_line`, `pas-26_wirewound`, `pas-27_array_neighbours`, `pas-28_ntc_self_heating`, `pas-29_inrush_bypass`, `pas-2_set_pin_leakage`, `pas-30_ferrite_saturation`, `pas-31_core_loss`, `pas-32_inductor_pairs`, `pas-32_stray_fields`, `pas-33_self_resonance`, `pas-34_beads_as_inductors`, `pas-35_undamped_beads`, `pas-36_choke_for_a_slow_bus`, `pas-37_flyback_transformer`, `pas-38_dcr_sensing`, `pas-39_thermal_ageing`, `pas-3_soft_start_leakage`, `pas-40_mixed_grades`, `pas-41_wasted_precision`, `pas-42_input_filters`, `pas-4_backup_leakage`, `pas-5_megohm_dividers`, `pin-10_polyfuse_hold`, `pin-12_joined_sources`, `pin-13_series_diode`, `pin-14_ringing_inputs`, `pin-16_restart_loop`, `pin-16_sagging_inputs`, `pin-17_reverse_switch_gates`, `pin-18_usb_on_low_supply`, `pin-19_joined_pins`, `pin-1_reversed_inputs`, `pin-3_series_parts`, `pin-5_unclamped_inputs`, `pin-6_two_inputs`, `pin-6_unfiltered_inputs`, `pin-7_fuse_load`, `pin-7_limited_source`, `pin-8_tvs_standoff`, `pin-9_tvs_clamp`, `rail-11_feedback_sense_point`, `rail-12_on_time_and_duty`, `rail-12_usb_ports`, `rail-14_power_good_pull_ups`, `rail-15_enable_levels`, `rail-15_enables_held_off`, `rail-15_negative_ground`, `rail-17_open_mode_pins`, `rail-18_bluepill_regulator`, `rail-18_internal_supply_low`, `rail-18_parallel_regulators`, `rail-19_unfiltered_analog_supply`, `rail-1_unpowered_pins`, `rail-20_reference_inputs`, `rail-21_derated_output_caps`, `rail-22_inductor_values`, `rail-23_sibling_frequencies`, `rail-23_sibling_voltages`, `rail-24_open_enables`, `rail-25_low_input`, `rail-25_usb_ports`, `rail-27_power_selectors`, `rail-27_shunt_in_the_bom`, `rail-2_divider_output`, `rail-3_linked_board_names_voltage`, `rail-3_wrong_voltage_names`, `rail-4_fixed_output`, `rail-5_own_supply_off`, `rail-5_unsourced_rail`, `rail-7_feedback_dividers`, `rail-8_output_capacitors`, `rail-9_no_headroom`, `rail-9_usb_ports`, `rate-11_voltage_drop`, `rate-13_diode_ratings`, `rate-18_load_current`, `rate-19_pd_vbus_ratings`, `rate-20_termination_fault`, `rate-21_regulator_heat`, `rate-23_optocoupler_drive`, `rate-25_ripple_current`, `rate-26_electrolytic_life`, `rate-27_resistor_pulses`, `rate-28_ripple_heating`, `rate-29_parallel_jumpers`, `rate-29_zero_ohm_current`, `rate-30_film_slew`, `rate-3_fault_current`, `rate-3_shunt_power`, `rate-5_mosfet_heat`, `rate-5_shared_and_switched`, `rate-6_regulator_current`, `rate-6_summed_loads`, `rate-6_switching_converters`, `rate-7_dimmed_leds`, `rate-7_led_brightness`, `rate-8_temperature_ranges`, `rf-1_tuning_network`, `rf-2_pi_network`, `rf-3_dc_blocks`, `rf-4_test_access`, `rf-5_front_end_controls`, `rf-7_module_antenna`, `rf-8_dc_feeds`, `rf-9_open_ports`, `seq-10_product_states`, `seq-11_supervisor_threshold`, `seq-12_reset_of_nothing`, `seq-13_supply_levels`, `seq-14_supply_ramps`, `seq-1_free_supplies`, `seq-1_isolator_supplies`, `seq-1_ordered_supplies`, `seq-2_enable_loops`, `seq-3_card_supply`, `seq-4_soft_start`, `seq-6_hard_turn_on`, `seq-7_rise_together`, `seq-7_supply_order`, `seq-8_reset_by_rc`, `seq-9_processor_supplies`, `seq-9_switched_supplies`, `ser-25_termination_without_power`, `short-10_clamped_rails`, `short-3_branches`, `short-3_switched_supply`, `short-5_fixture_short`, `short-5_unused_functions`, `short-6_power_controller`, `short-6_shared_supply_pins`, `short-9_forward_diodes`, `test-1_unconnected_pins`, `test-3_harness_pins`, `test-4_forty_rails`, `test-4_rail_test_points`, `test-5_bring_up_test_points`, `usb-12_battery_devices`, `usb-12_vbus_open`, `usb-14_hub_port_power`, `usb-14_hub_power_modes`, `usb-17_id_pin`, `usb-20_dead_battery`, `usb-5_device_bulk`, `usb-6_host_bulk`, `usb-8_cc_role`, `usb-8_hub_ports`, `usb-8_linked_board`, `wire-9_flagged_required_pins`.

<!-- berc:generated-end -->
