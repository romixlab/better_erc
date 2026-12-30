# `IO-4` Fault under an assumed default state of an IO pin

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | hard, depends on NET-8, NET-9, NET-10 |

<!-- berc:facts-end -->

**Looks at.** The lines that ports of controllers, FPGAs and I/O expanders drive, the pulls on them, and the supplies and tri-state outputs that these lines switch.

**What it catches.** What goes wrong while no firmware runs and every port is high-Z at the same time:

- Two supplies that the pulls switch onto one rail, where at least one of the switches passes current back into its own supply.
- Two tri-state outputs of different parts that the pulls on their output enables both turn on, on one line.

**Why it matters.** A board where each enable has a pull can still combine them badly: two pulls that each choose "on" for a different source of the same rail join those sources from power-up until firmware runs, and again at every reset. Looking at all lines in their default state finds this before the first power-up does.

**Example.** A rail for the I/O voltage takes 3.3 V through one P-channel MOSFET or 1.8 V through another. Both gates have a pull-down, and firmware is meant to drive one of them high. Until it does, both transistors conduct, and the 3.3 V supply drives current into the 1.8 V one.

**How to check.** better_erc gives every port its default state (`NET-9`): the property `default_gpio_state` of the part, else the part data, else high-Z. A high-Z port leaves its line to the pulls. From the lines follows which switches are on, and from those which rails have power, in the state with everything on and in each state that the project lists. This check reports a fault where the state of at least one port is taken as high-Z because nothing states it. If all of them are stated, the fault belongs to [`IO-5`](io-5.md).

Whether a switch passes current back is known for a MOSFET that is on, and for a load switch whose part data says `reverse_blocked = { is = false }`. Supplies that differ by less than 5 % count as equal, and two equal supplies are fine when one is never on without the other. A line without a pull, with two pulls against each other, or with a connector or another chip on it has no known level and gives no finding: `IO-3`, `IO-11` and `IO-12` ask for the missing pull. Not covered: an analog switch that joins two levels, a half bridge with both transistors on, and shift registers, whose outputs are random at power-up.

**Fix.** Pulls and logic chosen so that the "nothing is driven" state is a known safe state.

**References.** SCBA004E §4-5 (bus control and pulls); AoE3 chapter 12.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
