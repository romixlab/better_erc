# `BKF-6` Backfeed through a structure inside an IC

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | hard, depends on NET-33, NET-34 |

**Missing:** chips without a circuit, and rules on the order of supplies that a datasheet states without a diode.

**Data it needs:** graph, part classes, values, rails, pin roles, signal following, power states, part data.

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

## Settings

Set them in the project file under `[checks."BKF-6"]`, or for one run with `--set BKF-6.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `BKF-6.off_current_max` | 0.0001 A | the current a line may push into a rail that is off: the leakage that logic with Ioff is allowed |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only BKF-6` reports on it.

### `bkf-6_translator_references`

<div class="berc-sheet" markdown>
![The test schematic bkf-6_translator_references](../../assets/schematics/bkf-6_translator_references.svg#only-light){ width="2784" }
![The test schematic bkf-6_translator_references](../../assets/schematics/bkf-6_translator_references-dark.svg#only-dark){ width="2784" }
</div>

```text
  warning    BKF-6 #2va     +1V8 is off when J2 is absent, while +3V3 is on: +3V3 feeds +1V8 through the switch between two supplies inside U1, and with it J2 (estimate)
                            net +1V8, net +3V3, part U1
                            related: part J2
                            +1V8 off while +3V3 is on = without_j2 (derived power state `without_j2`)
                            path = the switch between two supplies inside U1 (assumed a block diagram shows it, SDLS972B figure 8-2 p. 13)
                            fix: both supplies of the part switched together, the one that feeds the other never on alone, or a switch that blocks both ways in the supply that is fed
                            input in1:23daa472a4ff1ecc
```

<!-- berc:generated-end -->
