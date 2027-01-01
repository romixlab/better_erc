# `CLK-22` Spread-spectrum clock into a part that forbids it

<!-- berc:facts (written by `just book`) -->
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
<!-- berc:generated-end -->
