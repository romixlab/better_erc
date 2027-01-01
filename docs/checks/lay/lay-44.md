# `LAY-44` Long fast line without termination

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-planned">○</span> planned | hard, depends on TOOL-3, NET-37 |

<!-- berc:facts-end -->

**Looks at.** The single-ended fast nets (`NET-37`), the length of their tracks, and the resistors on them.

**What it catches.** A fast net without a series or end resistor that is longer than the edge rate of its driver allows.

**Why it matters.** When the edge is shorter than the way there and back, the line rings. A receiver of a clock may see two edges instead of one.

**Example.** A 100 MHz clock runs over 150 mm of track with no series resistor.

**How to check.** Compare the delay of the way there and back with the rise time of the driver from its part data or the project file. Without either it uses the length limit of the interface.

**Fix.** A series resistor at the driver, a slower drive setting, or a shorter track.

**References.** ST AN5419, 9.4, SDMMC and Octo-SPI: terminate above 120 mm.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
