# `CLK-7` No capacitor on a reset input

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | easy, depends on IMP-1 |

**Data it needs:** graph, part classes, rails. **Folds in:** [`CLK-6`](clk-6.md).

<!-- berc:facts-end -->

**Looks at.** Reset pins.

**What it catches.** An active-low reset input with no capacitor to ground.

**Why it matters.** The capacitor filters noise and ESD on a high-impedance node and, with the pull-up, holds the part in reset until the supply is up. Espressif recommends R = 10 kΩ and C = 1 µF on CHIP_PU for the power-up timing (ESP32 checklist). On STM32G0 the internal reset holder pulls NRST low until the capacitor is discharged (AN5096 §6.1.2), so a capacitor there is expected.

**Example.** An RP2350's `RUN` has 10 kΩ and 100 nF, and the pin also goes to the SWD header: without the capacitor, that header and whatever cable hangs on it feed noise straight into the reset.

**How to check.** Reset-role pins (`IMP-1`) whose net has no capacitor to ground. One behind a series resistor of at most `series_ohms` counts too, as at a reset button; behind a larger one it filters nothing at the pin. A resistor whose value does not read gets no finding. A pin that shares its name with a reset but does another job is left out: `RUN` of a converter, which enables it (`ITH/RUN`), and a flash's `HOLD/RESET/IO3` that goes to a controller as a data line. It is one only when the flash's IO2 goes to the same controller; with IO2 (`WP`) elsewhere, a spare pin of the controller drives the reset, and the check judges it. Some makers forbid a capacitor straight on the pin, and the part data says so with [`reset_capacitor`](../../part-database.md). A PIC32's `MCLR` must move fast for the programmer, so its capacitor goes behind 470 Ω to 1 kΩ, and one there counts. The AM62x allow no slow edge on their resets, so nothing is reported on them.

**Fix.** 10-100 nF (1 µF where a power-up delay is wanted), within the driver's capability to pull it low.

**References.** ESP32 checklist; AN5096 §1.3.2, §6.1.2; DS70005439B §9; SPRAD21 §6.1.4.1; Wikipedia, Power-on reset.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."CLK-7"]`, or for one run with `--set CLK-7.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `CLK-7.series_ohms` | 1000 Ω | the largest series resistor through which a capacitor on its far side still filters the pin |

## Facts about the board

What `[intent]` in the [project file](../../project-file.md#say-what-kind-of-board-it-is) states changes this check. A severity or a value set for the check under `[checks]` wins.

| Fact | Effect | Reason |
|---|---|---|
| `host_board = true` | one severity lower on a reset that a connector to the host carries | the capacitor is on the host board, beside what drives the line |

Why this hides no damage: the host board filters the line.

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only CLK-7` reports on it.

### `clk-7_reset_capacitor_rules`

<div class="berc-sheet" markdown>
![The test schematic clk-7_reset_capacitor_rules](../../assets/schematics/clk-7_reset_capacitor_rules.svg#only-light){ width="1757" }
![The test schematic clk-7_reset_capacitor_rules](../../assets/schematics/clk-7_reset_capacitor_rules-dark.svg#only-dark){ width="1757" }
</div>

```text
  warning    CLK-7 #b14     U1.3 (~{MCLR}) on /RST1: an active-low reset with no capacitor to ground; noise, ESD and slow supply ramps reach it unfiltered
                            net /RST1, pin U1.3
                            capacitor on the reset pin = behind a series resistor (datasheet DS70005439B section 9 p. 26, p. 31, 470 Ω to 1 kΩ in between)
                            fix: 100 nF to ground behind a series resistor of 470 Ω to 1 kΩ, with the programmer on the side of the pin: a capacitor straight on the pin keeps it from moving fast enough
```

### `clk-7_reset_capacitors`

<div class="berc-sheet" markdown>
![The test schematic clk-7_reset_capacitors](../../assets/schematics/clk-7_reset_capacitors.svg#only-light){ width="2966" }
![The test schematic clk-7_reset_capacitors](../../assets/schematics/clk-7_reset_capacitors-dark.svg#only-dark){ width="2966" }
</div>

```text
  warning    CLK-7 #3ws     U1.3 (NRST) on /NRST: an active-low reset with no capacitor to ground; noise, ESD and slow supply ramps reach it unfiltered
                            net /NRST, pin U1.3
                            fix: 10-100 nF to ground (1 µF where a power-up delay is wanted), within what the drivers can pull low
  warning    CLK-7 #f5s     U2.3 (~{RST}) on /PHY_RST: an active-low reset with no capacitor to ground; noise, ESD and slow supply ramps reach it unfiltered
                            net /PHY_RST, pin U2.3
                            fix: 10-100 nF to ground (1 µF where a power-up delay is wanted), within what the drivers can pull low
```

CLK-7 also fires on the test schematics of other checks: `bat-8_fixed_battery`, `bkf-9_driven_while_off`, `bom-7_bring_up_parts`, `boot-12_flash_reset`, `boot-1_floating_boot_pin`, `boot-2_shared_straps`, `boot-2_waiting_output`, `boot-3_wrong_boot_level`, `boot-4_ignored_boot_pin`, `boot-5_no_bootloader_entry`, `boot-6_blocked_bootloader`, `boot-9_loaded_straps`, `clk-17_watchdog_wired_hard`, `clk-5_internal_pull`, `clk-5_known_parts`, `clk-5_other_functions`, `clk-6_reset_buttons`, `conn-15_debug_pinouts`, `conn-18_supply_next_to_ground`, `conn-19_high_voltage_next_to_logic`, `dbg-17_swd_without_reset`, `dbg-19_target_voltage`, `dbg-20_stuck_bus`, `dbg-22_swd_pulls`, `dbg-28_shared_debug_lines`, `err-1_errata_in_the_circuit`, `eth-12_reset_before_clock`, `eth-12_reset_time`, `eth-12_software_clocks`, `i2c-10_non_equal_pull_ups`, `i2c-1_bus_names`, `i2c-1_no_pull_ups`, `i2c-1_pull_ups_on_linked_board`, `i2c-2_multiple_pull_ups`, `i2c-5_same_address_on_linked_board`, `i2c-7_segments`, `i2c-9_non_standard_pull_ups`, `io-13_pulled_into_reset`, `io-18_button_debounce`, `io-18_button_matrix`, `io-3_held_off`, `leak-3_spare_pins`, `lib-7_hidden_reset_function`, `logic-2_two_controllers`, `logic-5_waiting_controllers`, `mem-10_ddr_reset_cke`, `mem-10_held_from_power_up`, `mem-13_octal_flash_strobe`, `mem-4_flash_control_pins`, `mem-6_emmc_supply_and_reset`, `mux-4_reset_pin_as_gpio`, `mux-5_debug_pins_reused`, `name-1_inverted_signal_styles`, `pas-27_array_neighbours`, `pas-41_wasted_precision`, `seq-11_supervisor_threshold`, `seq-12_reset_of_nothing`, `ser-21_modem_lines`, `ser-5_incomplete_buses`, `short-5_fixture_short`, `test-6_bring_up_nets`, `wire-2_similar_names`.

<!-- berc:generated-end -->
