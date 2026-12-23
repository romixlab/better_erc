# `CONN-21` Mating pair joins two different signals

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-13 |

**Data it needs:** graph, rails, multi-board.

<!-- berc:facts-end -->

**Looks at.** Both boards' netlists, the mating connector pair, the names of the nets on its pins.

**What it catches.** Two linked boards whose supplies meet rightly while the signals do not: SDA of one board on SCL of the other, D+ on D-, MOSI on MISO, CANH on CANL, or an interrupt on a ground pin while the interrupt pin of the other board is the one beside it.

**Why it matters.** The boards power up and nothing gets hot, so the fault looks like firmware. A swapped I2C bus never answers, a signal on ground reads as low for ever, and an output on ground drives into a short circuit. Neither board shows it by itself.

**Example.** A mezzanine's 2x4 header has +3V3, +5V and all grounds of the supplies in place, but its symbol has SCL on pin 3 and SDA on pin 4, and the base board has them the other way round.

**How to check.** Compare the net names on each mated pin. better_erc reads each pin on its own board, before the link joins the nets, in every orientation the connectors fit in. It reports:

- two nets named after different signals of one interface: I2C, SPI, USB or CAN. A name that states several signals, or none, is not judged. SPI data named from the part's own side (`SDI`, `SDO`) goes with MOSI and MISO.
- a named signal on ground, when the other connector has that signal on another pin and no pin of the signal meets a signal. Without such a pin it may be a detect, a strap or an enable, which is right on ground.

A UART's TX on TX is not judged by name, because a name does not tell from whose side it is given: `SER-1` judges the joined line by the pins on it. An orientation whose supplies clash is left to `CONN-13` and `CONN-14`: the whole pinout is wrong there, not two signals.

**Fix.** Give each signal the same pin on both connectors, from one signal table for the interface. Where the boards really meet in another pin order, state it with `map` ([Part internals](../../part-internals.md)).

**References.** [`CONN-13`](conn-13.md) for the supplies of a mated pair, [`SER-1`](../ser/ser-1.md) for UART lines.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only CONN-21` reports on it.

### `conn-21_swapped_signals`

<div class="berc-sheet" markdown>
![The test schematic conn-21_swapped_signals](../../assets/schematics/conn-21_swapped_signals.svg#only-light){ width="814" }
![The test schematic conn-21_swapped_signals](../../assets/schematics/conn-21_swapped_signals-dark.svg#only-dark){ width="814" }
</div>

```text
  warning    CONN-21 #nfy   J1 mates mezz/P1: pin 3 /SDA meets mezz/SCL on pin 3, pin 4 /SCL meets mezz/SDA on pin 4, pin 5 GND meets mezz/INT on pin 5, pin 6 /INT meets mezz/GND on pin 6
                            part J1
                            related: part mezz/P1
                            fix: give each signal the same pin on both connectors, from one signal table for the interface
```

<!-- berc:generated-end -->
