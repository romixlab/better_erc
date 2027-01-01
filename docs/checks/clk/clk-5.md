# `CLK-5` No pull-up on a reset input

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | easy, depends on IMP-1, NET-7 |

**Data it needs:** graph, part classes, rails, values.

<!-- berc:facts-end -->

**Looks at.** Reset pins, internal pulls.

**What it catches.** An active-low reset input (`~RST`, `NRST`, `RESET_N`, `RUN`, `CHIP_PU`) with no pull-up, where the part has no internal pull or only a weak one.

**Why it matters.** A floating reset puts the part in and out of reset with noise. Even where an internal pull-up exists (STM32 NRST, about 40 kΩ, AN4899 §6.7), a long trace to a debug connector or a button picks up enough to glitch it; ESP32's CHIP_PU must not float at all (ESP32 checklist).

**Example.** An ESP32 module's EN pin routed to a header for an auto-reset circuit and nothing else: without the programmer attached, the module resets when the cable next to it moves.

**How to check.** Reset-role pins (`IMP-1` names, part data `NET-7`) with no resistor to a rail; with a known internal pull-up, downgrade to a note. A net pulled up inside a part on it is not reported: by the part database (`pull` of a pin, or a resistor in the circuit of the part), such as NRST of the STM32G0B1, G0C1, H723 to H735, H742, H743 and H753. The same pin on a part without this in the database still is. Test schematics `clk-5_internal_pull` and `clk-5_known_parts`. A fitted pull-down on a line that a controller also has a pin on is not reported: it holds the part in reset on purpose until the firmware releases it (`IO-13`, `ETH-12`). A pin that shares its name with a reset but does another job is left out: `RUN` of a converter, which enables it (`ITH/RUN`), and a flash's `HOLD/RESET/IO3` that goes to a controller as a data line. It is one only when the flash's IO2 goes to the same controller; with IO2 (`WP`) elsewhere, a spare pin of the controller drives the reset, and the check judges it.

**Fix.** 10 kΩ pull-up to the part's IO rail (with `CLK-7`'s capacitor).

**References.** AN4899 §6.7; ESP32 checklist (Chip Power-up and Reset Timing); AN5096 §6.1.2.

<!-- berc:generated (written by `just book`) -->

## Facts about the board

What `[intent]` in the [project file](../../project-file.md#say-what-kind-of-board-it-is) states changes this check. A severity or a value set for the check under `[checks]` wins.

| Fact | Effect | Reason |
|---|---|---|
| `host_board = true` | one severity lower on a reset that a connector to the host carries | the pull-up is on the host board, which drives the line |

Why this hides no damage: the host board holds the line.

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only CLK-5` reports on it.

### `clk-5_internal_pull`

<div class="berc-sheet" markdown>
![The test schematic clk-5_internal_pull](../../assets/schematics/clk-5_internal_pull.svg#only-light){ width="767" }
![The test schematic clk-5_internal_pull](../../assets/schematics/clk-5_internal_pull-dark.svg#only-dark){ width="767" }
</div>

```text
  warning    CLK-5 #nc5     U2.1 (NRST) on /NRST_FIX: an active-low reset with no pull-up; only an internal pull (if the part has one) holds it out of reset
                            net /NRST_FIX, pin U2.1
                            fix: 10 kΩ to the part's IO rail, with a capacitor to ground (CLK-7)
```

### `clk-5_known_parts`

<div class="berc-sheet" markdown>
![The test schematic clk-5_known_parts](../../assets/schematics/clk-5_known_parts.svg#only-light){ width="951" }
![The test schematic clk-5_known_parts](../../assets/schematics/clk-5_known_parts-dark.svg#only-dark){ width="951" }
</div>

```text
  warning    CLK-5 #sgx     U3.1 (NRST) on /NRST_X: an active-low reset with no pull-up; only an internal pull (if the part has one) holds it out of reset
                            net /NRST_X, pin U3.1
                            fix: 10 kΩ to the part's IO rail, with a capacitor to ground (CLK-7)
```

### `clk-5_other_functions`

<div class="berc-sheet" markdown>
![The test schematic clk-5_other_functions](../../assets/schematics/clk-5_other_functions.svg#only-light){ width="1720" }
![The test schematic clk-5_other_functions](../../assets/schematics/clk-5_other_functions-dark.svg#only-dark){ width="1720" }
</div>

```text
  warning    CLK-5 #637     U4.5 (~{HOLD}/~{RESET}/IO_{3}) on /FLASH_HOLD: an active-low reset with no pull-up; only an internal pull (if the part has one) holds it out of reset
                            net /FLASH_HOLD, pin U4.5
                            fix: 10 kΩ to the part's IO rail, with a capacitor to ground (CLK-7)
  warning    CLK-5 #f3n     U3.5 (~{RESET}) on /FLASH_RST: an active-low reset with no pull-up; only an internal pull (if the part has one) holds it out of reset
                            net /FLASH_RST, pin U3.5
                            fix: 10 kΩ to the part's IO rail, with a capacitor to ground (CLK-7)
  warning    CLK-5 #mds     U6.5 (~{HOLD}/~{RESET}/IO_{3}) on /SPI_HOLD: an active-low reset with no pull-up; only an internal pull (if the part has one) holds it out of reset
                            net /SPI_HOLD, pin U6.5
                            fix: 10 kΩ to the part's IO rail, with a capacitor to ground (CLK-7)
```

### `clk-5_reset_pull_ups`

<div class="berc-sheet" markdown>
![The test schematic clk-5_reset_pull_ups](../../assets/schematics/clk-5_reset_pull_ups.svg#only-light){ width="2940" }
![The test schematic clk-5_reset_pull_ups](../../assets/schematics/clk-5_reset_pull_ups-dark.svg#only-dark){ width="2940" }
</div>

```text
  warning    CLK-5 #we0     U3.3 (CHIP_PU) on /ESP_EN: an active-low reset with no pull-up; only an internal pull (if the part has one) holds it out of reset
                            net /ESP_EN, pin U3.3
                            fix: 10 kΩ to the part's IO rail, with a capacitor to ground (CLK-7)
  warning    CLK-5 #tc3     U1.3 (NRST) on /NRST: an active-low reset with no pull-up; only an internal pull (if the part has one) holds it out of reset
                            net /NRST, pin U1.3
                            fix: 10 kΩ to the part's IO rail, with a capacitor to ground (CLK-7)
```

CLK-5 also fires on the test schematics of other checks: `bkf-9_driven_while_off`, `boot-3_wrong_boot_level`, `boot-5_no_bootloader_entry`, `clk-17_watchdog_wired_hard`, `conn-15_debug_pinouts`, `conn-18_supply_next_to_ground`, `conn-19_high_voltage_next_to_logic`, `dbg-17_swd_without_reset`, `dbg-20_stuck_bus`, `eth-12_software_clocks`, `i2c-10_non_equal_pull_ups`, `i2c-1_bus_names`, `i2c-1_no_pull_ups`, `i2c-2_multiple_pull_ups`, `i2c-7_segments`, `i2c-9_non_standard_pull_ups`, `io-13_pulled_into_reset`, `io-3_held_off`, `mem-4_flash_control_pins`, `mem-6_emmc_supply_and_reset`, `pas-27_array_neighbours`, `test-6_bring_up_nets`.

<!-- berc:generated-end -->
