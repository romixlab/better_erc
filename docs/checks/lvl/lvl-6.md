# `LVL-6` Better suited IO bank free for the net's voltage

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-planned">○</span> planned | hard, depends on NET-7, NET-12, IMP-10 |

<!-- berc:facts-end -->

**Looks at.** The I/O banks of an FPGA from the part data, the supply of each bank, the pins that nothing is connected to, and the translators and dividers on the other pins.

**What it catches.** Signals on an I/O bank at the wrong voltage, and so behind a translator or a divider, while the FPGA has enough free pins on a bank that the rail of the other end already supplies:

- a translator whose lines in use all go from the FPGA to one other rail. One finding per translator.
- dividers that bring outputs of a higher rail down to the FPGA's inputs. One finding per FPGA and rail.

**Why it matters.** FPGAs, CPLDs/SPLDs and SoCs often have banks at 1.8 V and 3.3 V on the same package side. Moving a signal to the matching bank removes a translator, its delay and its failure modes, and frees space.

**Example.** On an SPLD the `+3V3` side is used for a 1.8 V sensor interface through a TXS0104, while the `+1V8` bank on the same side as the connector has free pins: move the four lines and drop the translator.

**How to check.** For every translated or divided signal, list free pins on banks at the signal's voltage that can carry its function (`NET-12`, bank data from `IMP-10`), preferring the same package side.

better_erc counts only pins without a further function, on both sides: `GPIOL_62`, but not `GPIOL_24_CLK0`. A translator with another chip on one of its lines, or with a line to a second rail, is needed anyway and is left out. The free bank must be on the very rail that supplies the other end, so that both are on and off together. Whether the bank has the registers, clocks and drive strength that the signals need is left to the reader.

**Fix.** Re-assign the pins (and re-check `MUX-1`/`MUX-2` for the new ones), then delete the translator.

**References.** SCEA035A §1-2 (cost of translation); vendor bank tables of the part.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
