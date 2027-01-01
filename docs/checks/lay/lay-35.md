# `LAY-35` Small part with uneven copper on its two pads

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-planned">○</span> planned | hard, depends on TOOL-3 |

<!-- berc:facts-end -->

**Looks at.** The fitted parts with two surface-mount pads and a case size of 0603 or smaller, and the copper that leaves each of their pads on the side of the part.

**What it catches.** A small part with one pad solid in a pour and the other on a thin track.

**Why it matters.** The pad in the pour heats more slowly in the oven. The solder of the other pad melts first, and its surface tension can pull the part upright. This is called tombstoning, and the smaller and lighter the part, the more likely it is.

**Example.** An 0201 capacitor has its ground pad flooded solidly and a 0.1 mm track at the other pad.

**How to check.** Go around the edge of each pad and measure over how much of it copper of the same net goes on: tracks, pours and other pads, each place once. A part is a candidate when copper leaves over at least `share` of the edge of one pad, and that is at least `ratio` times as much as at the other pad.

A pad without any copper is not routed yet, and a via at the pad with less copper draws heat away there too: both are left out. Thermal spokes count with their width: four spokes of 0.5 mm cover about 85 % of the edge of an 0402 pad, nearly as much as a solid join. `size` sets the largest case size. Where the name of the footprint gives no size, the distance between the middles of the two pads decides: at most the length of that case and 0.1 mm more. Teardrops do not count, and the check is not run while a zone has no current fill.

The parts with their solid pads on one net and side are one candidate, with the figures of the part that differs most. No standard gives a limit for the difference, so the check never reports an error or a warning. The half of the edge, the factor of 3 and the 0.1 mm are chosen values.

**Fix.** Thermal spokes at the pad in the pour, two narrow ones where four wide ones cover most of its edge, or tracks of like width at both pads.

**References.** Eurocircuits, *Tombstoning* ([eurocircuits.com](https://www.eurocircuits.com/technical-guidelines/pcb-assembly-guidelines/tombstoning/)), which names track width, the number of tracks and large copper areas at one pad as causes; IPC-7351, *Generic Requirements for Surface Mount Design and Land Pattern Standard*.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
