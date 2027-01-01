# `CLK-22` Spread-spectrum clock into a part that forbids it

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on NET-7, CFG-5 |

**Missing:** part data of inputs other than those of the AM62x family and of sources other than SiT9005, CDCE913 and PI6C557-03B; sources behind a clock buffer.

**Data it needs:** graph, part classes, values, rails, pin roles, signal following, part data.

<!-- berc:facts-end -->

**Looks at.** The clock inputs whose maker allows no spread spectrum (`spread_clock = false` in the [part data](../../part-database.md#pins)), and the oscillators and clock generators that drive them.

**What it catches.** A clock source that spreads its spectrum on such an input.

**Why it matters.** A spread-spectrum source moves its frequency by up to some percent, about 30 000 times a second, to lower the peaks of its emissions. A processor multiplies the clock in its PLLs and derives the timing of USB, Ethernet and memory from it. These interfaces allow much less deviation. The PLL may also lose its lock. The board then fails only with some units, or only while an interface is busy.

**Example.** An AM62x takes 25 MHz on `MCU_OSC0_XI`. The maker accepts a crystal or an LVCMOS clock there, but no spread-spectrum clock (SPRAD21J section 6.1.3.1.1). A SiT9005 is an oscillator for lower emissions that looks like any other in the schematic, and it always spreads its clock.

**How to check.** From the clock input, better_erc (`erc_checks/src/clk/clk_22.rs`) follows up to two resistors or coupling capacitors to a clock output whose part data describes its [spread spectrum](../../part-database.md#spread-spectrum):

- **Always on by the order code:** a finding.
- **Chosen by pins:** the ties and pull resistors give the levels, and an open pin reads its internal pull. The check compares them with the settings that turn the spread spectrum on. If another part drives such a pin, the input is a candidate.
- **Chosen by registers or a memory in the part:** a candidate. The schematic does not show the setting.

Nothing is reported for a source without this part data.

**Fix.** Use a source without spread spectrum for the input, or turn it off.

**References.** TI *AM62x, AM62Ax, AM62D-Q1 and AM62Px Hardware Design Considerations*, SPRAD21J, section 6.1.3.1.1, [ti.com/lit/pdf/sprad21](https://www.ti.com/lit/pdf/sprad21); SiTime *SiT9005* Rev. 1.01, tables 2 and 4; TI *CDCE913*, SCAS849I, section 7.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only CLK-22` reports on it.

### `clk-22_spread_spectrum`

```text
  warning    CLK-22 #f16    U1.1 (MCU_OSC0_XI) takes its clock from X1.3 (OUT), which spreads it: this order code always does, but its maker allows no spread spectrum on this input
                            pin U1.1
                            related: pin X1.3
                            spread spectrum at U1.1 = not allowed (SPRAD21J section 6.1.3.1.1 p. 30) (partdb builtin:ti/am62x.toml AM62x, AM62Ax, AM62D-Q1, AM62Px)
                            spread spectrum of X1 = this order code always does (SiT9005 table 2 p. 2, ordering information p. 9) (partdb builtin:sitime/sit9005.toml SiT9005)
                            fix: a source without spread spectrum, or turn it off
  warning    CLK-22 #nra    U2.1 (MCU_OSC0_XI) takes its clock from X2.3 (OUT), which spreads it: X2.1 (SD) is high, but its maker allows no spread spectrum on this input
                            pin U2.1
                            related: pin X2.1, pin X2.3
                            spread spectrum at U2.1 = not allowed (SPRAD21J section 6.1.3.1.1 p. 30) (partdb builtin:ti/am62x.toml AM62x, AM62Ax, AM62D-Q1, AM62Px)
                            spread spectrum of X2 = X2.1 (SD) is high (SiT9005 table 4 p. 3, ordering information p. 9) (partdb builtin:sitime/sit9005.toml SiT9005 with spread disable)
                            fix: a source without spread spectrum, or turn it off
  warning    CLK-22 #3tt    U5.1 (MCU_OSC0_XI) takes its clock from U4.11 (Y1), which can spread it: its registers or its memory decide, but its maker allows no spread spectrum on this input
                            pin U5.1
                            related: pin U4.11
                            spread spectrum at U5.1 = not allowed (SPRAD21J section 6.1.3.1.1 p. 30) (partdb builtin:ti/am62x.toml AM62x, AM62Ax, AM62D-Q1, AM62Px)
                            spread spectrum of U4 = its registers or its memory decide (SCAS849I section 7 p. 10) (partdb builtin:ti/cdce913.toml CDCE913, CDCEL913)
                            fix: make sure that the spread spectrum is off in the delivered setting
  warning    CLK-22 #1kx    U8.1 (MCU_OSC0_XI) takes its clock from X6.3 (OUT), which can spread it: the level of X6.1 (SD) decides, but its maker allows no spread spectrum on this input
                            pin U8.1
                            related: pin X6.1, pin X6.3
                            spread spectrum at U8.1 = not allowed (SPRAD21J section 6.1.3.1.1 p. 30) (partdb builtin:ti/am62x.toml AM62x, AM62Ax, AM62D-Q1, AM62Px)
                            spread spectrum of X6 = the level of X6.1 (SD) decides (SiT9005 table 4 p. 3, ordering information p. 9) (partdb builtin:sitime/sit9005.toml SiT9005 with spread disable)
                            fix: make sure that the spread spectrum is off in the delivered setting
```

<!-- berc:generated-end -->
