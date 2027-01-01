# `LAY-29` Bus lines of unequal length

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-planned">○</span> planned | hard, depends on TOOL-3, NET-37 |

<!-- berc:facts-end -->

**Looks at.** The bus groups of the board (`NET-37`): the lines that one clock or strobe samples, each with its nets on both sides of the parts in series with it, and the lanes of each MIPI link with their clock.

**What it catches.** Lines that differ from each other, or from their clock or strobe, by more than the timing of the bus allows: an error for DDR and RGMII, a warning for the other buses. A difference that is only past the length of a layout guide, or that matters only at the top rate of the bus, is a suggestion. The groups of one bus that break the same limit are one finding, with the longest and the shortest line of the worst group.

**Why it matters.** The receiver samples all lines of the group at one edge. Each millimetre of difference moves a line against that edge by about 7 ps and eats into the setup or hold time.

**Example.** RGMII TXD3 is 40 mm longer than TXD0 to TXD2. The DQ lines of a byte lane differ by 30 mm.

**How to check.** Measure each line from the controller to the memory or the PHY: along the tracks, through the vias by the thickness of the stackup, and inside the packages where a footprint states a length from the pad to the die. Where the stackup states the permittivity, compare the delay of each layer and not the length, and allow for an error of 10 % between two different layers. Without a stackup, two lines with different vias have no known difference. Each memory on a bus is compared by itself.

| Bus | What has to match | Layout guide | Limit |
|---|---|---|---|
| RGMII | the four data lines of one direction | 1.524 mm | 200 ps |
| RGMII | the control line with the data | none | 200 ps |
| GMII | the data and control lines of one direction | none | part of a bit at 125 Mbit/s |
| RMII, MII | all lines and the clock | 50.8 mm | part of a bit at 50 Mbit/s |
| DDR byte lane | DQ, DM, and the strobe | 1.27 mm | part of a bit at the stated rate |
| DDR address and command | each line with the clock | 10.16 mm | part of a bit at the stated rate |
| SDRAM without strobes | DQ, DQM, and the clock; each address and command line with the clock | as for DDR | part of a bit, 200 Mbit/s at most |
| SD | the data lines and the clock; CMD and the clock | 10 mm | part of a bit, 208 Mbit/s at most |
| eMMC with eight data lines | as for SD | 10 mm | part of a bit, 400 Mbit/s at most |
| Quad and Octo-SPI | the data lines and the clock | 10 mm | part of a bit, 400 Mbit/s at most |
| MIPI CSI and DSI | the lanes and the clock | 40 ps | part of a bit, 2.5 Gbit/s at most |

The part of a bit is `bit_part`, a tenth. TI SPRAAR7J gives that figure for MIPI; for the other buses it is a chosen value.

- **The clock decides** for SD, eMMC, Quad and Octo-SPI, SDRAM, and MIPI. Where the project file states the `speed` of the clock or of a data line, a difference past the part of a bit is a warning, or an error for SDRAM, and a smaller one is no finding. Where it does not, the check takes the top rate of the bus: a difference past the part of a bit is then a suggestion, and a smaller one does no harm at any rate. The length of the layout guide counts for these buses only where the project file sets it.
- **RGMII** has a timing of its own. The sender gives 1.2 ns of setup and hold time, and the receiver needs 1 ns, so 200 ps are left for the board. More is an error. Past the layout guide it is a suggestion.
- **DDR** past the layout guide is a suggestion, as the guide does not say at which rate it applies. Past the part of a bit at a stated `speed` it is an error.
- **RMII and GMII** always have the same top clock, so they need no stated speed.

A clock has one bit in each period. The strobe of a DDR byte lane and the clock of MIPI have two. For a flash or an eMMC that sends two bits in each period, state the `speed` of a data line in bit/s. Without a stackup the delay is not known, and the check takes the least it can be, at the speed of light. A limit that the project file sets in mm or ps takes the place of all of these: more than that is an error or a warning, less is no finding.

Two things are candidates, as no document sets a limit for them: the control line of RGMII within its timing, and a clock of RGMII that differs from its data by more than `rgmii_clock` (a chosen value). A clock of RGMII that is at least 1 ns longer than its data is meant to be, and is not listed. The clock of RMII is left out where an oscillator gives it to both ends. A line that leads over a copper pour is left out with a note.

**Fix.** Add length to the short lines. Where the bus runs slower than its top rate, state its `speed` in the project file. Where the pads have different lengths inside the package, state them in the footprint (*Pad to die length* in KiCad). Where the delay settings of the controller or the PHY make up for the difference, waive the finding with that reason.

**References.** TI SNLS484J, *DP83867IR*, 9.2.2.1.1 and RGMII timing ([ti.com](https://www.ti.com/lit/ds/symlink/dp83867ir.pdf)); TI SNLS266E, *DP83848C*, 7.2.2.1.2; ST AN5419, SDMMC and Octo-SPI; Microchip, *SDRAM hardware aspects*, after Micron TN-46-14; TI SPRAAR7J, *High-Speed Interface Layout Guidelines*, tables A-7 and A-8 ([ti.com](https://www.ti.com/lit/an/spraar7j/spraar7j.pdf)). Top rates: *SD Physical Layer Specification* 9.10, SDR104; JEDEC JESD84-B51, HS400; JEDEC JESD251; MIPI D-PHY 1.2; IEEE 802.3, clause 35.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
