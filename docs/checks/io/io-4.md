# `IO-4` Fault under an assumed default state of an IO pin

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | hard, depends on NET-8, NET-9, NET-10 |

**Data it needs:** graph, part classes, values, rails, pin roles, signal following. **Folds in:** [`IO-5`](io-5.md).

<!-- berc:facts-end -->

**Looks at.** The lines that ports of controllers, FPGAs and I/O expanders drive, the pulls on them, and the supplies and tri-state outputs that these lines switch.

**What it catches.** What goes wrong while no firmware runs and every port is high-Z at the same time:

- Two supplies that the pulls switch onto one rail, where at least one of the switches passes current back into its own supply.
- Two tri-state outputs of different parts that the pulls on their output enables both turn on, on one line. Outputs that share one enable line, such as buffers in parallel, are left out.
- Two transistors of a half bridge that the pulls turn on together, a short from the rail to ground.
- A bus switch or analog switch that the pull on its enable closes, between two outputs that both drive all the time, or between two supplies of different voltage.

**Why it matters.** A board where each enable has a pull can still combine them badly: two pulls that each choose "on" for a different source of the same rail join those sources from power-up until firmware runs, and again at every reset. Looking at all lines in their default state finds this before the first power-up does.

**Example.** A rail for the I/O voltage takes 3.3 V through one P-channel MOSFET or 1.8 V through another. Both gates have a pull-down, and firmware is meant to drive one of them high. Until it does, both transistors conduct, and the 3.3 V supply drives current into the 1.8 V one.

**How to check.** better_erc gives every port its default state (`NET-9`): the property `default_gpio_state` of the part, else the part data, else high-Z. A high-Z port leaves its line to the pulls. From the lines follows which switches are on, and from those which rails have power, in the state with everything on and in each state that the project lists. This check reports a fault where the state of at least one port is taken as high-Z because nothing states it. If all of them are stated, the fault belongs to [`IO-5`](io-5.md).

Whether a switch passes current back is known for a MOSFET that is on, and for a load switch whose part data says `reverse_blocked = { is = false }`. Supplies that differ by less than 5 % count as equal, and two equal supplies are fine when one is never on without the other. A line without a pull, with two pulls against each other, or with a connector or another chip on it has no known level and gives no finding: `IO-3`, `IO-11` and `IO-12` ask for the missing pull. Supplies are judged only on a board where a connector or battery brings a rail in. An output of a part with a chip select counts as on only if the select is active too. A half bridge is a transistor to a rail and one to ground on one node. A switch is judged when it has one enable pin; which throw of a multiplexer is closed depends on its select inputs, so a multiplexer is left out.

A shift register without a reset of its output register starts with random outputs. Where the part data says so (`random_at_power_up`) and the output enable is on by default, each output may be high or low, and a fault that needs a certain level on two different outputs counts as possible.

**Fix.** Pulls and logic chosen so that the "nothing is driven" state is a known safe state.

**References.** SCBA004E §4-5 (bus control and pulls); AoE3 chapter 12.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only IO-4` reports on it.

### `io-4_bridges_and_switches`

```text
  warning    IO-4 #nbf      U2: before firmware runs, U1.9 (PA6) is high-Z, which leaves it closed: U3.4 (Y) and U4.4 (Y) work against each other (estimate)
                            net /FAR_A, net /NEAR_A, part U2
                            related: pin U1.9, pin U2.1, pin U3.4, pin U4.4
                            U1.9 until firmware runs = high-Z (assumed a port is high-Z until firmware sets it up)
                            fix: a pull that holds the switch open while nothing drives its enable
  warning    IO-4 #a7a      /OUT_A: before firmware runs, U1.3 (PA0) and U1.4 (PA1) are high-Z, which leaves Q1 and Q2 on together: a short from +3V3 to GND (estimate)
                            net /OUT_A, part Q1, part Q2
                            related: net +3V3, net /HS_A, net /LS_A, net GND, pin U1.3, pin U1.4
                            U1.3 until firmware runs = high-Z (assumed a port is high-Z until firmware sets it up)
                            U1.4 until firmware runs = high-Z (assumed a port is high-Z until firmware sets it up)
                            fix: pulls that hold both transistors off while nothing drives their gates
```

### `io-4_default_states`

<div class="berc-sheet" markdown>
![The test schematic io-4_default_states](../../assets/schematics/io-4_default_states.svg#only-light){ width="2688" }
![The test schematic io-4_default_states](../../assets/schematics/io-4_default_states-dark.svg#only-dark){ width="2688" }
</div>

```text
  warning    IO-4 #17k      +VIO_A: before firmware runs, U1.3 (PA0) and U1.4 (PA1) are high-Z, which switches +3V3 (3.3 V) through Q1 and +1V8 (1.8 V) through Q2 onto it: one supply drives current into the other (estimate)
                            net +VIO_A, part Q1, part Q2
                            related: net +1V8, net +3V3, pin U1.3, pin U1.4
                            U1.3 until firmware runs = high-Z (assumed a port is high-Z until firmware sets it up)
                            U1.4 until firmware runs = high-Z (assumed a port is high-Z until firmware sets it up)
                            fix: pulls that leave at most one of the switches on while nothing drives the lines, or switches that block reverse current
  warning    IO-4 #hks      /BUS: before firmware runs, U1.11 (PA8) and U1.12 (PA9) are high-Z, which leaves U3.4 (~{OE}) low and U4.4 (~{OE}) low: U3.5 (Y) and U4.5 (Y) may drive against each other (estimate)
                            net /BUS, pin U3.4, pin U4.4
                            related: pin U1.11, pin U1.12, pin U3.5, pin U4.5
                            U1.11 until firmware runs = high-Z (assumed a port is high-Z until firmware sets it up)
                            U1.12 until firmware runs = high-Z (assumed a port is high-Z until firmware sets it up)
                            fix: pulls that leave at most one of the output enables on while nothing drives them
```

<!-- berc:generated-end -->
