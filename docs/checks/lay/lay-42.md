# `LAY-42` Clock beside a line that leaves the board

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-planned">○</span> planned | hard, depends on TOOL-3, NET-37 |

<!-- berc:facts-end -->

**Looks at.** The clocks and other fast nets (`NET-37`), and the lines between a connector and its filter or protection, outwards.

**What it catches.** A fast net that runs close beside a line that leaves the board, after the filter of that line.

**Why it matters.** The noise couples into the line behind its filter and leaves on the cable, which is a good antenna.

**Example.** An SPI clock runs for 30 mm at 0.15 mm beside the filtered 24 V input.

**How to check.** For each pair of such nets add up the length where they run side by side closer than a set distance, also on layers next to each other without a plane between.

**Fix.** More distance, a ground track with vias between them, or another layer behind a plane.

**References.** TI SZZA009, *PCB Design Guidelines For Reduced EMI* ([ti.com](https://www.ti.com/lit/an/szza009/szza009.pdf)).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
