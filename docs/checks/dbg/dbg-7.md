# `DBG-7` No unfitted pull-up or pull-down on an EN pin

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-done">●</span> done | easy, depends on netlist |

**Data it needs:** graph, part classes, rails, signal following.

<!-- berc:facts-end -->

**Looks at.** Enable pins (by name or `NET-7`), DNP flags.

**What it catches.** Enable pins of regulators, load switches and peripherals that are tied hard to a rail or driven from one place only, with no footprint to override the level.

**Why it matters.** At bring-up the first thing one wants is to power the board stage by stage: hold a regulator off to find which load shorts a rail, or force a switch on while the firmware that drives it does not exist yet. A pair of unpopulated pull-up and pull-down footprints does that with a dab of solder; without them it is a cut trace.

**Example.** A 1.8 V LDO whose EN is tied straight to its VIN: when the 1.8 V rail turns out shorted, the only way to tell whether the LDO or a load is at fault is lifting a pin.

**How to check.** Pins named `EN`, `ON`, `SHDN` and similar whose net is a rail directly, or a single driver, with no second resistor footprint on it. A pin left open is not reported if a pull inside the part holds it, up or down: by the part database (`pull` of a pin, or a resistor in the circuit of the part), such as the pull-down of PRTPWR/BC_EN of a USB2514B. A pull of a circuit does not count if its condition is surely not met while every supply is on. An open enable of a converter is still reported if the pull inside holds the converter off. A driven or rail-tied pin of a part with such a pull is reported too. The `PDR_ON` pin of an STM32 is left out: it turns the power-down reset on, not the part. A buck converter wired as an inverting one has its ground pins on the negative output, so EN on that net counts as EN on ground, and a resistor to it counts as the pull-down.

**Fix.** Drive EN through a resistor (or from a GPIO with a pull, `IO-3`) and add a DNM resistor to the other level.

**References.** XJTAG DFT (pull resistors to define a default that a controller can override); the regulator's datasheet (EN thresholds and input current). Test schematic `dbg-7_internal_pull` (U1, U2).

<!-- berc:generated (written by `just book`) -->

## Facts about the board

