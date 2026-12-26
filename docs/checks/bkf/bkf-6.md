# `BKF-6` Backfeed through a structure inside an IC

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | judgement, depends on CFG-5 |

<!-- berc:facts-end -->

**Looks at.** The power states of the board, and the diodes, switches, and resistors between two supply pins in [the circuit of a chip](../../part-circuits.md).

**What it catches.** A chip that feeds one of its supplies from another one while that supply is off. The way is a diode between VCCA and VCCB, a switch between a battery pin and the main supply, or a resistor between two supplies.

**Why it matters.** The datasheet describes such a path in the text of its power-supply section, not in a table of limits. A supply that is switched off then stays at a voltage in between, and every other part on that rail is half powered. The chip itself can start in an undefined state, and the failure looks like a fault of the part.

**Example.** A chip has a diode from its IO supply to its core supply. The board switches the core supply off to save power and keeps the IO supply on. The diode then holds the core rail at the IO voltage less a diode drop, and the microcontroller on the core rail never resets.

**How to check.** Take each chip with a known circuit and each way in it between two rails. Look for a power state in which one rail is on, the other is off, and the way is not surely open. The finding names the state. It is an estimate if it is not known whether the way conducts, or if only a block diagram shows it. A switch or a resistor counts unless its known resistance lets no more than `off_current_max` (100 µA) through.

A switch can also stay closed in every state, because its control pin is tied to a rail or a ground. If each of the two rails has a source of its own, the switch joins these sources, and one holds the other rail up. This is reported although both rails are on then. A switch that a pin of another part can open is not reported in this case: it is meant to join the rails, and the design decides when.

Other checks judge some of these ways, so that one cause gives one finding. Load switches, transistors, and buck converters belong to [`BKF-4`](bkf-4.md), linear regulators to [`BKF-5`](bkf-5.md), a diode that conducts while both supplies are on to [`SHORT-9`](../short/short-9.md), and the clamp diode of a signal pin that is tied to a rail to [`BKF-7`](bkf-7.md). Nothing is reported when only the chip itself and capacitors are on the rail that is off.

Not seen: a chip without a circuit, and a rule on the order of the supplies that a datasheet states without a path. Read the power-supply section for these. An example is the TXS0102, which requires VCCA ≤ VCCB.

**Fix.** Switch both supplies together, keep the supply that feeds the other one from being on alone, or put a switch that blocks both ways into the supply that is fed.

**References.** TXS0102 §8.3 "Power Supply Recommendations" (VCCA ≤ VCCB, OE held low until both supplies are stable).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
