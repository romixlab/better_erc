# `LAY-37` Board feature below the fab's limits

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-planned">○</span> planned | mid, depends on TOOL-3, CFG-2 |

<!-- berc:facts-end -->

**Looks at.** Track widths, gaps, drills, annular rings, the depth of holes against their width, mask webs and milled inner corners, and the limits of the chosen fab.

**What it catches.** A feature of the board below what the fab can make. The design rule check of the layout tool compares only with the limits typed into the project.

**Why it matters.** The fab asks back, changes the data, or builds boards with a low yield. Holes that are too deep for their width are plated thin and crack after some heating cycles.

**Example.** 0.2 mm drills in a board of 2.4 mm (12:1) at a fab that plates 10:1.

**How to check.** Take the limits from a fab profile in the project file and compare each kind of feature with them. Report each kind once with its worst place and the count.

**Fix.** Widen the feature, or choose a fab or a service class that makes it.

**References.** IPC-2221, *Generic Standard on Printed Board Design*; IPC-6012, *Qualification and Performance Specification for Rigid Printed Boards*.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
