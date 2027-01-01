# `DEC-7` Fewer decoupling capacitors than power pins

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | easy, depends on NET-5 |

**Data it needs:** graph, part classes, rails, values, pin roles.

<!-- berc:facts-end -->

**Looks at.** Power pins per part and rail, capacitors on that rail.

**What it catches.** A part with N power-input pins on one rail and fewer than N small capacitors on that rail, when the part's datasheet (or the default rule) wants one per pin.

**Why it matters.** A shared capacitor serves one pin well and the others through trace inductance; high-pin-count parts (MCUs, FPGAs, hubs) have their supply pins around the package so each edge of the die needs its own local charge. Too few capacitors is the most common sign of a symbol whose power pins were drawn stacked and decoupled as one.

**Example.** An STM32F4 in LQFP100 with its VDD/VSS pairs on all four sides of the package, and four 100 nF on `+3V3` shared with a flash chip and a CAN transceiver: fewer capacitors than the MCU's supply pairs alone. AN4488 §8.3 asks one 100 nF per supply pair.

**How to check.** Count power-input pins per part per rail and the capacitors of ≤ 1 µF on that rail; capacitors already counted for another part on the same rail reduce the pool. A part gets the capacitors on its own sheet first, then those left over on other sheets. A reference pin (`VREF_A` of a translator) and a contact of an analog switch are no supply pins. Report the deficit.

Two kinds of capacitor count for one part only. A capacitor between two of a part's power pins on two rails counts for that part on both: an inverting regulator's input capacitor runs from VIN to its GND pin on the negative output. A regulator also counts the non-polarized capacitors above 1 µF on its input, the ceramic input capacitors its datasheet asks for, shared among the regulators on that rail. A finding names the capacitors on the rail that did not count and why: larger than 1 µF, polarized, or counted for another regulator.

Some pins do not need one capacitor each:

- The neighbouring pins of one name on a regulator or DC/DC module are one terminal (`VIN` on pins 13 and 14).
- The inputs of a regulator inside an MCU (`VDDLDO`, `VDDSMPS`) take one larger ceramic per name: AN5419 asks one 4.7 µF for all `VDDLDO` pins.
- A supply the chip makes itself (`VCAP`, `VCOMH`) takes the capacitor its datasheet states, so it is left out.

Several parts short of capacitors on one rail are one finding.

**Fix.** One capacitor per power pin, placed at the pin.

**References.** AN4488 §8.3; AN2586 §6.4; MT-101 "Localized high frequency decoupling recommendations".

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."DEC-7"]`, or for one run with `--set DEC-7.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `DEC-7.max_decoupling` | 0.000001 F | the largest capacitor counted as a pin's local decoupling |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only DEC-7` reports on it.

### `dec-7_caps_per_pin`

