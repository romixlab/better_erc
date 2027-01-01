# `LAY-39` Connector faces into the board

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-planned">○</span> planned | hard, depends on TOOL-3 |

<!-- berc:facts-end -->

**Looks at.** The connectors that a cable or a plug goes into, the way their opening points, and the edge of the board with its cutouts.

**What it catches.** A connector whose opening points into the board. A connector that sits too far from the edge for its plug is listed as a candidate.

**Why it matters.** The cable cannot be plugged in. Nothing but the shape of the part shows it before the boards are there.

**Example.** A USB-C socket is turned by 180°.

**How to check.** The way a connector opens comes from `opening` in its table under `[connectors]` in the [project file](../../project-file.md), else from the footprint: many library footprints mark the edge of the board with the text "PCB Edge" and a line. Look from the connector that way: the board has to end at that line, or at the front of the body where the project file states the opening. The body is the outline on the fab layer, else the courtyard, which gives no exact front. A footprint with neither is left out with a note. An error needs more than `reach` of board in front of the connector and less board behind it than in front. Any other connector with more than `slack` of board in front is a candidate, and so is a card socket, as a card may go in over the board. A text without a line, like a courtyard, gives no exact edge, so only a turned connector is reported there. An opening in the board narrower than `reach` is no certain edge: the plug does not fit in a slot, but a milled gap may end the board. A connector that faces into the board only past such an opening, or has one close behind it, is a candidate. The 1 mm of `slack` and the 5 mm of `reach` are chosen values: the distance a plug needs is in the connector's datasheet. A note names the connectors with a side entry by their footprint's name and no known opening.

**Fix.** Turn the connector, or move it to the edge.

**References.** The mating drawing in the datasheet of the connector.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