What `[intent]` in the [project file](../../project-file.md#say-what-kind-of-board-it-is) states changes this check. A severity or a value set for the check under `[checks]` wins.

| Fact | Effect | Reason |
|---|---|---|
| `stage = "study"` | one severity lower | the few boards of a study are reworked by hand, without a place for the part |
| `leakage = "very_low"` with a `battery` in `power` | one severity lower | a pull that is fitted there takes current at rest |

Why this hides no damage: the enable is driven as it is, with or without a place for a pull.

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only DBG-7` reports on it.

### `dbg-7_enable_pulls`

<div class="berc-sheet" markdown>
![The test schematic dbg-7_enable_pulls](../../assets/schematics/dbg-7_enable_pulls.svg#only-light){ width="2699" }
![The test schematic dbg-7_enable_pulls](../../assets/schematics/dbg-7_enable_pulls-dark.svg#only-dark){ width="2699" }
</div>

```text
  suggestion DBG-7 #tfg     U1.4 (EN) tied to +5V
                            net +5V, pin U1.4
                            fix: drive EN through a resistor (or from a GPIO with a pull) and add a DNM resistor to the other level
  suggestion DBG-7 #b29     U2.4 (EN) pulled up by R1 with no footprint to pull it down
                            net /EN_U2, pin U2.4
                            related: part R1
                            fix: drive EN through a resistor (or from a GPIO with a pull) and add a DNM resistor to the other level
  suggestion DBG-7 #7pq     U3.4 (EN) driven by U5.3 (PA0) only
                            net /EN_U3, pin U3.4
                            related: pin U5.3
                            fix: drive EN through a resistor (or from a GPIO with a pull) and add a DNM resistor to the other level
```

### `dbg-7_internal_pull`

<div class="berc-sheet" markdown>
![The test schematic dbg-7_internal_pull](../../assets/schematics/dbg-7_internal_pull.svg#only-light){ width="807" }
![The test schematic dbg-7_internal_pull](../../assets/schematics/dbg-7_internal_pull-dark.svg#only-dark){ width="807" }
</div>

```text
  suggestion DBG-7 #29y     U1.2 (PRTPWR2/BC_EN2) driven by J1.1 (Pin_1) only
                            net /PWR2_U1, pin U1.2
                            related: pin J1.1
                            fix: drive EN through a resistor (or from a GPIO with a pull) and add a DNM resistor to the other level
  suggestion DBG-7 #19e     U2.1 (PRTPWR1/BC_EN1) left with no pull either way
                            net unconnected-(U2-PRTPWR1{slash}BC_EN1-Pad1), pin U2.1
                            fix: drive EN through a resistor (or from a GPIO with a pull) and add a DNM resistor to the other level
  suggestion DBG-7 #2gz     U2.2 (PRTPWR2/BC_EN2) left with no pull either way
                            net unconnected-(U2-PRTPWR2{slash}BC_EN2-Pad2), pin U2.2
                            fix: drive EN through a resistor (or from a GPIO with a pull) and add a DNM resistor to the other level
```

### `dbg-7_supervisor_switch`

<div class="berc-sheet" markdown>
![The test schematic dbg-7_supervisor_switch](../../assets/schematics/dbg-7_supervisor_switch.svg#only-light){ width="1002" }
![The test schematic dbg-7_supervisor_switch](../../assets/schematics/dbg-7_supervisor_switch-dark.svg#only-dark){ width="1002" }
</div>

```text
  suggestion DBG-7 #bvq     U2.3 (EN) tied to +3V3
                            net +3V3, pin U2.3
                            fix: drive EN through a resistor (or from a GPIO with a pull) and add a DNM resistor to the other level
```

DBG-7 also fires on the test schematics of other checks: `ana-13_separate_adc`, `ana-2_clock_beside_analog`, `bat-3_load_on_battery`, `bat-6_low_lockout`, `bat-6_restart_loop`, `bat-8_fixed_battery`, `bkf-11_vbus_on_rail`, `bkf-12_pull_ups_to_switched_rail`, `bkf-1_switched_domain`, `bkf-2_lines_across_domains`, `bkf-3_translator_body_diodes`, `bkf-4_live_output`, `bkf-5_ldo_live_output`, `bkf-6_translator_references`, `bkf-7_fed_through_signals`, `bkf-8_device_off_on_live_bus`, `bkf-9_driven_while_off`, `bom-18_left_out`, `boot-2_shared_straps`, `boot-3_module_straps`, `boot-3_strap_with_led`, `boot-6_switch_defaults`, `clk-12_driven_crystal_pin`, `clk-13_oscillator_enable`, `clk-18_clock_fan_out`, `clk-21_fpga_clock_pins`, `dbg-13_card_without_warning`, `dbg-13_watched_input`, `dbg-15_builds`, `dbg-15_unfitted_memory`, `dbg-15_values`, `dbg-20_stuck_bus`, `dbg-27_jtag_enable_level`, `dbg-5_silent_flags`, `dbg-6_unmeasured_rails`, `dbg-9_switch_bypass`, `dec-2_too_little_on_a_rail`, `draw-12_right_to_left`, `draw-24_small_text`, `draw-40_signal_branch`, `draw-56_whole_part`, `draw-56_wire_would_do`, `drv-24_braking_energy`, `drv-5_held_drain`, `drv-5_inverter_gate_resistor`, `drv-5_no_values`, `drv-8_minimum_load`, `err-1_errata_in_the_circuit`, `eth-12_reset_before_clock`, `eth-6_ref_clk_direction`, `eth-9_phy_crystal_tolerance`, `i2c-11_device_off_on_live_bus`, `i2c-11_sensors_on_second_sheet`, `i2c-13_static_offset_buffers`, `i2c-14_push_pull_translator`, `i2c-19_segment_pull_ups_off`, `i2c-22_several_masters`, `i2c-5_address_collision`, `i2c-7_segments`, `io-3_enable_pulls`, `io-3_held_off`, `io-9_bootloader_outputs`, `lay-26_split_planes`, `lay-27_return_vias`, `lay-29_bus_lengths`, `lay-33_exposed_pads`, `lay-34_vias_in_pads`, `lay-41_plane_edge`, `lay-42_clock_beside_cable`, `lay-42_lines_and_pairs`, `lay-43_series_parts`, `lay-44_long_lines`, `lay-45_stubs`, `leak-2_pins_into_other_domains`, `lib-15_no_power_pins`, `lib-16_pin_maps`, `lib-16_pins_and_pads`, `lib-32_variant_pins`, `lib-4_pin_types`, `logic-1_contradicting_outputs`, `logic-3_fan_out`, `logic-5_waiting_controllers`, `logic-8_polarity`, `logic-8_port_power`, `lvl-13_output_enables`, `lvl-3_dead_weight_translators`, `lvl-8_shifted_ground`, `mem-12_card_power`, `mux-3_free_pins`, `mux-9_module_pins`, `name-8_set_over_i2c`, `pas-11_class_3_capacitors`, `pas-15_capacitors_that_reverse`, `pas-16_ceramic_bulk`, `pas-1_datasheet_kind`, `pas-22_resistor_drift`, `pas-2_set_pin_leakage`, `pas-30_ferrite_saturation`, `pas-32_inductor_pairs`, `pas-32_stray_fields`, `pas-34_beads_as_inductors`, `pas-37_flyback_transformer`, `pas-39_thermal_ageing`, `pas-3_soft_start_leakage`, `pas-8_vibration`, `pin-13_series_diode`, `pin-14_ringing_inputs`, `pin-16_sagging_inputs`, `pin-19_joined_pins`, `pin-1_reversed_inputs`, `pin-3_unprotected_outputs`, `pin-4_unfused_inputs`, `pin-5_unclamped_inputs`, `pin-7_fuse_load`, `pin-7_limited_source`, `rail-13_disabled_boost`, `rail-14_power_good_pull_ups`, `rail-15_enable_levels`, `rail-15_enables_held_off`, `rail-15_negative_ground`, `rail-17_open_mode_pins`, `rail-19_analog_rail`, `rail-20_reference_inputs`, `rail-21_derated_output_caps`, `rail-23_sibling_frequencies`, `rail-24_open_enables`, `rail-25_usb_ports`, `rail-26_slow_rectifiers`, `rail-27_power_selectors`, `rail-27_shunt_in_the_bom`, `rail-4_fixed_output`, `rail-5_power_through_parts`, `rail-6_current_limit`, `rate-11_voltage_drop`, `rate-19_pd_vbus_ratings`, `rate-28_inductor_heating`, `rate-30_film_slew`, `rf-3_dc_blocks`, `rf-5_front_end_controls`, `rf-8_dc_feeds`, `seq-10_product_states`, `seq-11_supervisor_threshold`, `seq-14_supply_ramps`, `seq-1_ordered_supplies`, `seq-2_enable_loops`, `seq-7_rise_together`, `seq-7_supply_order`, `seq-8_reset_by_rc`, `seq-9_switched_supplies`, `ser-21_modem_lines`, `ser-21_transistor_circuits`, `short-11_output_conflict`, `short-2_name_collision`, `short-6_logic_driven_names`, `short-6_power_controller`, `test-4_bootstrap_nodes`, `test-4_forty_rails`, `test-6_bring_up_nets`, `usb-14_hub_port_power`, `usb-14_hub_power_modes`, `usb-14_hub_straps`, `usb-17_id_pin`, `usb-20_dead_battery`, `usb-5_device_bulk`, `usb-6_host_bulk`, `usb-8_cc_role`, `usb-8_hub_ports`, `wire-2_similar_names`.

<!-- berc:generated-end -->
