# `PIN-6` No input filter on a power input

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-done">●</span> done | easy, depends on NET-5 |

**Data it needs:** graph, part classes, rails, signal following.

<!-- berc:facts-end -->

**Looks at.** Power inputs, capacitors and ferrites on them.

**What it catches.** A power input that reaches the first switching regulator with no bulk capacitor, ferrite or LC filter of its own, only the regulator's local ceramic.

**Why it matters.** A switching regulator draws its input current in pulses at the switching frequency. Without a filter those pulses run back through the cable, which radiates and fails conducted-emission tests, and they disturb whatever shares the source. In the other direction the cable's noise reaches the regulator.

**Example.** A 2 MHz buck on a 1 m USB cable with only its 10 µF input ceramic: the input ripple current flows in the cable, and a conducted-emission scan of the board shows the switching frequency and its harmonics on the supply lines.

**How to check.** On each input up to the first switching regulator (`NET-5`, switching nodes `NET-6`): is there a capacitor beyond the regulator's own, or a ferrite or inductor in series? Report as a suggestion; the filter that is needed depends on the emission limits. The inputs that reach the same regulators are one finding.

**Fix.** A ferrite or small inductor with a bulk capacitor, damped so the LC does not ring (an electrolytic or a series R), sized so its output impedance stays below the regulator's negative input impedance.

**References.** SNVA538 (second-order input filter, damping, filter output impedance vs the regulator's input impedance); AN88 (damping the input with a capacitor that has ESR).

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only PIN-6` reports on it.

### `pin-6_two_inputs`

<div class="berc-sheet" markdown>
![The test schematic pin-6_two_inputs](../../assets/schematics/pin-6_two_inputs.svg#only-light){ width="1712" }
![The test schematic pin-6_two_inputs](../../assets/schematics/pin-6_two_inputs-dark.svg#only-dark){ width="1712" }
</div>

```text
  suggestion PIN-6 #q12     power from J1.1 (Pin_1) (/+VIN_A) and J2.1 (Pin_1) (/+VIN_B) reaches the switching regulator U1 with only its own C1: no ferrite, inductor or bulk capacitor filters the input
                            net /+VIN_A, net /+VIN_B, part J1, part J2, part U1
                            related: part C1, pin J1.1, pin J2.1
                            fix: a ferrite or small inductor with a bulk capacitor, damped (an electrolytic or a series R) so the LC does not ring
  suggestion PIN-6 #b30     power from J3.1 (Pin_1) (/+VIN_C) reaches the switching regulator U2 with only its own C3: no ferrite, inductor or bulk capacitor filters the input
                            net /+VIN_C, part J3, part U2
                            related: part C3, pin J3.1
                            fix: a ferrite or small inductor with a bulk capacitor, damped (an electrolytic or a series R) so the LC does not ring
```

### `pin-6_unfiltered_inputs`

<div class="berc-sheet" markdown>
![The test schematic pin-6_unfiltered_inputs](../../assets/schematics/pin-6_unfiltered_inputs.svg#only-light){ width="2495" }
![The test schematic pin-6_unfiltered_inputs](../../assets/schematics/pin-6_unfiltered_inputs-dark.svg#only-dark){ width="2495" }
</div>

```text
  suggestion PIN-6 #vm1     power from J1.A9 (VBUS) (+5V_USB) reaches the switching regulator U1 with only its own C1: no ferrite, inductor or bulk capacitor filters the input
                            net +5V_USB, part J1, part U1
                            related: part C1, pin J1.A9
                            fix: a ferrite or small inductor with a bulk capacitor, damped (an electrolytic or a series R) so the LC does not ring
```

PIN-6 also fires on the test schematics of other checks: `bat-6_restart_loop`, `bkf-4_live_output`, `bom-16_precision_tolerance`, `dbg-7_enable_pulls`, `dec-11_external_vcc`, `dec-6_bulk_capacitance`, `dec-6_set_frequency`, `gnd-1_regulator_grounds`, `lay-25_hot_switches`, `lay-31_hot_loops`, `lay-32_feedback_tracks`, `leak-1_rail_dividers`, `lib-4_pin_types`, `lvl-8_shifted_ground`, `name-3_unnamed_voltage`, `pas-13_output_capacitors`, `pas-16_ceramic_bulk`, `pas-1_datasheet_kind`, `pas-22_resistor_drift`, `pas-25_shunt_technology`, `pas-26_wirewound`, `pas-27_array_neighbours`, `pas-30_ferrite_saturation`, `pas-31_core_loss`, `pas-32_inductor_pairs`, `pas-32_stray_fields`, `pas-34_beads_as_inductors`, `pas-35_undamped_beads`, `pas-38_dcr_sensing`, `pas-39_thermal_ageing`, `pas-3_soft_start_leakage`, `pas-40_mixed_grades`, `pas-41_wasted_precision`, `pas-42_input_filters`, `pas-5_megohm_dividers`, `pin-14_ringing_inputs`, `pin-16_restart_loop`, `pin-16_sagging_inputs`, `pin-3_unprotected_outputs`, `pin-4_unfused_inputs`, `pin-7_limited_source`, `pin-9_tvs_clamp`, `rail-11_feedback_sense_point`, `rail-12_on_time_and_duty`, `rail-12_usb_ports`, `rail-14_power_good_pull_ups`, `rail-15_enable_levels`, `rail-15_negative_ground`, `rail-17_open_mode_pins`, `rail-18_internal_supply_low`, `rail-18_parallel_regulators`, `rail-20_reference_inputs`, `rail-21_derated_output_caps`, `rail-22_inductor_values`, `rail-23_sibling_frequencies`, `rail-23_sibling_voltages`, `rail-24_open_enables`, `rail-25_low_input`, `rail-25_usb_ports`, `rail-2_divider_output`, `rail-3_wrong_voltage_names`, `rail-7_feedback_dividers`, `rate-27_resistor_pulses`, `rate-28_ripple_heating`, `rate-30_film_slew`, `rate-6_switching_converters`, `seq-14_supply_ramps`, `seq-2_enable_loops`, `seq-4_soft_start`, `seq-8_reset_by_rc`, `short-6_power_controller`.

<!-- berc:generated-end -->
