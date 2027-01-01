# `IO-5` Fault under the known default state of an IO pin

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | hard, depends on NET-9, NET-10, CFG-2 |

**Missing:** a multiplexer or analog switch that joins two voltage levels, a half bridge with both transistors on, shift registers with random outputs, the reset states of STM32 ports as part data.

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

IO-5 also fires on the test schematics of other checks: `io-4_default_states`.

<!-- berc:generated-end -->