<div class="berc-sheet" markdown>
![The test schematic dec-7_caps_per_pin](../../assets/schematics/dec-7_caps_per_pin.svg#only-light){ width="2706" }
![The test schematic dec-7_caps_per_pin](../../assets/schematics/dec-7_caps_per_pin-dark.svg#only-dark){ width="2706" }
</div>

```text
  warning    DEC-7 #d6k     U1 has 4 power pins on +3V3 (U1.1 (VDD), U1.2 (VDD), U1.3 (VDD) and U1.4 (VDD)) and 2 of the 4 capacitors of at most 1 µF are left for it after U2 and U3
                            net +3V3, part U1
                            related: part U2, part U3, pin U1.1, pin U1.2, pin U1.3, pin U1.4
                            max_decoupling = 1 µF (derived DEC-7 default)
                            fix: one capacitor per power pin, placed at the pin
```

### `dec-7_caps_per_sheet`

<div class="berc-sheet" markdown>
![The test schematic dec-7_caps_per_sheet](../../assets/schematics/dec-7_caps_per_sheet.svg#only-light){ width="1291" }
![The test schematic dec-7_caps_per_sheet](../../assets/schematics/dec-7_caps_per_sheet-dark.svg#only-dark){ width="1291" }
</div>

```text
  warning    DEC-7 #04h     U1 has 1 power pin on +3V3 (U1.1 (VDD)) and 0 of the 2 capacitors of at most 1 µF are left for it after U2
                            net +3V3, part U1
                            related: part U2, pin U1.1
                            max_decoupling = 1 µF (derived DEC-7 default)
                            fix: one capacitor per power pin, placed at the pin
```

### `dec-7_regulator_caps`

<div class="berc-sheet" markdown>
![The test schematic dec-7_regulator_caps](../../assets/schematics/dec-7_regulator_caps.svg#only-light){ width="704" }
![The test schematic dec-7_regulator_caps](../../assets/schematics/dec-7_regulator_caps-dark.svg#only-dark){ width="704" }
</div>

```text
  warning    DEC-7 #dm6     U2 has 1 power pin on +12V (U2.1 (VIN)) and there are no capacitors of at most 1 µF on it; C4 is not counted: polarized
                            net +12V, part U2
                            related: part C4, pin U2.1
                            max_decoupling = 1 µF (derived DEC-7 default)
                            fix: one capacitor per power pin, placed at the pin
  warning    DEC-7 #cjb     U3 has 2 power pins on +3V3 (U3.1 (VDD) and U3.2 (VDDA)) and 1 of the 1 capacitors of at most 1 µF serve it; C6 is not counted: above 1 µF
                            net +3V3, part U3
                            related: part C6, pin U3.1, pin U3.2
                            max_decoupling = 1 µF (derived DEC-7 default)
                            fix: one capacitor per power pin, placed at the pin
```

### `dec-7_regulator_terminals`

<div class="berc-sheet" markdown>
![The test schematic dec-7_regulator_terminals](../../assets/schematics/dec-7_regulator_terminals.svg#only-light){ width="1735" }
![The test schematic dec-7_regulator_terminals](../../assets/schematics/dec-7_regulator_terminals-dark.svg#only-dark){ width="1735" }
</div>

```text
  warning    DEC-7 #g6j     +1V8 has 1 capacitor of at most 1 µF for the 4 power pins of 2 parts: 3 missing, at U3 and U4
                            net +1V8, part U3, part U4
                            related: part C7, pin U3.1, pin U3.2, pin U4.1, pin U4.2
                            max_decoupling = 1 µF (derived DEC-7 default)
                            fix: one capacitor per power pin, placed at the pin
  warning    DEC-7 #r68     U2 has 1 power pin on /+VSMPS_B (U2.5 (VDDSMPS)) and there are no capacitors of at most 1 µF on it; C5 is not counted: polarized
                            net /+VSMPS_B, part U2
                            related: part C5, pin U2.5
                            max_decoupling = 1 µF (derived DEC-7 default)
                            fix: one capacitor per power pin, placed at the pin
```

DEC-7 also fires on the test schematics of other checks: `bom-18_left_out`, `clk-21_fpga_clock_pins`, `clk-22_spread_spectrum`, `conn-10_few_grounds`, `conn-4_no_ground`, `conn-8_micro_hdmi_pinout`, `dec-2_too_little_on_a_rail`, `dec-6_set_frequency`, `drv-24_braking_energy`, `drv-5_inverter_gate_resistor`, `drv-7_half_bridge_snubber`, `drv-7_integrated_switches`, `eth-3_mdio_pull_up`, `eth-8_pair_order`, `gnd-1_regulator_grounds`, `gnd-1_split_grounds`, `gnd-2_isolated_converters`, `gnd-3_split_ground_joints`, `gnd-5_parts_across_barrier`, `hs-16_clock_outputs`, `hs-17_esd_array_supply`, `hs-3_buffered_clock`, `hs-7_usb_dp_dm_swapped`, `i2c-21_bus_capacitance`, `i2c-4_pull_up_to_signal`, `i2c-6_coarse_connectors`, `i2c-8_weak_pull_ups`, `io-4_shared_enable`, `lay-16_vias_and_pours`, `lay-17_far_capacitor`, `lay-25_hot_switches`, `lay-25_two_outputs`, `lay-27_return_vias`, `logic-1_contradicting_outputs`, `mem-10_ddr_reset_cke`, `mem-12_card_power`, `mem-1_sd_pull_ups`, `mem-2_byte_lanes`, `mem-3_clk_and_detect_pulls`, `mem-8_ddr_zq`, `mem-9_vref_vtt`, `pas-11_class_3_capacitors`, `pas-15_capacitors_that_reverse`, `pas-26_wirewound`, `pas-31_core_loss`, `pas-32_stray_fields`, `pas-36_choke_for_a_slow_bus`, `pas-39_thermal_ageing`, `pas-4_backup_leakage`, `pas-6_timing_capacitors`, `pin-2_fuse_inrush`, `pin-3_unprotected_outputs`, `pin-4_main_cells`, `pin-6_unfiltered_inputs`, `rail-15_negative_ground`, `rail-18_external_vcc`, `rail-18_module_schematic`, `rail-19_unfiltered_analog_supply`, `rail-20_reference_inputs`, `rail-23_sibling_frequencies`, `rail-3_linked_board_names_voltage`, `rail-5_own_supply_off`, `rail-5_power_through_parts`, `rail-6_current_limit`, `rate-17_tantalum_and_electrolytic`, `rate-25_ripple_current`, `rate-26_electrolytic_life`, `rate-27_resistor_pulses`, `rate-28_inductor_heating`, `rate-28_ripple_heating`, `rate-30_film_slew`, `rate-6_switching_converters`, `seq-14_supply_ramps`, `seq-1_free_supplies`, `seq-1_isolator_supplies`, `seq-1_ordered_supplies`, `seq-3_card_supply`, `seq-4_soft_start`, `seq-8_reset_by_rc`, `seq-9_processor_supplies`, `seq-9_switched_supplies`, `ser-10_rs485_idle_bias`, `ser-11_rs485_enable_pulls`, `ser-12_swapped_bus_lines`, `ser-13_can_termination_place`, `ser-14_can_split_termination`, `ser-15_can_mode_pins`, `ser-16_can_fd_data_rate`, `ser-1_uart_not_crossed`, `ser-20_rs232_into_mcu`, `ser-23_bus_ground`, `ser-24_unit_loads`, `ser-25_termination_without_power`, `ser-3_can_termination_switch`, `ser-4_lvds_termination`, `ser-8_flow_control_not_crossed`, `ser-9_rs485_termination`, `short-6_logic_driven_names`, `short-6_shared_supply_pins`, `test-1_unconnected_pins`, `test-4_bootstrap_nodes`, `usb-12_battery_devices`, `usb-14_hub_port_power`, `usb-6_host_bulk`.

<!-- berc:generated-end -->
