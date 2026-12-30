# `LVL-6` Better suited IO bank free for the net's voltage

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress | hard, depends on NET-7, NET-12, IMP-10 |

**Missing:** FPGAs other than the Efinix T8 in QFP144, whose part data gives no `[[part.io_bank]]`; MCUs with a second I/O supply; pins with a further function; discrete MOSFET translators.

**Data it needs:** graph, part classes, values, rails, rail voltages, pin roles, signal following, part data.

<!-- berc:facts-end -->

**Looks at.** The I/O banks of an FPGA from the part data, the supply of each bank, the pins that nothing is connected to, and the translators and dividers on the other pins.

**What it catches.** Signals on an I/O bank at the wrong voltage, and so behind a translator or a divider, while the FPGA has enough free pins on a bank that the rail of the other end already supplies:

- a translator whose lines in use all go from the FPGA to one other rail. One finding per translator.
- dividers that bring outputs of a higher rail down to the FPGA's inputs. One finding per FPGA and rail.

**Why it matters.** FPGAs, CPLDs/SPLDs and SoCs often have banks at 1.8 V and 3.3 V on the same package side. Moving a signal to the matching bank removes a translator, its delay and its failure modes, and frees space.

**Example.** On an SPLD the `+3V3` side is used for a 1.8 V sensor interface through a TXS0104, while the `+1V8` bank on the same side as the connector has free pins: move the four lines and drop the translator.

**How to check.** For every translated or divided signal, list free pins on banks at the signal's voltage that can carry its function (`NET-12`, bank data from `IMP-10`), preferring the same package side.

better_erc counts only pins without a further function, on both sides: `GPIOL_62`, but not `GPIOL_24_CLK0`. A translator with another chip on one of its lines, or with a line to a second rail, is needed anyway and is left out. A free pin counts for one finding only: with two free pins, the second of two translators with two lines each is not reported. The free bank must be on the very rail that supplies the other end, so that both are on and off together. Whether the bank has the registers, clocks and drive strength that the signals need is left to the reader.

**Fix.** Re-assign the pins (and re-check `MUX-1`/`MUX-2` for the new ones), then delete the translator.

**References.** SCEA035A §1-2 (cost of translation); vendor bank tables of the part.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only LVL-6` reports on it.

### `lvl-6_free_bank`

<div class="berc-sheet" markdown>
![The test schematic lvl-6_free_bank](../../assets/schematics/lvl-6_free_bank.svg#only-light){ width="1680" }
![The test schematic lvl-6_free_bank](../../assets/schematics/lvl-6_free_bank-dark.svg#only-dark){ width="1680" }
</div>

```text
  suggestion LVL-6 #rve     R1 and R2 bring U1.16 (GPIOL_66) to +3V3 (3.3 V), but U1 has 2 free pins on VCCIO1B at that rail: the line would need no shifting there
                            part R1, part R2
                            related: net +3V3, part U1, pin U1.16
                            U1 VCCIO1B = DST8 figure 30 p. 51, table 10 p. 13 (partdb builtin:efinix/t8.toml T8Q144)
                            fix: move the line to free pins of a bank at +3V3 (3.3 V) and drop R1 and R2, once the clock and register features of that bank are checked
                            input in1:1d67046f5641519c
  suggestion LVL-6 #y56     U2 brings U1.5 (GPIOL_10) and U1.6 (GPIOL_11) to +1V8 (1.8 V), but U1 has 3 free pins on VCCIO1E at that rail: the lines would need no shifting there
                            part U2
                            related: net +1V8, part U1, pin U1.5, pin U1.6
                            U1 VCCIO1E = DST8 figure 30 p. 51, table 10 p. 13 (partdb builtin:efinix/t8.toml T8Q144)
                            fix: move the lines to free pins of a bank at +1V8 (1.8 V) and drop U2, once the clock and register features of that bank are checked
                            input in1:8bb28d1a296e198d
```

### `lvl-6_shared_free_pins`

<div class="berc-sheet" markdown>
![The test schematic lvl-6_shared_free_pins](../../assets/schematics/lvl-6_shared_free_pins.svg#only-light){ width="1787" }
![The test schematic lvl-6_shared_free_pins](../../assets/schematics/lvl-6_shared_free_pins-dark.svg#only-dark){ width="1787" }
</div>

```text
  suggestion LVL-6 #adw     U2 brings U1.5 (GPIOL_10) and U1.6 (GPIOL_11) to +1V8 (1.8 V), but U1 has 2 free pins on VCCIO1E at that rail: the lines would need no shifting there
                            part U2
                            related: net +1V8, part U1, pin U1.5, pin U1.6
                            U1 VCCIO1E = DST8 figure 30 p. 51, table 10 p. 13 (partdb builtin:efinix/t8.toml T8Q144)
                            fix: move the lines to free pins of a bank at +1V8 (1.8 V) and drop U2, once the clock and register features of that bank are checked
                            input in1:1d67046f5641519c
```

<!-- berc:generated-end -->
