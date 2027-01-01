# `LAY-39` Connector faces into the board

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-planned">○</span> planned | hard, depends on TOOL-3 |

<!-- berc:facts-end -->

**Looks at.** The connectors with a side entry, the way their opening points, and the board edge.

**What it catches.** A connector whose opening points into the board, or that sits too far from the edge for its plug.

**Why it matters.** The cable cannot be plugged in. Nothing but the shape of the part shows it before the boards are there.

**Example.** A USB-C socket is turned by 180°.

**How to check.** Take the mating direction from the footprint's model or the part data. Look from the connector that way: the board has to end before the plug's body begins.

**Fix.** Turn the connector, or move it to the edge.

**References.** The mating drawing in the datasheet of the connector.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
