# `LAY-29` Bus lines of unequal length

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-in-progress">◐</span> in progress | hard, depends on TOOL-3, NET-37 |

**Missing:** the lanes of HDMI and DisplayPort against each other, whose limits depend on the bit rate.

**Data it needs:** graph, part classes, values, signal following, layout, board pads, board nets, board copper.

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

## Settings

Set them in the project file under `[checks."LAY-29"]`, or for one run with `--set LAY-29.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `LAY-29.rgmii` | 1.524 mm | how much the four data lines of one direction of RGMII may differ |
| `LAY-29.rgmii_clock` | 30 mm | how much the clock of RGMII may differ from its data before the bus is listed as a candidate |
| `LAY-29.rmii` | 50.8 mm | how much the lines of RMII or MII may differ |
| `LAY-29.ddr_byte` | 1.27 mm | how much the data, mask and strobe of a DDR byte lane may differ |
| `LAY-29.ddr_address` | 10.16 mm | how much an address or command line of DDR may differ from the clock |
| `LAY-29.sd` | 10 mm | how much the data lines and the clock of SD or eMMC may differ, and the clock and CMD |
| `LAY-29.qspi` | 10 mm | how much the data lines and the clock of Quad or Octo-SPI may differ |
| `LAY-29.mipi` | 40 ps | how much the lanes of MIPI CSI or DSI and their clock may differ |
| `LAY-29.bit_part` | 0.1 | which part of a bit the lines of a bus may differ by where its clock decides |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only LAY-29` reports on it.

### `lay-29_bus_lengths`

