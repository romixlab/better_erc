# `LAY-45` Stub on a fast net

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-planned">○</span> planned | hard, depends on TOOL-3, NET-37 |

<!-- berc:facts-end -->

**Looks at.** The fast nets (`NET-37`), clocks behind their series resistor too, and the copper that leaves the way between their parts.

**What it catches.** A branch to a test point, an unfitted part or a second load on a clock or a pair that is longer than a set limit.

**Why it matters.** The open end of a branch reflects the signal back into the line. At a quarter wavelength it takes the signal out altogether.

**Example.** A branch of 12 mm goes from USB D+ to a test point.

**How to check.** Take the way from the driver to the farthest chip, connector or series part, or the longest way between two of them where no driver is known, and measure each branch off it to its far end. A branch counts above a limit: 15 mil on the pairs of gigabit links; `pair_stub` on other pairs, 200 mil by the guide for USB 2.0; on a single line the track that takes 1/6 of the rise time. The rise time is the `rise_time` of the net in the project file, else the one in the part data of the driver, else the setting `rise_time`, and then the branch is only a candidate. A branch to a test point, to a part that is not fitted, to a resistor of more than 330 Ω, such as a pull resistor, or to nothing is a finding. One to a second load of a clock or a pair is a candidate; on other lines and on DDR it is left out. Also left out are branches that come back to the way, those that reach a pour, a capacitor, a resistor whose value does not read or a protection part (`LAY-30`), and those that leave at the pad at either end of the way. The longest branch of each net is reported, the two lines of a pair as one finding.

**Fix.** Route the line through the pad of the test point or the part, and keep options for other parts at the line.

**References.** TI SPRAAR7J, *High-Speed Interface Layout Guidelines*, 3.6: via stubs below 15 mil, and Appendix A: no stubs on pairs ([ti.com](https://www.ti.com/lit/an/spraar7j/spraar7j.pdf)); TI SWCA124, 2.13: stubs of USB below 200 mil; TI SNLA079D, 3: no stubs on the lines of a PHY; Howard Johnson, *How Close is Close Enough?* ([sigcon.com](http://www.sigcon.com/Pubs/edn/close.htm)).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
