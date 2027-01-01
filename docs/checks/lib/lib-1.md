# `LIB-1` Symbol pin names differ from the same part elsewhere

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on CFG-5, NET-7 |

**Missing:** parts other than MCUs without pad names in the part data are compared only within the design.

**Data it needs:** graph.

<!-- berc:facts-end -->

**Looks at.** The fitted parts that carry the same part number in an MPN field but have different symbols, and the pin names of those symbols by pin number. For an STM32 or RP2350, also the vendor's pin data: the GPIO the symbol names at each pin number against the package of every part number in the MPN fields (or of the Value when no MPN field names the MCU). For any other part with an MPN: the [pad names](../../part-database.md#pin-names-of-the-pads) of the part data.

**What it catches.** One part whose symbols name a pin differently: `PG` on one, `PGOOD` on the next, or `A` and `K` swapped between two diode symbols. And an MCU whose symbol does not have the pinout of one of its part numbers: a wrong package, or an alternate part number with another pinout. And a symbol that has a pin name of the datasheet at the number of another pad.

**Why it matters.** Most checks find pins by name or role: the pull-up check looks for `SDA`, the reset checks for `NRST`, the regulator checks for `EN` and `FB`. A symbol with its own private names silently drops out of those checks, and a reviewer who knows the part from another board reads the wrong function into a pin. Two symbols for one part also mean two places where a pinout error can hide, and they drift apart with every fix applied to only one.

**Example.** An STM32G0B1CET6 on the board with STM32G0B1CET6N as its alternate part number. The N version has no GPIO at pins 30 and 31, where the symbol has `PC6` and `PC7`: a board built with the alternate has signals on supply pins. Or a regulator drawn once with `PG` and once with `PGOOD`: a check that looks for one name is silent on the other symbol.

**How to check.** Group the fitted parts by MPN and compare pin number to name between their symbols. Names count as the same when they share a function (`PA13/SWDIO` and `PA13`), without case, separators and active-low marks; empty and purely numbered names (`Pin_1`) are passed over. One finding per pair of symbols. For an MCU with vendor pin data, look up each pin number in the package of each part number. A pin name that also names a supply (`PC6/VSS`) covers a package without a GPIO there. For another part, a pin counts only if its name is that of another pad in the part data: a name that the datasheet has nowhere, such as `VDD` for `VCC`, is another way to write it. Neither does a pad that is open inside the part count when it repeats the name of a pad drawn right, as on an ESD array that a line goes straight through. The footprint must be one whose pads are known to have the numbers of the package. The ends of transistors and diodes are [`LIB-11`](lib-11.md).

**Fix.** One symbol per part in the library, the vendor's pin names, alternate functions in the pin name or as KiCad alternate pin functions; replace the private copies.

**References.** KLC S4.1 (general pin requirements), S4.2 (pins grouped by function); KiCad ERC "Symbol doesn't match copy in library".

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only LIB-1` reports on it.

### `lib-1_other_pads`

<div class="berc-sheet" markdown>
![The test schematic lib-1_other_pads](../../assets/schematics/lib-1_other_pads.svg#only-light){ width="1028" }
![The test schematic lib-1_other_pads](../../assets/schematics/lib-1_other_pads-dark.svg#only-dark){ width="1028" }
</div>

```text
  warning    LIB-1 #74n     The symbol of U1 does not have the pinout of its part number: in the datasheet, U1.2 (Y) is A and U1.4 (A) is Y
                            part U1
                            related: pin U1.2, pin U1.4
                            pads = SCES351Y p. 3, the pads that are the same in every package with pad numbers (partdb builtin:ti/sn74lvc1g17.toml SN74LVC1G17)
                            fix: give the part a symbol with the pinout of its package
                            input in1:4409a97e3b1026d9
```

### `lib-1_pin_names`

<div class="berc-sheet" markdown>
![The test schematic lib-1_pin_names](../../assets/schematics/lib-1_pin_names.svg#only-light){ width="1366" }
![The test schematic lib-1_pin_names](../../assets/schematics/lib-1_pin_names-dark.svg#only-dark){ width="1366" }
</div>

```text
  warning    LIB-1 #641     U1 and U2 are one part (FX1033) drawn with symbols that name its pins differently: U1.3 (PG) and U2.3 (PGOOD)
                            part U1, part U2
                            related: pin U1.3, pin U2.3
                            fix: use one symbol for the part, with the pin names of its datasheet
                            input in1:0001cd3348e0df97
  warning    LIB-1 #4ef     The symbol of U5 does not have the pinout of its part number: STM32G0B1CET6N has no GPIO at U5.30 (PC6) and U5.31 (PC7)
                            part U5
                            related: pin U5.30, pin U5.31
                            STM32G0B1CET6N = no GPIO at U5.30 (PC6) and U5.31 (PC7) (vendor MCU pin data)
                            fix: give the part a symbol of that part number, or take the part number out of its fields
                            input in1:e9e7c4afab12eae9
```

LIB-1 also fires on the test schematics of other checks: `bat-8_fixed_battery`, `boot-9_loaded_straps`, `clk-5_internal_pull`, `clk-5_known_parts`, `err-1_errata_in_the_circuit`, `err-1_mcu_errata`, `err-1_mii_series_resistors`, `eth-10_power_class`, `io-17_pull_window`, `leak-4_closed_contacts`, `lib-11_transistor_pads`, `logic-6_pin_currents`, `logic-7_fan_tach`, `mem-3_internal_pulls`, `mem-5_detect_polarity`, `pin-18_usb_on_low_supply`, `rail-15_enables_held_off`, `rail-18_module_schematic`, `rate-18_load_current`, `rate-23_optocoupler_drive`, `rate-5_mosfet_heat`, `rate-5_shared_and_switched`, `rate-7_dimmed_leds`, `rate-7_led_brightness`, `seq-11_supervisor_threshold`, `seq-12_reset_of_nothing`, `seq-7_rise_together`, `short-6_shared_supply_pins`.

<!-- berc:generated-end -->
