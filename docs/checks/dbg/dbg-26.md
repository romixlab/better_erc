# `DBG-26` JTAG chain broken or across unlike IO voltages

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on `NET-7`, `NET-10` |

**Missing:** parts whose JTAG pins have names of their own; a chain that goes over a linked board.

**Data it needs:** graph, part classes, values, rails, pin roles, signal following.

<!-- berc:facts-end -->

**Looks at.** Every part with a whole JTAG port (TCK, TMS, TDI, TDO), fitted or not, and where each of these lines goes over resistors up to 1 kΩ, ferrites, 0 Ω links and buffers; nTRST; the IO supplies, limits and thresholds of TCK and TMS from the part data.

**What it catches.** One finding for each fault:

- parts linked TDO to TDI whose TCK or TMS are not the same line, or are wired across
- parts on one TCK and TMS of which a TDI or a TDO leads nowhere
- TDO pins joined of parts that share TCK and TMS
- a part that is not fitted in this variant and has no link from TDI to TDO and no other part in its place
- a link from TDI to TDO fitted beside the fitted part
- nTRST straight on ground while the other lines are in use
- a board connector in the middle of the chain with no way past it while no board is plugged in (a warning)
- TCK or TMS on one net between parts whose supplies are too far apart for any single probe voltage

**Why it matters.** A chain is one shift register: a single break hides every part in it, and not only the one at the break. Programming in production, boundary scan and the debugger all go through it. A break usually needs a wire between two fine-pitch pins, or cannot be mended under a BGA. Across supplies, a probe at the high voltage overdrives the low parts, and one at the low voltage does not reach the threshold of the high ones.

**Example.** An FPGA is an option that the low-cost variant leaves out. The CPU behind it in the chain can no longer be reached, because no 0 Ω resistor links TDI to TDO of the empty footprint.

**How to check.** Follow TDO of each part to TDI of the next, from the debug connector and back. Then compare TCK and TMS of all parts in the chain. Check each variant for itself. A test point, a connector (fitted or not) or another IC on a line counts as its other end. A switch, a mux, a transistor, a diode or an unknown IC on a line leaves the answer open, and better_erc stays quiet. A part that speaks SWD too is judged only where a connector carries its whole JTAG port, or where its TDI or TDO is in the chain of another part. A connector counts as a debug connector up to 20 pins; one with more is a board connector, and it is right with a place for a link or with its board linked in the project. The voltages are judged only where the supplies, the highest voltage of the low pin and the threshold of the high one are all known, and only without a part between the pins. `LVL-10` judges the lines from TDO to TDI.

**Fix.** One TCK and one TMS for the whole chain, TDO of each part to TDI of the next. A 0 Ω resistor from TDI to TDO at each optional part, and a jumper or a switch at each optional board. Level translators between groups of parts with different IO supplies. A pull-down of 1 to 10 kΩ on nTRST in place of ground.

**References.** XJTAG, Design for Testability guidelines (daisy chain, optional devices, voltage level separation, nTRST); NXP AN3812, sections 3.1.4, 3.1.5.3, 3.2.1 and 3.2.9; IEEE 1149.1.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only DBG-26` reports on it.

### `dbg-26_jtag_chains`

```text
  error      DBG-26 #9f3    without U6, which is not fitted, nothing links TDI to TDO in its place (U6.5 (TDI) and U6.6 (TDO)): the JTAG chain with U5 and U7 is open
                            part U6, pin U6.5, pin U6.6
                            related: net /TDO_5, net /TDO_6, part R1, part U5, part U7
                            fix: fit R1 where the part is not fitted
  error      DBG-26 #jfp    U2 linked TDO to TDI with U1, but TCK and TMS are wired across: U2.3 (TCK) and U2.4 (TMS). Data does not shift through the chain
                            pin U2.3, pin U2.4
                            related: net /TCK_1, net /TMS_1, part U1
                            fix: one TCK and one TMS for all parts of a chain
  error      DBG-26 #c38    U3 and U4 share TCK and TMS, but U3.6 (TDO) and U4.5 (TDI) lead to no other JTAG pin, connector or test point: the chain is open there
                            pin U3.6, pin U4.5
                            related: net unconnected-(U3-TDO-Pad6), net unconnected-(U4-TDI-Pad5), part U3, part U4
                            fix: TDO of each part to TDI of the next, the first TDI and the last TDO to the debug connector
  error      DBG-26 #jbj    U8.7 (TRST) is tied to ground: the JTAG port stays in reset, though its other lines are wired
                            pin U8.7
                            related: net /GND
                            fix: a pull-down of 1 to 10 kΩ where the probe drives nTRST, else the power-on reset
```

### `dbg-26_jtag_voltages`

```text
  warning    DBG-26 #sye    the JTAG chain goes from U4.6 (TDO) over the connector J2, and nothing links it there while no board is plugged in
                            part J2, pin U4.6
                            related: net /TDO_4
                            fix: a jumper, a 0 Ω resistor or a switch on the board's presence pin that takes TDO past the connector
```

<!-- berc:generated-end -->
