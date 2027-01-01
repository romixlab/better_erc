# `LAY-29` Bus lines of unequal length

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-planned">○</span> planned | hard, depends on TOOL-3, NET-37 |

<!-- berc:facts-end -->

**Looks at.** The bus groups of the board (`NET-37`): the lines that one clock or strobe samples, and the length or delay of each.

**What it catches.** Data lines whose length differs from their clock or strobe by more than the interface allows. It is an error for DDR and RGMII, a warning for the other buses.

**Why it matters.** The receiver samples all lines of the group at one edge. Each millimetre of difference moves a line against that edge by about 7 ps and eats into the setup or hold time.

**Example.** RGMII TXD3 is 40 mm longer than TXC. The DQ lines of a byte lane differ by 30 mm.

**How to check.** Measure the way from the controller to the memory or the PHY for each line of a group, in delay when the stackup is stated and in length when not. Report the group once with its shortest and longest line.

**Fix.** Add length to the short lines, or use the delay settings of the controller or the PHY and waive the finding with that reason.

**References.** TI SNLS484J, *DP83867IR*, 9.2.2.1.1 ([ti.com](https://www.ti.com/lit/ds/symlink/dp83867ir.pdf)); ST AN5419, 9.4, SDMMC and Octo-SPI.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
