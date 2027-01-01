# `DRV-7` No snubber on a half-bridge output

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | easy, depends on NET-6 |

**Data it needs:** graph, part classes, rails.

<!-- berc:facts-end -->

**Looks at.** Switching nodes (`NET-6`).

**What it catches.** A half-bridge switching node (the midpoint of two FETs in a DC-DC converter, motor driver or class-D stage) with no RC snubber to ground or across the low-side FET, and no footprint for one.

**Why it matters.** The node rings at every edge: the FET's output capacitance resonates with the loop inductance of the layout. The overshoot can exceed the FET's drain rating, and the ringing radiates at tens to hundreds of megahertz. An RC snubber damps it; without at least a footprint the fix needs a rework.

**Example.** A 48 V motor half bridge built with 60 V FETs: a switch-node overshoot of 15-20 V at turn-off, ringing at around 100 MHz, already takes the FETs into avalanche. A snubber sized from the measured ring (AN11160: a capacitor of 1-2 times the node's parasitic capacitance, then the resistor tuned for the lowest peak) damps it to a single overshoot, provided the footprint is there.

**How to check.** Switching nodes (`NET-6`) without a series RC to ground or to the opposite rail. A converter's switching node is the net between its switch pin (`SW`, `LX`, `PH`) and an inductor. A supply or signal pin behind a filter inductor or choke (`VPHY`, `CANH`) is none. A node with MOSFETs outside the controller, or with a catch or output diode to ground or a rail, is a warning. A converter with its switches inside keeps that loop within its package, so a missing footprint is a suggestion there. The core converter of an MCU (`VLXSMPS`) is left out.

**Fix.** Place a snubber footprint at each low-side FET (or across the high side); size it from the measured ring frequency (AN11160).

**References.** AN11160 §2 "Designing the snubber - theory", §4 "Designing the snubber - in practice"; SLUA618 §2.8 "Effects of Parasitic Components"; Wikipedia, Snubber "Resistor-capacitor (RC)".

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only DRV-7` reports on it.

### `drv-7_filter_inductors`

<div class="berc-sheet" markdown>
![The test schematic drv-7_filter_inductors](../../assets/schematics/drv-7_filter_inductors.svg#only-light){ width="1309" }
![The test schematic drv-7_filter_inductors](../../assets/schematics/drv-7_filter_inductors-dark.svg#only-dark){ width="1309" }
</div>

```text
  suggestion DRV-7 #etg     switching node /SW of U3 has no RC snubber to ground or a rail, not even a footprint
                            net /SW, part U3
                            fix: place a series RC footprint from the node to ground (across the low side); size it from the measured ring frequency (AN11160)
```

### `drv-7_half_bridge_snubber`

<div class="berc-sheet" markdown>
![The test schematic drv-7_half_bridge_snubber](../../assets/schematics/drv-7_half_bridge_snubber.svg#only-light){ width="2505" }
![The test schematic drv-7_half_bridge_snubber](../../assets/schematics/drv-7_half_bridge_snubber-dark.svg#only-dark){ width="2505" }
</div>

```text
  warning    DRV-7 #ssa     switching node /PHASE_A of Q1 and Q2 has no RC snubber to ground or a rail, not even a footprint
                            net /PHASE_A, part Q1, part Q2
                            fix: place a series RC footprint from the node to ground (across the low side); size it from the measured ring frequency (AN11160)
  suggestion DRV-7 #eet     switching node /SW1 of U1 has no RC snubber to ground or a rail, not even a footprint
                            net /SW1, part U1
                            fix: place a series RC footprint from the node to ground (across the low side); size it from the measured ring frequency (AN11160)
```

### `drv-7_integrated_switches`

<div class="berc-sheet" markdown>
![The test schematic drv-7_integrated_switches](../../assets/schematics/drv-7_integrated_switches.svg#only-light){ width="2570" }
![The test schematic drv-7_integrated_switches](../../assets/schematics/drv-7_integrated_switches-dark.svg#only-dark){ width="2570" }
</div>

```text
  warning    DRV-7 #bk1     switching node /SW_BIG of Q1, Q2 and U2 has no RC snubber to ground or a rail, not even a footprint
                            net /SW_BIG, part Q1, part Q2, part U2
                            fix: place a series RC footprint from the node to ground (across the low side); size it from the measured ring frequency (AN11160)
  warning    DRV-7 #36m     switching node /SW_DIODE of U4 has no RC snubber to ground or a rail, not even a footprint
                            net /SW_DIODE, part U4
                            fix: place a series RC footprint from the node to ground (across the low side); size it from the measured ring frequency (AN11160)
  suggestion DRV-7 #9cb     switching node /SW_SMALL of U1 has no RC snubber to ground or a rail, not even a footprint
                            net /SW_SMALL, part U1
                            fix: place a series RC footprint from the node to ground (across the low side); size it from the measured ring frequency (AN11160)
```

DRV-7 also fires on the test schematics of other checks: `ana-27_motor_phase`, `bat-6_low_lockout`, `bat-6_restart_loop`, `bkf-11_vbus_on_rail`, `bkf-4_live_output`, `bom-16_precision_tolerance`, `dbg-7_enable_pulls`, `dec-6_bulk_capacitance`, `dec-6_set_frequency`, `draw-26_calculation_noted`, `draw-26_no_calculation`, `drv-15_no_dead_time`, `drv-16_bootstrap`, `drv-16_bootstrap_diodes`, `drv-24_braking_energy`, `drv-6_back_to_back`, `gnd-1_regulator_grounds`, `io-16_pull_up_and_down`, `io-4_bridges_and_switches`, `io-5_random_outputs`, `lay-25_hot_switches`, `lay-31_hot_loops`, `lay-32_feedback_tracks`, `leak-1_rail_dividers`, `lvl-8_shifted_ground`, `name-11_negative_regulators`, `name-3_unnamed_voltage`, `name-8_set_over_i2c`, `pas-13_output_capacitors`, `pas-16_ceramic_bulk`, `pas-1_converter_parts`, `pas-1_datasheet_kind`, `pas-22_resistor_drift`, `pas-27_array_neighbours`, `pas-30_ferrite_saturation`, `pas-31_core_loss`, `pas-32_inductor_pairs`, `pas-32_stray_fields`, `pas-33_self_resonance`, `pas-34_beads_as_inductors`, `pas-35_undamped_beads`, `pas-38_dcr_sensing`, `pas-39_thermal_ageing`, `pas-3_soft_start_leakage`, `pas-40_mixed_grades`, `pas-41_wasted_precision`, `pas-42_input_filters`, `pas-5_megohm_dividers`, `pas-9_singing_capacitors`, `pin-13_series_diode`, `pin-14_ringing_inputs`, `pin-16_restart_loop`, `pin-16_sagging_inputs`, `pin-3_unprotected_outputs`, `pin-4_unfused_inputs`, `pin-6_unfiltered_inputs`, `pin-7_limited_source`, `pin-9_tvs_clamp`, `rail-11_feedback_sense_point`, `rail-12_on_time_and_duty`, `rail-12_usb_ports`, `rail-13_disabled_boost`, `rail-14_power_good_pull_ups`, `rail-15_negative_ground`, `rail-18_parallel_regulators`, `rail-20_reference_inputs`, `rail-21_derated_output_caps`, `rail-22_inductor_values`, `rail-23_sibling_frequencies`, `rail-23_sibling_voltages`, `rail-25_low_input`, `rail-25_usb_ports`, `rail-26_slow_rectifiers`, `rail-2_divider_output`, `rail-3_wrong_voltage_names`, `rail-7_feedback_dividers`, `rate-12_regulator_input`, `rate-16_dc_bias`, `rate-25_ripple_current`, `rate-26_electrolytic_life`, `rate-28_inductor_heating`, `rate-28_ripple_heating`, `rate-4_mosfet_vds`, `rate-6_switching_converters`, `seq-14_supply_ramps`, `seq-2_enable_loops`, `seq-4_soft_start`, `seq-8_reset_by_rc`, `test-4_bootstrap_nodes`, `wire-13_passive_loads`, `wire-14_ground_pin_not_ground`.

<!-- berc:generated-end -->
