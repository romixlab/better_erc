# `MEM-13` Strobe or loopback line of an octal flash not wired

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on `NET-7`, `NET-12`, `CFG-5` |

**Missing:** the strobe of HyperRAM and other memories that are no flash; flash ports of processors without part data or vendor pin data.

**Data it needs:** graph, part classes, rails.

<!-- berc:facts-end -->

**Looks at.** The flash memories with an SPI, QSPI or octal interface whose clock comes from an MCU, SoC or FPGA; the strobe output of the flash (DQS, DS, RWDS); the strobe input and the loopback clock of the controller's flash port, by the part data or the vendor's pin data.

**What it catches.** An octal flash whose strobe output is open, or wired to a pin that is not the strobe input of the port. As a candidate to look at, a flash without a strobe at a port that has a loopback clock output, where that output is not wired to the strobe input.

**Why it matters.** At 133 MHz and more the time from the clock edge at the controller to the data back at it is longer than a bit. The controller then samples with the strobe that the flash sends along with its data, or with its own clock sent over a line as long as the way to the flash and back. Without either it has to run at a fraction of the clock, and the double data rate that the octal flash was chosen for is not to be had.

**Example.** An AM62x with an octal flash on OSPI0. DS of the flash is left open, so the port works only at a low clock.

**How to check.** A memory is octal here when all eight data lines are wired. Its strobe has to reach the strobe input of the same port that gives the clock: OSPI0_DQS on the AM62x, a DQS function of OCTOSPI or XSPI on an STM32. A strobe that leads to another chip, or to a pin without vendor data, is not judged. Whether the loopback clock is needed depends on the clock rate and the sampling mode, which the schematic does not tell, so it is only listed for a quad or octal flash.

**Fix.** The strobe of the flash to the strobe input of the port, matched in length to the data lines. For a flash without a strobe, the loopback clock output to the strobe input, over a 0 Ω resistor that can be left out.

**References.** Texas Instruments SPRAD21J, section 7.3.3.4, and the AM62x data sheet SPRSP58D, table 5-48; ISSI IS25LX256 rev. A14, section 2 (DQS).

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only MEM-13` reports on it.

### `mem-13_octal_flash_strobe`

<div class="berc-sheet" markdown>
![The test schematic mem-13_octal_flash_strobe](../../assets/schematics/mem-13_octal_flash_strobe.svg#only-light){ width="1298" }
![The test schematic mem-13_octal_flash_strobe](../../assets/schematics/mem-13_octal_flash_strobe-dark.svg#only-dark){ width="1298" }
</div>

```text
  warning    MEM-13 #w7a    the data strobe U2.C3 (DQS) leads nowhere: without it at the controller the octal flash is read only at a low clock, and not at the double data rate
                            pin U2.C3
                            related: part U2, pin U1.3, pin U1.13, pin U2.B2
                            U1.13 is the strobe input = SPRAD21J section 7.3.3.4 p. 52: takes the data strobe of the memory, or the loopback clock (partdb builtin:ti/am62x.toml AM62x, AM62Ax, AM62D-Q1, AM62Px)
                            fix: the strobe of the flash to the strobe input (U1.13 (OSPI0_DQS)) of the flash port that drives U2.B2 (C)
  warning    MEM-13 #3xk    the data strobe U4.C3 (DQS) leads to U3.15 (GPIO0_12), which is no strobe input of a flash port: without it at the controller the octal flash is read only at a low clock, and not at the double data rate
                            pin U4.C3
                            related: part U4, pin U3.3, pin U3.13, pin U3.15, pin U4.B2
                            U3.13 is the strobe input = SPRAD21J section 7.3.3.4 p. 52: takes the data strobe of the memory, or the loopback clock (partdb builtin:ti/am62x.toml AM62x, AM62Ax, AM62D-Q1, AM62Px)
                            fix: the strobe of the flash to the strobe input (U3.13 (OSPI0_DQS)) of the flash port that drives U4.B2 (C)
  warning    MEM-13 #bq9    U8 has no data strobe, and the loopback clock U7.14 (OSPI0_LBCLKO) is not wired to U7.13 (OSPI0_DQS): at a high clock the controller needs one of the two to sample the data at the right time
                            part U8, pin U7.13, pin U7.14
                            related: pin U7.3
                            U7.14 is the loopback clock = SPRAD21J section 7.3.3.4 p. 52: to OSPI0_DQS for a memory without a data strobe, else open (partdb builtin:ti/am62x.toml AM62x, AM62Ax, AM62D-Q1, AM62Px)
                            fix: U7.14 (OSPI0_LBCLKO) to U7.13 (OSPI0_DQS) over a 0 Ω resistor, as long as the way to the flash and back, if the clock needs it
```

<!-- berc:generated-end -->
