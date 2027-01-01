# `CONN-4` Connector without a ground pin

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | easy, depends on NET-5 |

**Data it needs:** graph, part classes, rails.

<!-- berc:facts-end -->

**Looks at.** Connector pins, ground nets.

**What it catches.** A connector carrying signals or power with no pin on a ground net.

**Why it matters.** Every signal current needs a return path. Without a ground pin the return takes whatever path is left: the shield, the mains earth of two power supplies, the USB cable of the laptop that is also plugged in. The loop is large, the ground offset is undefined, and single-ended signals are read against a reference that moves. Even differential buses need it: CAN and RS-485 receivers have a limited common-mode range, and the 0 V wire is what keeps the nodes inside it.

**Example.** A CAN node with a 2-pin terminal for CAN_H and CAN_L only, on a machine where the nodes are powered from different supplies: the common mode drifts by volts as motors start, and the node drops off the bus. The de facto DE-9 pinout carries CAN_GND on pin 3 for this reason.

**How to check.** A connector (by designator class) whose pins carry nets but none of them a ground (`NET-5`); connectors that are isolated by design (relay contacts, a photo-MOS output, an isolated sensor input) are waived.

**Fix.** A ground pin next to the signals; for a differential bus the reference ground of the transceiver, or a documented reason why the other end provides it.

**References.** Wikipedia, CAN bus "Layers" (DE-9 pin 3 GND, the 0 V rail); Ott chapter 3 (grounding, §3.4 ground loops); Johnson & Graham §9.1 (return current through connector pins).

<!-- berc:generated (written by `just book`) -->

CONN-4 also fires on the test schematics of other checks: `ana-10_opamp_feedback`, `ana-11_unused_channels`, `ana-13_separate_adc`, `ana-15_shunt_range`, `ana-16_gain_resistor_range`, `ana-22_bias_divider_caps`, `ana-26_absolute_maximum`, `ana-27_battery_shunt`, `ana-27_motor_phase`, `ana-27_stated_direction`, `ana-5_reference_divider`, `bom-10_high_ohm`, `bom-16_precision_tolerance`, `boot-1_floating_boot_pin`, `conn-11_contact_current`, `conn-17_one_plug_series`, `dbg-6_free_adc_pin`, `dbg-7_internal_pull`, `draw-10_bent_wire`, `draw-14_two_connectors`, `draw-52_label_islands`, `draw-56_whole_part`, `drv-10_reverse_rating`, `drv-13_switched_ground`, `drv-14_fan_connector`, `drv-15_shunt_and_bipolar`, `drv-16_bootstrap_diodes`, `drv-19_gate_resistor`, `drv-20_driver_lockout`, `drv-21_gate_near_threshold`, `drv-21_gate_with_diodes`, `drv-23_parallel_gates`, `drv-24_braking_energy`, `drv-25_relay_contacts`, `drv-26_changeover_contacts`, `drv-3_pwm_gate`, `drv-7_half_bridge_snubber`, `eth-13_magnetics_ratings`, `eth-5_bob_smith`, `eth-5_termination_inside`, `eth-7_led_straps`, `eth-8_pair_order`, `gnd-5_optocoupler_one_ground`, `gnd-6_coupler_ratings`, `i2c-14_push_pull_translator`, `io-11_line_switches`, `io-16_high_rail_divider`, `io-17_hot_board`, `io-19_slow_edges`, `io-20_bus_hold`, `io-2_switch_selects`, `io-3_held_off`, `io-4_default_states`, `io-9_fought_outputs`, `io-9_power_up_pulse`, `lay-12_filled_planes`, `lay-12_solid_pads`, `lay-25_hot_switches`, `lay-33_exposed_pads`, `lay-37_at_the_limits`, `lay-37_below_the_limits`, `lay-41_plane_edge`, `leak-3_expander_pins`, `lib-16_pins_and_pads`, `lib-2_hdmi_and_rs232`, `lib-7_hidden_reset_function`, `lvl-12_direction_pins`, `lvl-13_output_enables`, `lvl-14_channel_directions`, `lvl-15_mosfet_on_fast_lines`, `lvl-16_default_output`, `lvl-5_one_way_signals`, `lvl-7_supplies_without_signals`, `lvl-8_shifted_ground`, `mux-1_transceivers_and_hubs`, `mux-7_signal_on_two_pins`, `mux-8_tolerant_pins`, `name-11_negative_rail_names`, `pas-10_hold_capacitors`, `pas-14_cold_electrolytics`, `pas-18_resistors_in_sulfur`, `pas-20_commercial_passives`, `pas-25_sense_terminals`, `pas-25_shunt_technology`, `pas-26_wirewound`, `pas-29_inrush_bypass`, `pas-5_megohm_dividers`, `pas-6_timing_capacitors`, `pin-11_fuse_above_contacts`, `pin-19_joined_pins`, `pin-1_reversed_inputs`, `pin-3_shared_rail`, `pin-5_unclamped_inputs`, `rail-15_enable_levels`, `rail-19_analog_rail`, `rail-27_power_selectors`, `rail-27_shunt_in_the_bom`, `rail-4_fixed_output`, `rail-5_power_through_parts`, `rate-23_optocoupler_drive`, `rate-3_shunt_power`, `seq-12_reset_of_nothing`, `seq-1_isolator_supplies`, `ser-23_bus_ground`, `short-12_pair_halves_tied`, `short-5_supply_pins_swapped`, `short-5_unused_functions`, `short-7_shorted_ios`, `usb-1_no_rd`, `usb-20_dead_battery`.

<!-- berc:generated-end -->
