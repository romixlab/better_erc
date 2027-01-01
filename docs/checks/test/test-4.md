# `TEST-4` Power rail or ground without a test point

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-done">●</span> done | easy, depends on `NET-5` |

**Data it needs:** graph, part classes, rails, values.

<!-- berc:facts-end -->

**Looks at.** Rails and grounds (`NET-5`), test points.

**What it catches.** A power rail, or a ground net, with no test point.

**Why it matters.** The first bring-up step is measuring every rail; on a dense board the only other places to touch are capacitor ends the size of a grain of sand. A ground test point next to the rail ones (or a loop for the scope clip) is just as important: it makes the measurement possible with one hand. Production test measures rails on every unit.

**Example.** A board has a TLV70233 (3.3 V) fitted as its "1.8 V" LDO. With a test point on `+1V8` the wrong voltage is one probe touch away, not a search for a capacitor pad.

**How to check.** For each rail and ground of the power structure, look for a test point on the net (or on a net joined to it by a 0 Ω); report those without. A regulator's bootstrap node (`5V0_BST`, a net on a `CBOOT` or `BST` pin) is no rail and needs no test point.

**Fix.** A test point per rail and at least one ground pad (or a ground loop) per board area.

**References.** PCBCart TP.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only TEST-4` reports on it.

### `test-4_bootstrap_nodes`

<div class="berc-sheet" markdown>
![The test schematic test-4_bootstrap_nodes](../../assets/schematics/test-4_bootstrap_nodes.svg#only-light){ width="873" }
![The test schematic test-4_bootstrap_nodes](../../assets/schematics/test-4_bootstrap_nodes-dark.svg#only-dark){ width="873" }
</div>

```text
  suggestion TEST-4 #d8y    rail +12V has no test point
                            net +12V
                            fix: a test point per rail and at least one ground pad (or a ground loop) per board area
  suggestion TEST-4 #t0h    rail /+3V3_DCDC has no test point
                            net /+3V3_DCDC
                            fix: a test point per rail and at least one ground pad (or a ground loop) per board area
  suggestion TEST-4 #rkb    rail /+5V0_DCDC has no test point
                            net /+5V0_DCDC
                            fix: a test point per rail and at least one ground pad (or a ground loop) per board area
  suggestion TEST-4 #x3c    ground GND has no test point
                            net GND
                            fix: a test point per rail and at least one ground pad (or a ground loop) per board area
