# `TEST-6` Clock, reset or enable net without a test point

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-done">●</span> done | mid, depends on `NET-7` |

**Data it needs:** graph, part classes, rails, pin roles.

<!-- berc:facts-end -->

**Looks at.** Nets with a reset input, clock output, power-good output or enable input of a fitted IC, by the pin's role, the vendor's reset data or the clock output chosen as a pin's alternate; the test points and connector pins on the net or one series part away.

**What it catches.** Clock outputs (clock buffers, oscillators, MCO), reset nets, and enable or power-good nets that no test point or connector reaches.

**Why it matters.** "Does the oscillator run, is reset released, is the regulator enabled, is power-good high" are the questions of a board that does nothing; each is one probe touch with a test point and a hunt without one. A fixture can also hold a part in reset through the reset test point.

**Example.** A test plan measures the crystal oscillator's output with a frequency counter on one test point, pulls the MCU's reset low through another to check that the firmware reboots, and reads the buck converter's power-good on a third.

**How to check.** One finding per net. Fast clocks and RF lines are not skipped: an opening in the solder mask over the trace is a test point without a stub. The pads of a reset button do not count as a test point, because automated tests must reach the reset without a finger on the button. Left out: rails and grounds, nets that stay on one part, crystal pins (a probe there can stop the oscillator), SPI clocks (`TEST-5`), and an enable that only resistors or capacitors set, since no other part changes it.

**Fix.** A test point on each. On a fast clock or an RF line an opening in the solder mask over the trace is enough, drawn as a test point on the net. For a crystal, a test point on a clock output the MCU can enable, so the probe's capacitance does not stop the oscillator.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only TEST-6` reports on it.

### `test-6_bring_up_nets`

<div class="berc-sheet" markdown>
![The test schematic test-6_bring_up_nets](../../assets/schematics/test-6_bring_up_nets.svg#only-light){ width="2794" }
![The test schematic test-6_bring_up_nets](../../assets/schematics/test-6_bring_up_nets-dark.svg#only-dark){ width="2794" }
</div>

```text
  suggestion TEST-6 #zw0    /CLK_A (clock of U3.3 (CLKOUT)) has no test point
                            net /CLK_A
                            related: pin U3.3
                            fix: a test point on the net; on a fast clock or an RF line an opening in the solder mask over the trace is enough
  suggestion TEST-6 #84h    /EN_A (enable of U4.3 (EN)) has no test point
                            net /EN_A
                            related: pin U4.3
                            fix: a test point on the net; on a fast clock or an RF line an opening in the solder mask over the trace is enough
  suggestion TEST-6 #ycj    /PGOOD_A (power-good of U4.4 (PG)) has no test point
                            net /PGOOD_A
                            related: pin U4.4
                            fix: a test point on the net; on a fast clock or an RF line an opening in the solder mask over the trace is enough
  suggestion TEST-6 #br6    /RESET_A (reset of U2.3 (~{RESET})) has no test point
                            net /RESET_A
                            related: pin U2.3
                            fix: a test point on the net; on a fast clock or an RF line an opening in the solder mask over the trace is enough
```

TEST-6 also fires on the test schematics of other checks: `ana-2_clock_beside_analog`, `bat-3_load_on_battery`, `bat-6_low_lockout`, `bat-8_fixed_battery`, `bkf-11_vbus_on_rail`, `bkf-12_pull_ups_to_switched_rail`, `bkf-1_switched_domain`, `bkf-2_lines_across_domains`, `bkf-3_translator_body_diodes`, `bkf-7_fed_through_signals`, `bkf-8_device_off_on_live_bus`, `bkf-9_driven_while_off`, `bom-7_bring_up_parts`, `boot-10_fpga_configuration_pins`, `boot-11_late_straps`, `boot-12_flash_reset`, `boot-2_shared_straps`, `boot-2_waiting_output`, `boot-6_blocked_bootloader`, `boot-6_switch_defaults`, `clk-12_driven_crystal_pin`, `clk-14_push_pull_reset`, `clk-15_shared_reset`, `clk-17_watchdog_wired_hard`, `clk-18_clock_fan_out`, `clk-1_usb_can_without_crystal`, `clk-21_fpga_clock_pins`, `clk-22_spread_spectrum`, `clk-5_other_functions`, `clk-5_reset_pull_ups`, `clk-6_reset_buttons`, `clk-7_reset_capacitor_rules`, `clk-7_reset_capacitors`, `dbg-15_builds`, `dbg-15_unfitted_memory`, `dbg-15_values`, `dbg-17_swd_without_reset`, `dbg-20_stuck_bus`, `dbg-6_unmeasured_rails`, `dbg-7_enable_pulls`, `dbg-9_switch_bypass`, `drv-5_held_drain`, `drv-5_inverter_gate_resistor`, `drv-5_no_values`, `err-1_errata_in_the_circuit`, `eth-12_reset_before_clock`, `eth-12_reset_time`, `eth-12_software_clocks`, `eth-6_ref_clk_direction`, `eth-9_phy_crystal_tolerance`, `hs-16_clock_outputs`, `i2c-11_device_off_on_live_bus`, `i2c-11_sensors_on_second_sheet`, `i2c-19_segment_pull_ups_off`, `i2c-1_pull_ups_on_linked_board`, `i2c-5_address_collision`, `i2c-5_same_address_on_linked_board`, `io-13_pulled_into_reset`, `io-18_button_debounce`, `io-18_button_matrix`, `io-19_reset_limit`, `io-3_enable_pulls`, `io-3_held_off`, `io-9_bootloader_outputs`, `lay-27_quad_spi`, `lay-29_bus_lengths`, `lay-41_quad_spi`, `lay-42_clock_beside_cable`, `lay-42_lines_and_pairs`, `lay-43_series_parts`, `lay-44_long_lines`, `lay-45_stubs`, `leak-2_pins_into_other_domains`, `leak-3_spare_pins`, `logic-1_contradicting_outputs`, `logic-2_two_controllers`, `logic-3_fan_out`, `logic-5_waiting_controllers`, `logic-7_flags_and_coils`, `logic-8_polarity`, `logic-8_port_power`, `lvl-13_output_enables`, `lvl-8_shifted_ground`, `mem-10_ddr_reset_cke`, `mem-10_held_from_power_up`, `mem-12_card_power`, `mem-13_octal_flash_strobe`, `mem-6_emmc_supply_and_reset`, `mux-3_free_pins`, `mux-4_reset_pin_as_gpio`, `mux-5_debug_pins_reused`, `name-1_inverted_signal_styles`, `pas-15_capacitors_that_reverse`, `pas-27_array_neighbours`, `pas-41_wasted_precision`, `pin-16_sagging_inputs`, `pin-19_joined_pins`, `rail-13_disabled_boost`, `rail-14_power_good_pull_ups`, `rail-15_enable_levels`, `rail-24_open_enables`, `seq-10_product_states`, `seq-11_supervisor_threshold`, `seq-12_reset_of_nothing`, `seq-14_supply_ramps`, `seq-7_rise_together`, `seq-7_supply_order`, `seq-8_reset_by_rc`, `seq-9_switched_supplies`, `ser-21_modem_lines`, `ser-21_transistor_circuits`, `short-11_output_conflict`, `short-3_branches`, `short-3_closed_buttons`, `short-5_fixture_short`, `short-6_logic_driven_names`, `test-4_forty_rails`, `usb-14_hub_port_power`, `usb-14_hub_power_modes`, `wire-2_similar_names`.

<!-- berc:generated-end -->
