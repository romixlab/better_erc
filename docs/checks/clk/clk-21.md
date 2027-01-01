# `CLK-21` FPGA clock on a pin that is not clock capable

<!-- berc:facts (written by `just book`) -->
<!-- berc:facts-end -->

**Looks at.** The clocks from oscillators, clock generators and Ethernet PHYs that lead to the user I/O pins of an FPGA, and the names of these pins. The [part data](../../part-database.md#fpga-clock-inputs) tells which words in a pin name mark a clock input.

**What it catches.** A clock on an ordinary I/O pin, and a single-ended clock on the N side of a clock pair of an AMD FPGA.

**Why it matters.** Only the clock inputs have a direct connection to the clock network. From any other pin the clock takes the general routing. The tools then refuse the design, or an override accepts a delay and a jitter that depend on each build. The cure is a new board.

**Example.** A 50 MHz oscillator goes to `IO_L12N_T1_MRCC_35` of an Artix-7. The pair is clock capable, but a single-ended clock must use the P side, `IO_L12P_T1_MRCC_35` (UG472 p. 31).

**How to check.** From each I/O pin of the FPGA, better_erc (`erc_checks/src/clk/clk_21.rs`) follows up to two resistors or coupling capacitors to an output that is a clock:

- The output of an oscillator.
- The clock output of a clock generator or another IC without firmware.
- The receive clock `RX_CLK` or `RXC` of an Ethernet PHY in the part database.

It then reads the pin name:

- **AMD 7 series and Zynq-7000:** `MRCC` or `SRCC`. **UltraScale:** `GC`.
- **Lattice ECP5:** `PCLKT` and `PCLKC`. The PLL inputs and the `GR_PCLK` pins take a clock too.
- **Lattice iCE40:** `G0` to `G7` or `GBIN0` to `GBIN7`. **Efinix Trion T8:** `CLK0` to `CLK7`. These FPGAs can also route a clock from other pins, so a clock on such a pin is only a candidate.

A clock on both lines of a pair is differential, and its N side is right. An output that reaches a clock input may also go to an ordinary pin, where the FPGA only samples it. `EMCCLK` takes the configuration clock. If the symbol names no clock pin at all, the FPGA is not judged. The clock of an SPI bus or of a microcontroller is not followed, because the FPGA can sample a slow one.

**Fix.** Move the clock to a clock input of a bank with the right supply voltage.

**References.** AMD *7 Series FPGAs Clocking Resources*, UG472 v1.14, p. 30 and 31; AMD *UltraScale Architecture Clocking Resources*, UG572 v1.0, p. 10; Lattice *ECP5 and ECP5-5G sysCLOCK PLL/DLL Design and User Guide*, FPGA-TN-02200-1.4, sections 8.3 and 17; Lattice *iCE40 sysCLOCK PLL Design and User Guide*, FPGA-TN-02052-1.4, p. 7; Efinix *Trion T8 Data Sheet*, DST8 v5.1, p. 8 to 10.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