```

### `test-4_forty_rails`

<div class="berc-sheet" markdown>
![The test schematic test-4_forty_rails](../../assets/schematics/test-4_forty_rails.svg#only-light){ width="4712" }
![The test schematic test-4_forty_rails](../../assets/schematics/test-4_forty_rails-dark.svg#only-dark){ width="4712" }
</div>

```text
  suggestion TEST-4 #fgx    rail +12V has no test point
                            net +12V
                            fix: a test point per rail and at least one ground pad (or a ground loop) per board area
  suggestion TEST-4 #8gz    rail +1V8_CORE has no test point
                            net +1V8_CORE
                            fix: a test point per rail and at least one ground pad (or a ground loop) per board area
  suggestion TEST-4 #8ye    rail +1V8_IO has no test point
                            net +1V8_IO
                            fix: a test point per rail and at least one ground pad (or a ground loop) per board area
  suggestion TEST-4 #7dg    rail +1V8_MEM has no test point
                            net +1V8_MEM
                            fix: a test point per rail and at least one ground pad (or a ground loop) per board area
  suggestion TEST-4 #wqs    rail +1V8_PLL has no test point
                            net +1V8_PLL
                            fix: a test point per rail and at least one ground pad (or a ground loop) per board area
  suggestion TEST-4 #qsk    rail +1V8_RF has no test point
                            net +1V8_RF
                            fix: a test point per rail and at least one ground pad (or a ground loop) per board area
  suggestion TEST-4 #5nn    rail +1V8_SENS has no test point
                            net +1V8_SENS
                            fix: a test point per rail and at least one ground pad (or a ground loop) per board area
  suggestion TEST-4 #1y9    rail +20V has no test point
                            net +20V
                            fix: a test point per rail and at least one ground pad (or a ground loop) per board area
  suggestion TEST-4 #mat    rail +3V3 has no test point
                            net +3V3
                            fix: a test point per rail and at least one ground pad (or a ground loop) per board area
  suggestion TEST-4 #a02    rail +3V3_AUX has no test point
                            net +3V3_AUX
                            fix: a test point per rail and at least one ground pad (or a ground loop) per board area
  suggestion TEST-4 #vgf    rail +3V3_CORE has no test point
                            net +3V3_CORE
                            fix: a test point per rail and at least one ground pad (or a ground loop) per board area
  suggestion TEST-4 #we9    rail +3V3_IO has no test point
                            net +3V3_IO
                            fix: a test point per rail and at least one ground pad (or a ground loop) per board area
  suggestion TEST-4 #32b    rail +3V3_MEM has no test point
                            net +3V3_MEM
                            fix: a test point per rail and at least one ground pad (or a ground loop) per board area
  suggestion TEST-4 #2dp    rail +3V3_PLL has no test point
                            net +3V3_PLL
                            fix: a test point per rail and at least one ground pad (or a ground loop) per board area
  suggestion TEST-4 #ctx    rail +3V3_RF has no test point
                            net +3V3_RF
                            fix: a test point per rail and at least one ground pad (or a ground loop) per board area
  suggestion TEST-4 #s35    rail +3V3_SENS has no test point
                            net +3V3_SENS
                            fix: a test point per rail and at least one ground pad (or a ground loop) per board area
  suggestion TEST-4 #t59    rail +4V5_AUX has no test point
                            net +4V5_AUX
                            fix: a test point per rail and at least one ground pad (or a ground loop) per board area
  suggestion TEST-4 #d63    rail +4V5_CORE has no test point
                            net +4V5_CORE
                            fix: a test point per rail and at least one ground pad (or a ground loop) per board area
  suggestion TEST-4 #v3j    rail +4V5_IO has no test point
                            net +4V5_IO
                            fix: a test point per rail and at least one ground pad (or a ground loop) per board area
  suggestion TEST-4 #t1r    rail +4V5_MEM has no test point
                            net +4V5_MEM
                            fix: a test point per rail and at least one ground pad (or a ground loop) per board area
  suggestion TEST-4 #d5e    rail +4V5_PLL has no test point
                            net +4V5_PLL
                            fix: a test point per rail and at least one ground pad (or a ground loop) per board area
  suggestion TEST-4 #19z    rail +4V5_RF has no test point
                            net +4V5_RF
                            fix: a test point per rail and at least one ground pad (or a ground loop) per board area
  suggestion TEST-4 #khq    rail +4V5_SENS has no test point
                            net +4V5_SENS
                            fix: a test point per rail and at least one ground pad (or a ground loop) per board area
  suggestion TEST-4 #m79    rail +5V has no test point
                            net +5V
                            fix: a test point per rail and at least one ground pad (or a ground loop) per board area
  suggestion TEST-4 #edr    rail +5V_AUX has no test point
                            net +5V_AUX
                            fix: a test point per rail and at least one ground pad (or a ground loop) per board area
  suggestion TEST-4 #wtq    rail +5V_CORE has no test point
                            net +5V_CORE
                            fix: a test point per rail and at least one ground pad (or a ground loop) per board area
  suggestion TEST-4 #nma    rail +5V_IO has no test point
                            net +5V_IO
                            fix: a test point per rail and at least one ground pad (or a ground loop) per board area
  suggestion TEST-4 #p9k    rail +5V_MEM has no test point
                            net +5V_MEM
                            fix: a test point per rail and at least one ground pad (or a ground loop) per board area
  suggestion TEST-4 #0fw    rail +5V_PLL has no test point
                            net +5V_PLL
                            fix: a test point per rail and at least one ground pad (or a ground loop) per board area
  suggestion TEST-4 #841    rail +5V_RF has no test point
                            net +5V_RF
                            fix: a test point per rail and at least one ground pad (or a ground loop) per board area
  suggestion TEST-4 #2mb    rail +5V_SENS has no test point
                            net +5V_SENS
                            fix: a test point per rail and at least one ground pad (or a ground loop) per board area
  suggestion TEST-4 #p34    rail +7V has no test point
                            net +7V
                            fix: a test point per rail and at least one ground pad (or a ground loop) per board area
  suggestion TEST-4 #nxe    rail +8V_AUX has no test point
                            net +8V_AUX
                            fix: a test point per rail and at least one ground pad (or a ground loop) per board area
  suggestion TEST-4 #mjx    rail +8V_CORE has no test point
                            net +8V_CORE
                            fix: a test point per rail and at least one ground pad (or a ground loop) per board area
  suggestion TEST-4 #pg4    rail +8V_IO has no test point
                            net +8V_IO
                            fix: a test point per rail and at least one ground pad (or a ground loop) per board area
  suggestion TEST-4 #773    rail +8V_MEM has no test point
                            net +8V_MEM
                            fix: a test point per rail and at least one ground pad (or a ground loop) per board area
  suggestion TEST-4 #ab3    rail +8V_PLL has no test point
                            net +8V_PLL
                            fix: a test point per rail and at least one ground pad (or a ground loop) per board area
  suggestion TEST-4 #yk7    rail +8V_RF has no test point
                            net +8V_RF
                            fix: a test point per rail and at least one ground pad (or a ground loop) per board area
  suggestion TEST-4 #hd9    rail +8V_SENS has no test point
                            net +8V_SENS
                            fix: a test point per rail and at least one ground pad (or a ground loop) per board area
  suggestion TEST-4 #jc3    rail +9V has no test point
                            net +9V
                            fix: a test point per rail and at least one ground pad (or a ground loop) per board area
  suggestion TEST-4 #rqw    ground GND has no test point
                            net GND
                            fix: a test point per rail and at least one ground pad (or a ground loop) per board area
```

### `test-4_rail_test_points`

<div class="berc-sheet" markdown>
![The test schematic test-4_rail_test_points](../../assets/schematics/test-4_rail_test_points.svg#only-light){ width="2313" }
![The test schematic test-4_rail_test_points](../../assets/schematics/test-4_rail_test_points-dark.svg#only-dark){ width="2313" }
</div>

```text
  suggestion TEST-4 #jbn    rail +5V has no test point
                            net +5V
                            fix: a test point per rail and at least one ground pad (or a ground loop) per board area
  suggestion TEST-4 #k1s    ground GNDA has no test point
                            net GNDA
                            fix: a test point per rail and at least one ground pad (or a ground loop) per board area