<div class="berc-sheet" markdown>
![The test schematic lay-29_bus_lengths](../../assets/schematics/lay-29_bus_lengths.svg#only-light){ width="2723" }
![The test schematic lay-29_bus_lengths](../../assets/schematics/lay-29_bus_lengths-dark.svg#only-dark){ width="2723" }
</div>

```text
  error      LAY-29 #phw    the lines of RGMII transmit differ by 40 mm (235 ps) from U1 to U2: /RGMII_TXD3 is the longest and /RGMII_TXD0 the shortest, more than the 200 ps that its timing leaves the board
                            net /RGMII_TXD0, net /RGMII_TXD1, net /RGMII_TXD2, net /RGMII_TXD3, net /RGMII_TX_CLK, net /RGMII_TX_CTL
                            related: part U1, part U2
                            longest = /RGMII_TXD3, 88 mm, 517 ps (pcb lay-29_bus_lengths.kicad_pcb)
                            shortest = /RGMII_TXD0, 48 mm, 282 ps (pcb lay-29_bus_lengths.kicad_pcb)
                            clock = /RGMII_TX_CLK, 48 mm, 282 ps (pcb lay-29_bus_lengths.kicad_pcb)
                            limit = 200 ps (datasheet RGMII timing, 1.2 ns of setup and hold at the sender and 1 ns at the receiver, as in TI SNLS484J, DP83867IR, RGMII timing)
                            fix: add length to the short lines; where the footprint leaves it out, state the length inside the package for each pad; where the bus runs slower, state its speed in the project file; where the controller or the other part shifts the lines by its delay settings, waive the finding with that reason
  suggestion LAY-29 #6eh6   the lines of CSI differ by 10 mm (59 ps) from U9 to J1: /CSI_D0_P is the longest and /CSI_CLK_P the shortest, more than 40 ps, 10 % of a bit at the top rate of the bus
                            net /CSI_CLK_P, net /CSI_D0_P
                            related: part J1, part U9
                            longest = /CSI_D0_P, 58 mm, 341 ps (pcb lay-29_bus_lengths.kicad_pcb)
                            shortest = /CSI_CLK_P, 48 mm, 282 ps (pcb lay-29_bus_lengths.kicad_pcb)
                            top rate = 2500 Mbit/s for each line (datasheet MIPI D-PHY 1.2, 2.5 Gbit/s for each lane)
                            fix: add length to the short lines; where the footprint leaves it out, state the length inside the package for each pad; where the bus runs slower, state its speed in the project file; where the controller or the other part shifts the lines by its delay settings, waive the finding with that reason
  suggestion LAY-29 #98h    the lines of M address and command differ by 20 mm (118 ps) from U7 to U8: /M_A0 is the longest and /M_CK_P the shortest, more than the 10.16 mm of the layout guide
                            net /M_A0, net /M_A1, net /M_A2, net /M_CK_P
                            related: part U7, part U8
                            longest = /M_A0, 68 mm, 400 ps (pcb lay-29_bus_lengths.kicad_pcb)
                            shortest = /M_CK_P, 48 mm, 282 ps (pcb lay-29_bus_lengths.kicad_pcb)
                            layout guide = 10.16 mm (datasheet Microchip SDRAM hardware aspects, after Micron TN-46-14)
                            fix: add length to the short lines; where the footprint leaves it out, state the length inside the package for each pad; where the bus runs slower, state its speed in the project file; where the controller or the other part shifts the lines by its delay settings, waive the finding with that reason
  suggestion LAY-29 #38e    the lines of M byte 0 differ by 3 mm (18 ps) from U7 to U8: /M_DQ7 is the longest and /M_DM the shortest, more than the 1.27 mm of the layout guide
                            net /M_DM, net /M_DQ0, net /M_DQ1, net /M_DQ2, net /M_DQ3, net /M_DQ4, net /M_DQ5, net /M_DQ6, net /M_DQ7, net /M_DQS_P
                            related: part U7, part U8
                            longest = /M_DQ7, 51 mm, 300 ps (pcb lay-29_bus_lengths.kicad_pcb)
                            shortest = /M_DM, 48 mm, 282 ps (pcb lay-29_bus_lengths.kicad_pcb)
                            clock = /M_DQS_P, 48 mm, 282 ps (pcb lay-29_bus_lengths.kicad_pcb)
                            layout guide = 1.27 mm (datasheet Microchip SDRAM hardware aspects, after Micron TN-46-14)
                            fix: add length to the short lines; where the footprint leaves it out, state the length inside the package for each pad; where the bus runs slower, state its speed in the project file; where the controller or the other part shifts the lines by its delay settings, waive the finding with that reason
  suggestion LAY-29 #x92    the lines of QSPI differ by 56 mm (329 ps) from U5 to U6: /QSPI_IO3 is the longest and /QSPI_IO0 the shortest, more than 250 ps, 10 % of a bit at the top rate of the bus
                            net /QSPI_IO0, net /QSPI_IO1, net /QSPI_IO2, net /QSPI_IO3, net /QSPI_SCK
                            related: part U5, part U6
                            longest = /QSPI_IO3, 104 mm, 612 ps (pcb lay-29_bus_lengths.kicad_pcb)
                            shortest = /QSPI_IO0, 48 mm, 282 ps (pcb lay-29_bus_lengths.kicad_pcb)
                            clock = /QSPI_SCK, 48 mm, 282 ps (pcb lay-29_bus_lengths.kicad_pcb)
                            top rate = 400 Mbit/s for each line (datasheet JEDEC JESD251, 200 MHz with two bits for each clock)
                            fix: add length to the short lines; where the footprint leaves it out, state the length inside the package for each pad; where the bus runs slower, state its speed in the project file; where the controller or the other part shifts the lines by its delay settings, waive the finding with that reason
  suggestion LAY-29 #9hb    the lines of SDRAM byte 0 differ by 100 mm (588 ps) from U10 to U11: /SDRAM_CLK is the longest and /SDRAM_DQ0 the shortest, more than 500 ps, 10 % of a bit at the top rate of the bus, the worst of 2 such groups of lines
                            net /SDRAM_A0, net /SDRAM_A1, net /SDRAM_A2, net /SDRAM_CLK, net /SDRAM_DQ0, net /SDRAM_DQ1, net /SDRAM_DQ2, net /SDRAM_DQ3, net /SDRAM_DQ4, net /SDRAM_DQ5, net /SDRAM_DQ6, net /SDRAM_DQ7, net /SDRAM_DQM
                            related: part U10, part U11
                            longest = /SDRAM_CLK, 148 mm, 870 ps (pcb lay-29_bus_lengths.kicad_pcb)
                            shortest = /SDRAM_DQ0, 48 mm, 282 ps (pcb lay-29_bus_lengths.kicad_pcb)
                            SDRAM address and command = differ by 100 mm (588 ps) from U10 to U11: /SDRAM_CLK is the longest and /SDRAM_A0 the shortest (pcb lay-29_bus_lengths.kicad_pcb)
                            top rate = 200 Mbit/s for each line (datasheet the fastest SDRAM with a single data rate, 200 MHz, such as ISSI IS42S16400J-5)
                            fix: add length to the short lines; where the footprint leaves it out, state the length inside the package for each pad; where the bus runs slower, state its speed in the project file; where the controller or the other part shifts the lines by its delay settings, waive the finding with that reason
```

<!-- berc:generated-end -->
