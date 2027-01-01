# `LAY-44` Long fast line without termination

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-planned">○</span> planned | hard, depends on TOOL-3, NET-37 |

<!-- berc:facts-end -->

**Looks at.** The single-ended fast nets (`NET-37`) that stay on the board, the length of their tracks, and the resistors, beads and coils on them.

**What it catches.** A fast net without a series or end resistor that is longer than the edge rate of its driver allows.

**Why it matters.** When the edge is shorter than the way there and back, the line rings. A receiver of a clock may see two edges instead of one.

**Example.** A 100 MHz clock runs over 150 mm of track with no series resistor.

**How to check.** Take the longest way from the pin that drives the net to a chip on it, over a 0 Ω resistor too. It is a finding where the way there and back takes longer than the rise time: the `rise_time` of the net in the project file, else the one in the part data of the driver. Where neither states it, the setting `rise_time` stands in for it and the line is a candidate; its 1 ns is a typical value of a CMOS clock output. Where the interface has a length limit of its own, a longer track is a finding too. Where no driver is known, the longest way between any two chips counts, over a 0 Ω resistor too. A net counts as terminated with a resistor of up to 330 Ω on it, a bead or a coil, and with a resistor whose value does not read. Differential pairs, DDR, which is terminated inside its chips, and lines to a connector, which may be terminated on the other board, are left out. Lines between the same two chips are one finding.

**Fix.** A series resistor at the driver, a slower drive setting, or a shorter track.

**References.** Howard Johnson, *How Close is Close Enough?* ([sigcon.com](http://www.sigcon.com/Pubs/edn/close.htm)); TI SZZA009, 2.4.3: when a line needs a termination; ST AN5419, 9.4, SDMMC and Octo-SPI: terminate above 120 mm; TI SNLA079D, *AN-1469 PHYTER Design & Layout Guide*: MII and RMII lines below 6 inches ([ti.com](https://www.ti.com/lit/an/snla079d/snla079d.pdf)).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