```

TEST-4 also fires on the test schematics of other checks: `ana-10_opamp_feedback`, `ana-11_unused_channels`, `ana-12_comparator_hysteresis`, `ana-13_adc_full_scale`, `ana-13_separate_adc`, `ana-14_common_mode`, `ana-15_shunt_range`, `ana-16_gain_resistor_range`, `ana-17_ratiometric_sensors`, `ana-18_cable_filters`, `ana-19_dac_load`, `ana-1_adc_source_resistance`, `ana-20_analog_input_rating`, `ana-21_dc_return`, `ana-22_bias_divider_caps`, `ana-22_bias_to_supply`, `ana-23_kelvin_lines`, `ana-24_weakest_stage`, `ana-25_unused_precision`, `ana-26_absolute_maximum`, `ana-26_divided_signals`, `ana-26_switch_supply`, `ana-27_battery_shunt`, `ana-27_motor_phase`, `ana-27_stated_direction`, `ana-2_clock_beside_analog`, `ana-3_shunt_filters`, `ana-4_shunt_kelvin`, `ana-5_reference_divider`, `ana-6_common_mode_range`, `ana-6_reference_input`, `ana-7_output_swing`, `ana-8_input_beyond_supply`, `ana-9_capacitive_loads`, `bat-1_bare_cells`, `bat-2_thermistor_pins`, `bat-3_load_on_battery`, `bat-4_primary_cells`, `bat-5_battery_polarity`, `bat-6_low_lockout`, `bat-6_restart_loop`, `bat-7_gauge_sense_leg`, `bat-8_fixed_battery`, `bkf-10_translator_pull_ups`, `bkf-11_terminal_block`, `bkf-11_vbus_on_rail`, `bkf-12_pull_ups_to_switched_rail`, `bkf-1_switched_domain`, `bkf-2_lines_across_domains`, `bkf-3_translator_body_diodes`, `bkf-4_live_output`, `bkf-4_swapped_input`, `bkf-5_ldo_live_output`, `bkf-6_translator_references`, `bkf-7_fed_through_signals`, `bkf-8_device_off_on_live_bus`, `bkf-9_clamp_total`, `bkf-9_driven_while_off`, `bkf-9_passive_element`, `bom-10_high_ohm`, `bom-16_limit_shunts`, `bom-16_precision_tolerance`, `bom-18_left_out`, `bom-19_odd_one_out`, `bom-23_pinouts_differ`, `bom-24_fresh_exports`, `bom-24_old_exports`, `bom-2_second_ratings`, `bom-4_placement`, `bom-4_resistor_arrays`, `bom-4_two_groups`, `bom-7_bring_up_parts`, `bom-8_led_polarity`, `boot-10_fpga_configuration_pins`, `boot-10_max_10_pins`, `boot-10_mode_pins`, `boot-10_weak_mode_pulls`, `boot-11_late_straps`, `boot-12_flash_reset`, `boot-13_processor_only_reset`, `boot-1_floating_boot_pin`, `boot-2_shared_straps`, `boot-2_waiting_output`, `boot-3_module_straps`, `boot-3_strap_with_led`, `boot-3_wrong_boot_level`, `boot-4_ignored_boot_pin`, `boot-5_no_bootloader_entry`, `boot-6_blocked_bootloader`, `boot-6_switch_defaults`, `boot-7_flash_on_second_select`, `boot-8_waiting_hubs`, `boot-9_loaded_straps`, `clk-10_crystal_frequency`, `clk-10_function_clocks`, `clk-11_low_speed_crystal`, `clk-12_driven_crystal_pin`, `clk-13_oscillator_enable`, `clk-14_push_pull_reset`, `clk-15_shared_reset`, `clk-16_rtc_without_crystal`, `clk-16_time_lost`, `clk-17_watchdog_wired_hard`, `clk-18_clock_fan_out`, `clk-19_crystal_tolerance`, `clk-1_usb_can_without_crystal`, `clk-20_crystal_on_connector`, `clk-21_fpga_clock_pins`, `clk-22_spread_spectrum`, `clk-2_load_capacitors`, `clk-3_crystal_case_pads`, `clk-4_crystal_pin_loads`, `clk-5_internal_pull`, `clk-5_known_parts`, `clk-5_other_functions`, `clk-5_reset_pull_ups`, `clk-6_reset_buttons`, `clk-7_reset_capacitor_rules`, `clk-7_reset_capacitors`, `clk-8_crystal_load`, `clk-9_heavy_crystal`, `conn-10_few_grounds`, `conn-10_few_returns`, `conn-11_contact_current`, `conn-11_contact_margin`, `conn-12_connector_voltage`, `conn-13_mirrored_mezzanine`, `conn-13_usb_c_flipped`, `conn-14_ffc_same_side`, `conn-15_debug_pinouts`, `conn-16_floating_shell`, `conn-17_look_alike_pinouts`, `conn-17_one_plug_series`, `conn-18_keyed_power`, `conn-18_supply_next_to_ground`, `conn-19_high_voltage_next_to_logic`, `conn-1_bare_lines`, `conn-1_linked_board`, `conn-20_floating_frames`, `conn-21_swapped_signals`, `conn-2_card_socket`, `conn-2_gpio_protection`, `conn-3_one_way_on_bus`, `conn-4_no_ground`, `conn-5_flat_cable`, `conn-5_ground_per_pair`, `conn-6_rated_types`, `conn-6_spare_contacts`, `conn-7_turned_plugs`, `conn-8_micro_hdmi_pinout`, `conn-9_two_way_on_logic`, `dbg-10_crowded_rail`, `dbg-11_uart_spi_resistors`, `dbg-12_pull_up_array`, `dbg-12_rework_footprints`, `dbg-13_card_without_warning`, `dbg-13_watched_input`, `dbg-14_fine_pitch_console`, `dbg-14_uart_console`, `dbg-15_builds`, `dbg-15_unfitted_memory`, `dbg-15_values`, `dbg-16_heartbeat_led`, `dbg-17_swd_without_reset`, `dbg-18_bus_access`, `dbg-19_target_voltage`, `dbg-1_swd_not_connected`, `dbg-20_stuck_bus`, `dbg-21_jtag_pulls`, `dbg-22_swd_pulls`, `dbg-23_spare_gpios`, `dbg-24_log_in_eeprom`, `dbg-24_no_log_storage`, `dbg-25_two_hosts`, `dbg-26_jtag_chains`, `dbg-26_jtag_voltages`, `dbg-27_jtag_enable_level`, `dbg-28_debug_line_capacitors`, `dbg-28_shared_debug_lines`, `dbg-2_swd_series_resistors`, `dbg-3_no_leds`, `dbg-4_joined_rails`, `dbg-4_power_leds`, `dbg-5_silent_flags`, `dbg-6_free_adc_pin`, `dbg-6_unknown_adc_pins`, `dbg-6_unmeasured_rails`, `dbg-7_enable_pulls`, `dbg-7_internal_pull`, `dbg-7_supervisor_switch`, `dbg-8_open_drain_pull_ups`, `dbg-9_switch_bypass`, `dec-10_unsourced_bypass`, `dec-11_decade_apart`, `dec-11_external_vcc`, `dec-11_one_habit`, `dec-12_reversed_polarized`, `dec-13_set_resistors`, `dec-14_bank_without_ground`, `dec-1_no_decoupling`, `dec-2_too_little_on_a_rail`, `dec-3_stm32_vcap`, `dec-4_ferrite_beads`, `dec-5_filter_capacitors`, `dec-5_internal_supply`, `dec-6_bulk_capacitance`, `dec-6_set_frequency`, `dec-7_caps_per_pin`, `dec-7_caps_per_sheet`, `dec-7_regulator_caps`, `dec-7_regulator_terminals`, `dec-8_source_side_caps`, `dec-9_bead_current`, `draw-10_bent_wire`, `draw-11_vertical_label`, `draw-12_right_to_left`, `draw-14_connector_inside`, `draw-14_two_connectors`, `draw-15_distant_decoupling`, `draw-19_title_blocks`, `draw-1_ground_direction`, `draw-20_mixed_revisions`, `draw-21_paper_sizes`, `draw-22_hidden_reference`, `draw-23_dnp_text`, `draw-24_small_text`, `draw-25_sheet_names`, `draw-26_calculation_noted`, `draw-26_no_calculation`, `draw-28_label_off_wire`, `draw-29_pin_on_pin`, `draw-2_supply_direction`, `draw-30_symbols_per_pin_group`, `draw-31_headings`, `draw-31_no_headings`, `draw-31_one_without`, `draw-31_same_circuit`, `draw-32_free_text`, `draw-34_label_side_gap`, `draw-34_too_close`, `draw-35_small_part_horizontal`, `draw-36_loop_and_stub_labels`, `draw-36_near_miss`, `draw-36_port_section`, `draw-36_section_ladder`, `draw-37_free_texts`, `draw-37_note_without_leader`, `draw-38_leader_crossings`, `draw-38_texts_and_tables`, `draw-3_off_grid`, `draw-40_bend_before_symbol`, `draw-40_carried_cluster`, `draw-40_drops_crowd_each_other`, `draw-40_lined_up`, `draw-40_part_placement`, `draw-40_power_sideways`, `draw-40_power_text_clash`, `draw-40_sideways_symbol`, `draw-40_signal_branch`, `draw-40_stub_column`, `draw-40_tie_detour`, `draw-40_wire_through_label`, `draw-41_pin_lead`, `draw-42_touching_colours`, `draw-43_sentence_capitals`, `draw-44_left_of_heading`, `draw-44_section_gap`, `draw-45_section_row`, `draw-46_leader_aim`, `draw-47_long_list_item`, `draw-47_run_on_note`, `draw-4_t_without_junction`, `draw-52_label_islands`, `draw-54_scattered_parts`, `draw-56_whole_part`, `draw-56_wire_would_do`, `draw-57_cells_in_a_row`, `draw-57_repeated_circuit`, `draw-59_bus_breakout_labels`, `draw-5_diagonal_wire`, `draw-6_doubled_wire`, `draw-7_wire_through_body`, `draw-8_vertical_fields`, `draw-9_text_overlap`, `drv-10_gate_rating`, `drv-10_reverse_rating`, `drv-11_body_diodes`, `drv-12_base_resistor`, `drv-13_switched_ground`, `drv-14_fan_connector`, `drv-14_fan_header`, `drv-14_inductive_loads`, `drv-15_no_dead_time`, `drv-15_shunt_and_bipolar`, `drv-16_bootstrap`, `drv-16_bootstrap_diodes`, `drv-17_led_resistor`, `drv-18_led_forward_voltage`, `drv-19_gate_resistor`, `drv-1_gate_threshold`, `drv-20_driver_lockout`, `drv-20_on_resistance`, `drv-21_gate_near_threshold`, `drv-21_gate_with_diodes`, `drv-22_parallel_leds`, `drv-23_parallel_gates`, `drv-24_braking_energy`, `drv-25_relay_contacts`, `drv-26_changeover_contacts`, `drv-2_high_side_gates`, `drv-3_pwm_gate`, `drv-4_charge_pump_gates`, `drv-5_bleed_load`, `drv-5_held_drain`, `drv-5_inverter_gate_resistor`, `drv-6_back_to_back`, `drv-7_filter_inductors`, `drv-7_half_bridge_snubber`, `drv-7_integrated_switches`, `drv-8_minimum_load`, `drv-9_relay_contacts`, `drv-9_relay_flyback`, `err-1_errata_in_the_circuit`, `err-1_mcu_errata`, `err-1_mii_series_resistors`, `eth-10_power_class`, `eth-10_powered_device`, `eth-11_rmii_outputs`, `eth-11_series_resistors`, `eth-12_reset_before_clock`, `eth-12_reset_time`, `eth-12_software_clocks`, `eth-13_magnetics_ratings`, `eth-14_strap_dividers`, `eth-1_centre_taps`, `eth-1_tap_supply`, `eth-2_rgmii_delay`, `eth-3_mdio_pull_up`, `eth-4_phy_address`, `eth-5_bob_smith`, `eth-5_termination_inside`, `eth-6_ref_clk_direction`, `eth-7_led_straps`, `eth-8_pair_order`, `eth-9_phy_crystal_tolerance`, `gnd-1_regulator_grounds`, `gnd-1_split_grounds`, `gnd-2_isolated_converters`, `gnd-3_split_ground_joints`, `gnd-4_net_across_barrier`, `gnd-5_optocoupler_one_ground`, `gnd-5_parts_across_barrier`, `gnd-6_barrier_ratings`, `gnd-6_coupler_ratings`, `gnd-7_chassis_ground`, `gnd-7_isolated_shields`, `gnd-7_two_bonds`, `hs-10_linked_board`, `hs-10_pair_polarity`, `hs-11_sideband`, `hs-12_lane_directions`, `hs-13_source_side`, `hs-14_source_side`, `hs-15_mipi_lane_parts`, `hs-16_clock_outputs`, `hs-16_coupled_inputs`, `hs-17_esd_array_supply`, `hs-1_capacitor_values`, `hs-1_coupling_capacitors`, `hs-1_values_by_bus`, `hs-2_exchanged_lanes`, `hs-3_buffered_clock`, `hs-3_quad_spi`, `hs-4_pair_asymmetry`, `hs-4_pair_partners`, `hs-5_usb_series_resistors`, `hs-6_usb_pull_up`, `hs-7_swapped_behind_parts`, `hs-7_usb_dp_dm_swapped`, `hs-8_line_capacitance`, `hs-9_choke_on_lanes`, `i2c-10_non_equal_pull_ups`, `i2c-11_device_off_on_live_bus`, `i2c-11_sensors_on_second_sheet`, `i2c-12_smbus_devices`, `i2c-13_static_offset_buffers`, `i2c-14_push_pull_translator`, `i2c-15_switch_channels`, `i2c-16_reserved_address`, `i2c-17_address_straps`, `i2c-18_discrete_translator`, `i2c-18_internal_pull_ups`, `i2c-18_isolated_segment`, `i2c-18_weak_internal_pull_ups`, `i2c-19_segment_pull_ups_off`, `i2c-1_bus_names`, `i2c-1_no_pull_ups`, `i2c-1_pull_ups_on_linked_board`, `i2c-1_split_pull_ups`, `i2c-20_clock_stretching`, `i2c-21_bus_capacitance`, `i2c-22_several_masters`, `i2c-2_multiple_pull_ups`, `i2c-4_gpio_pull_ups`, `i2c-4_pull_up_to_signal`, `i2c-4_strap_gated_bus`, `i2c-5_address_collision`, `i2c-5_open_straps`, `i2c-5_same_address_on_linked_board`, `i2c-6_coarse_connectors`, `i2c-7_segments`, `i2c-8_weak_pull_ups`, `i2c-9_non_standard_pull_ups`, `io-10_connector_inputs`, `io-10_internal_pulls`, `io-11_gate_pulls`, `io-11_line_switches`, `io-11_pulled_off`, `io-12_output_enables`, `io-13_pulled_into_reset`, `io-14_floating_straps`, `io-15_internal_pull_ups`, `io-15_no_connect_flag`, `io-15_open_drain_flags`, `io-16_adc_alternate`, `io-16_adc_alternate_unlabeled`, `io-16_bias_without_reader`, `io-16_high_rail_divider`, `io-16_outside_supply`, `io-16_pull_up_and_down`, `io-16_sense_divider`, `io-16_thermistor_divider`, `io-17_hot_board`, `io-17_pull_window`, `io-18_button_debounce`, `io-18_button_matrix`, `io-19_reset_limit`, `io-19_slow_edges`, `io-1_drive_sources`, `io-20_bus_hold`, `io-21_button_legs`, `io-2_switch_selects`, `io-3_enable_pulls`, `io-3_held_off`, `io-4_bridges_and_switches`, `io-4_default_states`, `io-4_shared_enable`, `io-5_random_outputs`, `io-6_internal_pull_up`, `io-6_touch_inputs`, `io-7_button_pulls`, `io-8_fet_switched_pull`, `io-8_internal_pulls`, `io-8_pull_behind_diode`, `io-8_series_pull`, `io-8_switched_pull`, `io-9_bootloader_outputs`, `io-9_fought_outputs`, `io-9_power_up_pulse`, `lay-10_small_openings`, `lay-12_filled_planes`, `lay-12_solid_pads`, `lay-12_spokes`, `lay-14_barrier_distance`, `lay-14_barrier_inside`, `lay-14_voltage_distance`, `lay-15_bodies_under_screws`, `lay-15_mounting_holes`, `lay-16_narrow_supply_tracks`, `lay-16_vias_and_pours`, `lay-17_far_capacitor`, `lay-17_tracks`, `lay-18_keepouts`, `lay-18_load_capacitors`, `lay-18_way_to_chip`, `lay-1_board_out_of_step`, `lay-1_flags_and_copies`, `lay-22_board_edge`, `lay-22_break_off_tabs`, `lay-22_castellated_and_vents`, `lay-22_tall_parts`, `lay-22_zone_fill`, `lay-24_no_stackup`, `lay-24_stackup_stated`, `lay-25_hot_diode`, `lay-25_hot_neighbours`, `lay-25_hot_switches`, `lay-25_two_outputs`, `lay-26_split_planes`, `lay-27_quad_spi`, `lay-27_return_vias`, `lay-28_pair_lengths`, `lay-29_bus_lengths`, `lay-30_line_resistors`, `lay-30_protection_order`, `lay-31_hot_loops`, `lay-32_feedback_tracks`, `lay-33_exposed_pads`, `lay-34_filling_not_stated`, `lay-34_vias_in_pads`, `lay-35_uneven_copper`, `lay-36_closed_pads`, `lay-37_at_the_limits`, `lay-37_below_the_limits`, `lay-38_bodies_by_shape`, `lay-38_bodies_in_one_place`, `lay-38_made_to_stand_over`, `lay-39_connector_facing`, `lay-39_narrow_slots`, `lay-40_flex_tail`, `lay-41_plane_edge`, `lay-41_quad_spi`, `lay-42_clock_beside_cable`, `lay-42_lines_and_pairs`, `lay-43_rmii_resistors`, `lay-43_series_parts`, `lay-44_long_lines`, `lay-45_stubs`, `lay-47_under_a_bga`, `lay-4_cut_ground_planes`, `lay-4_split_power_plane`, `lay-4_two_ground_planes`, `lay-5_ground_fingers`, `lay-5_ground_islands`, `lay-5_ground_stitching`, `lay-5_touching_fills`, `leak-1_rail_dividers`, `leak-2_pins_into_other_domains`, `leak-3_expander_pins`, `leak-3_spare_pins`, `leak-4_closed_contacts`, `leak-5_battery_leds`, `leak-6_inner_pulls`, `leak-6_pulls_in_sleep`, `leak-7_battery_dividers`, `lib-10_exposed_pads`, `lib-11_swapped_names`, `lib-11_transistor_pads`, `lib-11_transistor_polarity`, `lib-15_no_power_pins`, `lib-16_pin_maps`, `lib-16_pins_and_pads`, `lib-18_tabbed_footprint`, `lib-19_hidden_pins`, `lib-1_other_pads`, `lib-2_hdmi_and_rs232`, `lib-2_standard_pinouts`, `lib-32_variant_pins`, `lib-4_pin_types`, `lib-5_pin_counts`, `lib-7_hidden_reset_function`, `logic-1_contradicting_outputs`, `logic-2_shared_events`, `logic-2_two_controllers`, `logic-3_fan_out`, `logic-4_register_total`, `logic-4_total_current`, `logic-5_switched_supply`, `logic-5_waiting_controllers`, `logic-6_pin_currents`, `logic-7_fan_tach`, `logic-7_flags_and_coils`, `logic-7_mcu_open_drain_receiver`, `logic-7_mcu_switched_resistor`, `logic-7_open_drain`, `logic-8_polarity`, `logic-8_port_power`, `lvl-10_high_output_levels`, `lvl-11_loaded_shifters`, `lvl-11_receiver_pulls`, `lvl-12_direction_pins`, `lvl-13_output_enables`, `lvl-14_channel_directions`, `lvl-15_mosfet_on_fast_lines`, `lvl-16_default_output`, `lvl-1_foreign_pull_ups`, `lvl-2_low_output_levels`, `lvl-3_dead_weight_translators`, `lvl-3_inner_pull_ups`, `lvl-4_translator_pull_ups`, `lvl-5_one_way_signals`, `lvl-6_free_bank`, `lvl-6_shared_free_pins`, `lvl-7_several_rails`, `lvl-7_supplies_without_signals`, `lvl-8_shifted_ground`, `lvl-9_gate_reference`, `lvl-9_line_switches`, `mem-10_ddr_reset_cke`, `mem-10_held_from_power_up`, `mem-11_eeprom_write_protect`, `mem-12_card_power`, `mem-13_octal_flash_strobe`, `mem-1_sd_pull_ups`, `mem-2_byte_lanes`, `mem-3_clk_and_detect_pulls`, `mem-3_internal_pulls`, `mem-4_flash_control_pins`, `mem-5_card_detect_switch`, `mem-5_detect_polarity`, `mem-6_emmc_supply_and_reset`, `mem-7_uhs_on_fixed_supply`, `mem-8_ddr_zq`, `mem-9_vref_vtt`, `mux-1_controller_functions`, `mux-1_swapped_signals`, `mux-1_transceivers_and_hubs`, `mux-2_pin_lacks_function`, `mux-3_free_pins`, `mux-4_reset_pin_as_gpio`, `mux-5_debug_pins_reused`, `mux-6_analog_on_digital_pin`, `mux-7_i2s_data_pin`, `mux-7_signal_on_two_pins`, `mux-7_two_roles`, `mux-8_named_functions`, `mux-8_tolerant_pins`, `mux-9_module_pins`, `name-11_negative_rail_names`, `name-11_negative_regulators`, `name-12_designators`, `name-12_reused_sheets`, `name-13_power_net_form`, `name-1_inverted_signal_styles`, `name-3_unnamed_voltage`, `name-4_port_pins`, `name-5_designator_gaps`, `name-6_child_mcu`, `name-6_child_power`, `name-6_per_sheet_designators`, `name-7_no_strict_power_names`, `name-8_moving_rails`, `name-8_set_over_i2c`, `pas-10_hold_capacitors`, `pas-11_class_3_capacitors`, `pas-12_snubbers`, `pas-13_output_capacitors`, `pas-14_cold_electrolytics`, `pas-15_capacitors_that_reverse`, `pas-16_ceramic_bulk`, `pas-17_stiff_capacitors`, `pas-18_resistors_in_sulfur`, `pas-19_resistor_ahead_of_clamp`, `pas-1_converter_parts`, `pas-1_datasheet_kind`, `pas-20_commercial_passives`, `pas-21_barrier_without_mains`, `pas-21_unrated_safety_capacitors`, `pas-22_resistor_drift`, `pas-23_high_voltage_divider`, `pas-23_unknown_voltage`, `pas-24_current_noise`, `pas-25_sense_terminals`, `pas-25_shunt_technology`, `pas-26_antenna_line`, `pas-26_wirewound`, `pas-27_array_neighbours`, `pas-28_ntc_self_heating`, `pas-29_inrush_bypass`, `pas-2_set_pin_leakage`, `pas-30_ferrite_saturation`, `pas-31_core_loss`, `pas-32_inductor_pairs`, `pas-32_stray_fields`, `pas-33_self_resonance`, `pas-34_beads_as_inductors`, `pas-35_undamped_beads`, `pas-36_choke_for_a_slow_bus`, `pas-37_flyback_transformer`, `pas-38_dcr_sensing`, `pas-39_thermal_ageing`, `pas-3_soft_start_leakage`, `pas-40_mixed_grades`, `pas-41_wasted_precision`, `pas-42_input_filters`, `pas-43_parts_that_cannot_exist`, `pas-4_backup_leakage`, `pas-5_megohm_dividers`, `pas-6_timing_capacitors`, `pas-7_signal_capacitors`, `pas-8_vibration`, `pas-9_singing_capacitors`, `pin-10_polyfuse_hold`, `pin-11_fuse_above_contacts`, `pin-11_series_switches`, `pin-12_joined_sources`, `pin-13_series_diode`, `pin-14_ringing_inputs`, `pin-15_fuse_voltage`, `pin-16_restart_loop`, `pin-16_sagging_inputs`, `pin-17_reverse_switch_gates`, `pin-18_usb_on_low_supply`, `pin-19_joined_pins`, `pin-1_reversed_inputs`, `pin-2_fuse_inrush`, `pin-3_series_parts`, `pin-3_shared_rail`, `pin-3_unprotected_outputs`, `pin-4_main_cells`, `pin-4_small_cells`, `pin-4_unfused_inputs`, `pin-5_unclamped_inputs`, `pin-6_two_inputs`, `pin-6_unfiltered_inputs`, `pin-7_fuse_load`, `pin-7_hot_fuses`, `pin-7_limited_source`, `pin-8_tvs_standoff`, `pin-9_tvs_clamp`, `rail-10_bootstrap_capacitors`, `rail-11_feedback_sense_point`, `rail-12_on_time_and_duty`, `rail-12_usb_ports`, `rail-13_disabled_boost`, `rail-14_power_good_pull_ups`, `rail-15_enable_levels`, `rail-15_enables_held_off`, `rail-15_negative_ground`, `rail-16_soft_start_and_timing`, `rail-16_soft_start_maximum`, `rail-17_open_mode_pins`, `rail-18_bluepill_regulator`, `rail-18_external_vcc`, `rail-18_internal_supply_low`, `rail-18_module_schematic`, `rail-18_parallel_regulators`, `rail-19_analog_rail`, `rail-19_unfiltered_analog_supply`, `rail-1_unpowered_pins`, `rail-20_reference_inputs`, `rail-21_derated_output_caps`, `rail-22_inductor_values`, `rail-23_sibling_frequencies`, `rail-23_sibling_voltages`, `rail-24_open_enables`, `rail-25_low_input`, `rail-25_usb_ports`, `rail-26_slow_rectifiers`, `rail-27_power_selectors`, `rail-27_shunt_in_the_bom`, `rail-2_divider_output`, `rail-3_linked_board_names_voltage`, `rail-3_linked_boards_at_odds`, `rail-3_wrong_voltage_names`, `rail-4_fixed_output`, `rail-5_diode_feed`, `rail-5_own_supply_off`, `rail-5_power_through_parts`, `rail-5_unsourced_rail`, `rail-5_zener_shunt`, `rail-6_current_limit`, `rail-7_feedback_dividers`, `rail-8_output_capacitors`, `rail-9_no_headroom`, `rail-9_usb_ports`, `rate-10_led_current`, `rate-11_supply_range`, `rate-11_voltage_drop`, `rate-12_regulator_input`, `rate-13_diode_ratings`, `rate-14_signal_clamps`, `rate-16_dc_bias`, `rate-17_tantalum_and_electrolytic`, `rate-18_array_total`, `rate-18_coil_voltage`, `rate-18_dual_transistors`, `rate-18_load_current`, `rate-19_pd_vbus_ratings`, `rate-1_capacitor_voltage`, `rate-20_termination_fault`, `rate-21_regulator_heat`, `rate-22_zener_power`, `rate-23_optocoupler_drive`, `rate-24_led_reverse_voltage`, `rate-25_ripple_current`, `rate-26_electrolytic_life`, `rate-27_resistor_pulses`, `rate-28_inductor_heating`, `rate-28_ripple_heating`, `rate-29_parallel_jumpers`, `rate-29_zero_ohm_current`, `rate-2_resistor_power`, `rate-2_supply_shunts`, `rate-30_film_slew`, `rate-31_series_capacitors`, `rate-32_surge_stages`, `rate-3_fault_current`, `rate-3_shunt_power`, `rate-4_mosfet_vds`, `rate-5_mosfet_heat`, `rate-5_shared_and_switched`, `rate-6_regulator_current`, `rate-6_summed_loads`, `rate-6_switching_converters`, `rate-7_dimmed_leds`, `rate-7_led_brightness`, `rate-8_temperature_ranges`, `rate-9_resistor_voltage`, `rf-1_tuning_network`, `rf-2_pi_network`, `rf-3_dc_blocks`, `rf-4_filter_and_balun`, `rf-4_test_access`, `rf-5_front_end_controls`, `rf-6_radio_crystal_tolerance`, `rf-7_module_antenna`, `rf-8_dc_feeds`, `rf-9_open_ports`, `seq-10_product_states`, `seq-11_supervisor_threshold`, `seq-12_reset_of_nothing`, `seq-13_supply_levels`, `seq-14_supply_ramps`, `seq-1_free_supplies`, `seq-1_isolator_supplies`, `seq-1_ordered_supplies`, `seq-2_enable_loops`, `seq-3_card_supply`, `seq-4_soft_start`, `seq-5_bleeder`, `seq-6_hard_turn_on`, `seq-7_rise_together`, `seq-7_supply_order`, `seq-8_reset_by_rc`, `seq-9_processor_supplies`, `seq-9_switched_supplies`, `ser-10_rs485_idle_bias`, `ser-11_rs485_enable_pulls`, `ser-12_swapped_bus_lines`, `ser-13_can_termination_place`, `ser-14_can_split_termination`, `ser-15_can_mode_pins`, `ser-16_can_fd_data_rate`, `ser-17_logic_supply`, `ser-18_shared_chip_select`, `ser-19_chip_select_pull_up`, `ser-1_uart_not_crossed`, `ser-20_rs232_into_mcu`, `ser-21_modem_lines`, `ser-21_transistor_circuits`, `ser-22_parasitic_power`, `ser-23_bus_ground`, `ser-24_unit_loads`, `ser-25_termination_without_power`, `ser-2_chip_select_grounded`, `ser-3_can_termination_switch`, `ser-4_lvds_termination`, `ser-5_incomplete_buses`, `ser-6_device_left_out`, `ser-7_can_lines_crossed`, `ser-8_flow_control_not_crossed`, `ser-9_rs485_termination`, `short-10_clamped_rails`, `short-11_output_conflict`, `short-11_released_outputs`, `short-12_pair_halves_tied`, `short-1_shunted_parts`, `short-1_switch_contacts`, `short-2_name_collision`, `short-3_branches`, `short-3_closed_buttons`, `short-3_fitted_options`, `short-3_switched_supply`, `short-4_low_resistance`, `short-4_power_rating`, `short-4_rating_by_value`, `short-5_fixture_short`, `short-5_supply_pins_swapped`, `short-5_unused_functions`, `short-6_io_tied_to_rail`, `short-6_logic_driven_names`, `short-6_power_controller`, `short-6_sense_nets`, `short-6_shared_supply_pins`, `short-7_linked_parts`, `short-7_shorted_ios`, `short-8_ahead_of_the_fuse`, `short-9_forward_diodes`, `test-1_unconnected_pins`, `test-3_harness_pins`, `test-5_bring_up_test_points`, `test-6_bring_up_nets`, `test-8_pogo_needles`, `usb-10_plug_rd`, `usb-11_one_orientation`, `usb-12_battery_devices`, `usb-12_vbus_open`, `usb-13_vbus_sense`, `usb-14_hub_port_power`, `usb-14_hub_power_modes`, `usb-14_hub_straps`, `usb-15_one_lane`, `usb-16_vbus_gnd_pins`, `usb-17_id_pin`, `usb-18_cc_protection`, `usb-18_ucpd_capacitance`, `usb-19_receptacle_variant`, `usb-1_no_rd`, `usb-20_dead_battery`, `usb-2_side_contacts`, `usb-3_sbu_pull_downs`, `usb-4_shield`, `usb-5_device_bulk`, `usb-6_host_bulk`, `usb-7_two_terminations`, `usb-8_cc_role`, `usb-8_hub_ports`, `usb-8_linked_board`, `usb-9_cc_tied`, `wire-10_hidden_power_pins`, `wire-11_unnamed_nets`, `wire-12_two_scopes`, `wire-13_output_to_nowhere`, `wire-13_passive_loads`, `wire-14_ground_pin_not_ground`, `wire-15_ambiguous_joins`, `wire-16_bus_members`, `wire-17_silenced_rules`, `wire-18_two_names`, `wire-19_clean_erc`, `wire-19_open_drc`, `wire-1_bus_member_named_deeper`, `wire-1_bus_member_named_on_root`, `wire-1_single_pin_nets`, `wire-1_unlabelled_bus_apart`, `wire-2_similar_names`, `wire-3_dangling_labels`, `wire-4_sheet_pins`, `wire-5_signal_named_like_rail`, `wire-5_stacked_pin`, `wire-6_global_on_one_sheet`, `wire-7_flag_on_wired_pin`, `wire-8_open_pins`, `wire-9_flagged_required_pins`, `wire-9_unused_usb_supplies`.

<!-- berc:generated-end -->
