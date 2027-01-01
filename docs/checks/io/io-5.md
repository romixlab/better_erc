# `IO-5` Fault under the known default state of an IO pin

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | hard, depends on NET-9, NET-10, CFG-2 |

**Data it needs:** graph, part classes, values, rails, pin roles, signal following.

<!-- berc:facts-end -->

**Looks at.** The same as [`IO-4`](io-4.md), with the state of each port from the part data or the project.

**What it catches.** The precise version of `IO-4`: two supplies on one rail, two outputs on one line, a half bridge, or a bus switch between two outputs, that the stated reset state of each port switches on together. Also the same faults behind the outputs of a shift register, which its datasheet calls unknown after power-up.

**Why it matters.** Reset states are not uniform: the RP2350 pulls every Bank 0 GPIO low with its input buffer off (RP2350 §9.3); STM32 SWD pins come up with a pull-up (SWDIO) and a pull-down (SWCLK) and everything else floating (AN4899 §6.6); a ROM bootloader then changes several of them (`IO-9`). A pull-down on an enable is redundant on the RP2350 and essential on the STM32.

**Example.** The property `default_gpio_state` of a controller says `low`. Two of its pins drive the gates of two P-channel MOSFETs that choose the supply of a rail. Without any pull on the gates, both transistors are on until firmware runs.

**How to check.** better_erc reads the state of each port from the property `default_gpio_state` of the part (`low`, `high`, `pull_down`, `pull_up`, `high_z` or `analog`), else from the part data (for the STM32 families, the reset value of the port mode registers in the reference manual), and then does the same as `IO-4`. A port that drives wins over any pull on the board. A pull inside the port against one on the board gives no known level.

**Fix.** As `IO-4`.

**References.** RP2350 §9.3; AN4899 §6.6.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only IO-5` reports on it.

### `io-5_random_outputs`

```text
  warning    IO-5 #h47      +VIO: before firmware runs, U2.1 (QB) and U2.15 (QA) are high or low by chance, which can switch +3V3 (3.3 V) through Q1 and +1V8 (1.8 V) through Q2 onto it: one supply drives current into the other
                            net +VIO, part Q1, part Q2
                            related: net +1V8, net +3V3, pin U2.1, pin U2.15
                            U2.1 until firmware runs = high or low by chance (datasheet SCASE93A section 8.1 p. 19)
                            U2.15 until firmware runs = high or low by chance (datasheet SCASE93A section 8.1 p. 19)
                            fix: pulls that leave at most one of the switches on while nothing drives the lines, or switches that block reverse current
  warning    IO-5 #xsf      /OUT_A: before firmware runs, U2.2 (QC) and U2.3 (QD) are high or low by chance, which can leave Q3 and Q4 on together: a short from +3V3 to GND
                            net /OUT_A, part Q3, part Q4
                            related: net +3V3, net /HS_A, net /LS_A, net GND, pin U2.2, pin U2.3
                            U2.2 until firmware runs = high or low by chance (datasheet SCASE93A section 8.1 p. 19)
                            U2.3 until firmware runs = high or low by chance (datasheet SCASE93A section 8.1 p. 19)
                            fix: pulls that hold both transistors off while nothing drives their gates
```

IO-5 also fires on the test schematics of other checks: `io-4_default_states`.

<!-- berc:generated-end -->
