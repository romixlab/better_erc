# `MEM-13` Strobe or loopback line of an octal flash not wired

<!-- berc:facts (written by `just book`) -->
<!-- berc:facts-end -->

**Looks at.** The flash memories with an SPI, QSPI or octal interface whose clock comes from an MCU, SoC or FPGA; the strobe output of the flash (DQS, DS, RWDS); the strobe input and the loopback clock of the controller's flash port, by the part data or the vendor's pin data.

**What it catches.** An octal flash whose strobe output is open, or wired to a pin that is not the strobe input of the port. As a candidate to look at, a flash without a strobe at a port that has a loopback clock output, where that output is not wired to the strobe input.

**Why it matters.** At 133 MHz and more the time from the clock edge at the controller to the data back at it is longer than a bit. The controller then samples with the strobe that the flash sends along with its data, or with its own clock sent over a line as long as the way to the flash and back. Without either it has to run at a fraction of the clock, and the double data rate that the octal flash was chosen for is not to be had.

**Example.** An AM62x with an octal flash on OSPI0. DS of the flash is left open, so the port works only at a low clock.

**How to check.** A memory is octal here when all eight data lines are wired. Its strobe has to reach the strobe input of the same port that gives the clock: OSPI0_DQS on the AM62x, a DQS function of OCTOSPI or XSPI on an STM32. A strobe that leads to another chip, or to a pin without vendor data, is not judged. Whether the loopback clock is needed depends on the clock rate and the sampling mode, which the schematic does not tell, so it is only listed for a quad or octal flash.

**Fix.** The strobe of the flash to the strobe input of the port, matched in length to the data lines. For a flash without a strobe, the loopback clock output to the strobe input, over a 0 Ω resistor that can be left out.

**References.** Texas Instruments SPRAD21J, section 7.3.3.4, and the AM62x data sheet SPRSP58D, table 5-48; ISSI IS25LX256 rev. A14, section 2 (DQS).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
