# `LAY-29` Bus lines of unequal length

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-planned">○</span> planned | hard, depends on TOOL-3, NET-37 |

<!-- berc:facts-end -->

**Looks at.** The bus groups of the board (`NET-37`): the lines that one clock or strobe samples, each with its nets on both sides of the parts in series with it, and the lanes of each MIPI link with their clock.

**What it catches.** Lines that differ from each other, or from their clock or strobe, by more than the interface allows. It is an error for DDR and RGMII, a warning for the other buses. A group is one finding, with its longest and its shortest line.

**Why it matters.** The receiver samples all lines of the group at one edge. Each millimetre of difference moves a line against that edge by about 7 ps and eats into the setup or hold time.

**Example.** RGMII TXD3 is 40 mm longer than TXD0 to TXD2. The DQ lines of a byte lane differ by 30 mm.

**How to check.** Measure each line from the controller to the memory or the PHY: along the tracks, through the vias by the thickness of the stackup, and inside the packages where a footprint states a length from the pad to the die. Where the stackup states the permittivity, compare the delay of each layer and not the length, and allow for an error of 10 % between two different layers. Without a stackup, two lines with different vias have no known difference. Each memory on a bus is compared by itself.

| Bus | What has to match | Limit |
|---|---|---|
| RGMII | the four data lines of one direction | 1.524 mm |
| RMII, MII | all lines and the clock | 50.8 mm |
| DDR byte lane | DQ, DM, and the strobe | 1.27 mm |
| DDR address and command | each line with the clock | 10.16 mm |
| SD, eMMC | the data lines and the clock; CMD and the clock | 10 mm |
| Quad and Octo-SPI | the data lines and the clock | 10 mm |
| MIPI CSI and DSI | the lanes and the clock | 40 ps |

The following are candidates, as no document sets a limit for them: the control line of RGMII, a clock of RGMII that differs from its data by more than `rgmii_clock` (a chosen value), GMII, an SDRAM without strobes, and MIPI, whose 40 ps hold for 2.5 Gbit/s. They become an error or a warning once the project file sets the limit. A clock of RGMII that is at least 1 ns longer than its data is meant to be, and is not listed. The clock of RMII is left out where an oscillator gives it to both ends. A line that leads over a copper pour is left out with a note.

**Fix.** Add length to the short lines. Where the pads have different lengths inside the package, state them in the footprint (*Pad to die length* in KiCad). Where the delay settings of the controller or the PHY make up for the difference, waive the finding with that reason.

**References.** TI SNLS484J, *DP83867IR*, 9.2.2.1.1 ([ti.com](https://www.ti.com/lit/ds/symlink/dp83867ir.pdf)); TI SNLS266E, *DP83848C*, 7.2.2.1.2; ST AN5419, SDMMC and Octo-SPI; Microchip, *SDRAM hardware aspects*, after Micron TN-46-14; TI SPRAAR7J, *High-Speed Interface Layout Guidelines*, tables A-7 and A-8 ([ti.com](https://www.ti.com/lit/an/spraar7j/spraar7j.pdf)).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
