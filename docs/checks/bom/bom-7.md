# `BOM-7` Spare or debug part still fitted for release

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-done">●</span> done | judgement, depends on netlist (candidates: debug headers, bypass 0 Ω, test LEDs |

**Data it needs:** graph, part classes, rails, pin roles.

<!-- berc:facts-end -->

**Looks at.** The connectors on the debug pins of an MCU, the LEDs on its port pins, and which builds place them.

**What it catches.** Parts that only serve bring-up (debug headers, bypass 0 Ω links, test LEDs, jumper options) still mounted in the production variant.

**Why it matters.** Each one costs a placement and some are a risk in the field: a debug header invites a probe into a running product, a bypass link defeats the protection it bypasses, a debug LED drains a battery. Others must stay (the SWD pads for production programming). Which is which is a decision.

**Example.** A 0 Ω bypass across a level shifter is DNP in every variant and must stay so: fitted together with the shifter enabled, the MCU and the target drive each other at different levels. A BOM export that ignores the variant shows it as placed (`BOM-13`).

**How to check.** better_erc lists two kinds of parts in one candidate for the board, and a person confirms:

- connectors that carry the data and the clock line of an SWD or JTAG port; Tag-Connect pads are left out, because no part is placed on them
- LEDs that a port pin of an MCU drives, straight or through a series resistor

A part that at least one variant leaves out has been decided on and is not listed. A 0 Ω link fitted across a part is [`SHORT-3`](../short/short-3.md). Test case `bom-7_bring_up_parts`.

**Fix.** A production variant with the debug parts DNP, reviewed once per release.

**References.** KiCad variants.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only BOM-7` reports on it.

### `bom-7_bring_up_parts`

<div class="berc-sheet" markdown>
![The test schematic bom-7_bring_up_parts](../../assets/schematics/bom-7_bring_up_parts.svg#only-light){ width="1822" }
![The test schematic bom-7_bring_up_parts](../../assets/schematics/bom-7_bring_up_parts-dark.svg#only-dark){ width="1822" }
</div>

```text
  suggestion BOM-7 #j4s     placed in every build: J1 for a debug probe; D1 driven by firmware
                            part D1, part J1
                            fix: leave the debug connector out of the production build, unless production or service uses it; leave out the LEDs that only bring-up needs
```

BOM-7 also fires on the test schematics of other checks: `bkf-9_driven_while_off`, `bom-8_led_polarity`, `boot-4_ignored_boot_pin`, `clk-4_crystal_pin_loads`, `conn-15_debug_pinouts`, `conn-18_supply_next_to_ground`, `dbg-17_swd_without_reset`, `dbg-19_target_voltage`, `dbg-1_swd_not_connected`, `dbg-21_jtag_pulls`, `dbg-22_swd_pulls`, `dbg-23_spare_gpios`, `dbg-25_two_hosts`, `dbg-26_jtag_chains`, `dbg-26_jtag_voltages`, `dbg-27_jtag_enable_level`, `dbg-28_debug_line_capacitors`, `dbg-28_shared_debug_lines`, `dbg-2_swd_series_resistors`, `dbg-4_power_leds`, `drv-17_led_resistor`, `drv-18_led_forward_voltage`, `err-1_mcu_errata`, `eth-10_power_class`, `i2c-7_segments`, `leak-5_battery_leds`, `logic-4_total_current`, `logic-6_pin_currents`, `mux-4_reset_pin_as_gpio`, `mux-5_debug_pins_reused`, `name-4_port_pins`, `pin-18_usb_on_low_supply`, `rate-10_led_current`, `rate-7_led_brightness`.

<!-- berc:generated-end -->
